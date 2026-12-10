"""Short on-policy self-play run matching train_ppo's Transformer, returns and two Adam passes."""
from dataclasses import dataclass
from time import perf_counter

import torch
from safetensors.torch import load_file
from torch import nn
from torch.nn import functional as F

from ppo_env import TrainingGame


class GatedMLP(nn.Module):
    def __init__(self, width, hidden, output):
        super().__init__()
        self.hidden = nn.Linear(width, 2 * hidden)
        self.out = nn.Linear(hidden, output)

    def forward(self, x):
        gate, value = self.hidden(x).chunk(2, dim=-1)
        return self.out(F.silu(gate) * value)


class Block(nn.Module):
    def __init__(self, width):
        super().__init__()
        self.attention_norm = nn.RMSNorm(width, eps=1e-5)
        self.qkv = nn.Linear(width, 3 * width)
        self.output = nn.Linear(width, width)
        self.ffn_norm = nn.RMSNorm(width, eps=1e-5)
        self.ffn = GatedMLP(width, 2 * width, width)

    def forward(self, x):
        batch, steps, width = x.shape
        qkv = self.qkv(self.attention_norm(x)).view(batch, steps, 3, 4, width // 4)
        q, k, v = qkv.permute(2, 0, 3, 1, 4).unbind(0)
        attended = F.scaled_dot_product_attention(q, k, v, is_causal=True)
        hidden = x + self.output(attended.transpose(1, 2).reshape(batch, steps, width))
        return hidden + self.ffn(self.ffn_norm(hidden))


class ActorCritic(nn.Module):
    def __init__(self, checkpoint):
        super().__init__()
        weights = load_file(str(checkpoint))
        steps, width = weights["encoder.positions"].shape
        features = weights["encoder.input.weight"].shape[1]
        self.encoder = nn.Module()
        self.encoder.input = nn.Linear(features, width)
        self.encoder.positions = nn.Parameter(torch.empty(steps, width))
        self.depth = sum(key.endswith(".qkv.weight") for key in weights)
        for i in range(self.depth):
            self.encoder.add_module(f"block_{i}", Block(width))
        self.encoder.norm = nn.RMSNorm(width, eps=1e-5)
        self.policy = nn.Linear(width, weights["policy.weight"].shape[0])
        self.value = GatedMLP(width, width, 1)
        self.load_state_dict(weights)

    def encode(self, tokens):
        x = self.encoder.input(tokens) + self.encoder.positions[:tokens.shape[1]]
        for i in range(self.depth):
            x = self.encoder.get_submodule(f"block_{i}")(x)
        return self.encoder.norm(x)

    def log_probs(self, states, mask):
        return self.policy(states).masked_fill(~mask, -torch.inf).log_softmax(-1)


@dataclass
class Decision:
    position: int
    mask: bytearray
    action: int
    logp: float
    value: float
    reward: float


@torch.no_grad()
def episode(net, seed):
    game = TrainingGame(seed)
    histories = [[], []]
    decisions = [[], []]
    actions = []
    while game.winner < 0:
        position = len(actions)
        if position >= len(net.encoder.positions):
            raise ValueError("game exceeded the model's position limit")
        seat = game.seat
        for row, token in zip(histories, game.tokens()):
            row.append(token)
        legal, mask = game.choices()
        inputs = torch.tensor([histories[seat]], dtype=torch.float32)
        states = net.encode(inputs)[:, -1]
        logp = net.log_probs(states, torch.frombuffer(mask, dtype=torch.bool).unsqueeze(0))
        action = logp.exp().multinomial(1).item()
        value = net.value(states).item()
        spent, winner = game.step(action, legal)
        decisions[seat].append(Decision(position, mask, action, logp[0, action].item(), value, spent))
        actions.append(action)
    loser = 1 - winner
    if decisions[loser]:
        decisions[loser][-1].reward -= game.score(loser)
    return histories, decisions, actions


def make_batch(episodes, steps):
    tokens = torch.zeros(2 * len(episodes), 128, 79)
    positions, masks, actions, old, targets, advantages = [], bytearray(), [], [], [], []
    for i, (histories, seats, played) in enumerate(episodes):
        for seat, decisions in enumerate(seats):
            row = 2 * i + seat
            tokens[row, :len(played)] = torch.tensor(histories[seat])
            remaining = 0.0
            for d in reversed(decisions):
                # The suffix settles terminal rewards even if the timing horizon cuts a game.
                remaining += d.reward
                if d.position < steps:
                    positions.append(row * tokens.shape[1] + d.position)
                    masks.extend(d.mask)
                    actions.append(d.action)
                    old.append(d.logp)
                    targets.append(remaining)
                    advantages.append(remaining - d.value)
        steps -= len(played)
    return (tokens, torch.tensor(positions), torch.frombuffer(masks, dtype=torch.bool).view(len(actions), -1),
            torch.tensor(actions).unsqueeze(1), torch.tensor(old), torch.tensor(targets), torch.tensor(advantages))


def train(checkpoint, workload, reference):
    torch.set_num_threads(1)
    net = ActorCritic(checkpoint)
    optimizer = torch.optim.Adam(net.parameters(), lr=1e-5)
    torch.manual_seed(workload[0][0])
    steps = sum(len(ids) for _, ids in workload)
    started = perf_counter()
    episodes = [episode(net, seed) for seed, _ in workload]
    sampled = perf_counter()
    tokens, positions, masks, actions, old, targets, adv = make_batch(episodes, steps)
    if len(actions) != steps:
        raise ValueError("sample count mismatch")
    metrics = []
    for _ in range(2):
        states = net.encode(tokens).flatten(0, 1).index_select(0, positions)
        logp = net.log_probs(states, masks).gather(1, actions).squeeze(1)
        ratio = (logp - old).exp()
        delta = (ratio - 1).abs()
        policy = -torch.minimum(ratio * adv, ratio.clamp(0.8, 1.2) * adv).mean()
        value = F.mse_loss(net.value(states).squeeze(1), targets)
        metrics.append([delta.max().item(), (delta > 0.2).float().mean().item(), policy.item(), value.item()])
        optimizer.zero_grad()
        (policy + 0.5 * value).backward()
        nn.utils.clip_grad_norm_(net.parameters(), 1.0)
        optimizer.step()
    updated = perf_counter()
    for (_, expected), (_, _, played) in zip(workload, episodes):
        if expected != played[:len(expected)]:
            raise ValueError("independently sampled actions differ from the Rust training run")
    torch.testing.assert_close(torch.tensor(metrics), torch.tensor(reference["metrics"]), rtol=1e-4, atol=2e-4)
    py_rollout, py_update = sampled - started, updated - sampled
    rs_rollout, rs_update = reference["rust_rollout_s"], reference["rust_update_s"]
    sampled_steps = sum(len(played) for _, _, played in episodes)
    print(f"On-policy CPU training: {steps} decisions used, {sampled_steps - steps} extra "
          f"to settle the final game, two full-batch Adam passes (seconds).")
    for label, rs, py in (("Rollout", rs_rollout, py_rollout), ("Batch + 2 passes", rs_update, py_update),
                          ("Total", rs_rollout + rs_update, py_rollout + py_update)):
        print(f"{label:24s} {rs:10.3f} {py:10.3f} {py/rs:9.2f}x")
    print(f"Sampled actions and PPO metrics agree; final policy loss {metrics[-1][2]:.5f}, "
          f"value MSE {metrics[-1][3]:.5f}.")
