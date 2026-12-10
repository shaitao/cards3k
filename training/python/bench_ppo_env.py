"""Verify Python against a Rust PPO trace, then time fresh replays of its action IDs.

From the repo root, with the usual training crate LibTorch environment:
  cargo run --release -p training --example bench_ppo_env -- CHECKPOINT output/ppo-env.jsonl 1000 42 5
  python training/python/bench_ppo_env.py output/ppo-env.jsonl
Add --train CHECKPOINT to also run Python PPO (requires matching PyTorch and safetensors).
"""
import argparse
import json
from itertools import groupby
from pathlib import Path
from statistics import median
from time import perf_counter_ns as now

from ppo_env import TrainingGame


def verify(deals):
    completed = 0
    for seed, rows in deals:
        game = TrainingGame(seed)
        totals = [0, 0]
        for pos, row in enumerate(rows):
            context = f"deal {seed}, position {pos}, action {row['action']}"
            if row["seat"] != game.seat or game.tokens() != row["tokens"]:
                raise ValueError(f"{context}: actor or observation mismatch")
            actions, mask = game.choices()
            legal = {i for i, bit in enumerate(mask) if bit}
            expected = set(row["legal"])
            if legal != expected or actions.keys() != expected:
                raise ValueError(f"{context}: missing {expected - legal}, extra {legal - expected}")
            seat = game.seat
            spent, winner = game.step(row["action"], actions)
            if (spent, winner) != (row["spent"], row["winner"]):
                raise ValueError(f"{context}: reward or winner mismatch")
            totals[seat] += row["spent"]
            if winner >= 0:
                completed += 1
                for player, played in enumerate(totals):
                    if game.score(player) != played * (1 if player == winner else 0.5):
                        raise ValueError(f"{context}: final score mismatch")
    return completed


def replay(workload):
    elapsed = [0] * 4
    for seed, ids in workload:
        game = TrainingGame(seed)
        started = now()
        for action_id in ids:
            start = now()
            tokens = game.tokens()
            encoded = now()
            actions, mask = game.choices()
            judged = now()
            game.step(action_id, actions)
            advanced = now()
            elapsed[0] += encoded - start
            elapsed[1] += judged - encoded
            elapsed[2] += advanced - judged
            del tokens, actions, mask
        elapsed[3] += now() - started
    return [ns / 1e9 for ns in elapsed]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trace", type=Path)
    parser.add_argument("--train", type=Path, metavar="CHECKPOINT")
    args = parser.parse_args()
    with args.trace.open(encoding="utf-8") as source:
        records = [json.loads(line) for line in source]
    rows = [r for r in records if "action" in r]
    rust = [r["rust_seconds"] for r in records if "rust_seconds" in r]
    if not rows or not rust:
        parser.error("expected decisions and Rust timings from the bench_ppo_env example")
    deals = [(seed, list(group)) for seed, group in groupby(rows, key=lambda r: r["seed"])]
    completed = verify(deals)
    workload = [(seed, [r["action"] for r in group]) for seed, group in deals]
    python = [replay(workload) for _ in rust]
    print(f"Verified {len(rows)} decisions, {completed} finished games, "
          f"{sum(r['action'] == 0 for r in rows)} passes, "
          f"{sum(r['action'] == 1 for r in rows)} Illusion casts.")
    print(f"Median of {len(rust)} single-thread replays; times in milliseconds.")
    print(f"{'Phase':24s} {'Rust':>10s} {'Python':>10s} {'Py/Rust':>10s}")
    rust_medians = list(map(median, zip(*rust)))
    python_medians = list(map(median, zip(*python)))
    for phase, rs, py in zip(("Both observations", "Legal actions + mask", "Apply action", "Whole loop"),
                             rust_medians, python_medians):
        print(f"{phase:24s} {rs*1000:10.3f} {py*1000:10.3f} {py/rs:9.2f}x")
    print(f"Decisions/s: Rust {len(rows)/rust_medians[-1]:,.0f}, "
          f"Python {len(rows)/python_medians[-1]:,.0f}")
    if args.train:
        from ppo_update import train
        reference = next(r for r in records if "rust_rollout_s" in r)
        train(args.train, workload, reference)


if __name__ == "__main__":
    main()
