use cards3k_rs::{Action, Event, GameSession};
use tch::{Device, Kind, Tensor};
use training::{
    ActorCritic,
    encoding::{DecisionEncoder, DecisionToken, STEP_FEATURES},
    network::MAX_SEQ_LEN,
    policy::{LegalPolicyActions, POLICY_ACTION_COUNT},
    teacher::training_game,
};

use super::Result;

pub(super) struct Decision {
    pub position: usize,
    pub mask: Vec<bool>,
    pub action: i64,
    pub logp: f32,
    pub value: f32,
    pub reward: f32,
}

#[derive(Default)]
pub(super) struct Trajectory {
    pub steps: Vec<DecisionToken>,
    pub decisions: Vec<Decision>,
    pub played: usize,
}

pub(super) struct Episode {
    game: GameSession,
    encoders: [DecisionEncoder; 2],
    pub players: [Trajectory; 2],
    pub winner: Option<usize>,
}

impl Episode {
    fn new(seed: u64) -> Self {
        let game = training_game(seed);
        let encoders = game
            .avatars()
            .each_ref()
            .map(|a| DecisionEncoder::new(a.id()));
        Self {
            game,
            encoders,
            players: Default::default(),
            winner: None,
        }
    }

    fn advance(&mut self, action: Action) -> Result<()> {
        let seat = self.game.current_avatar();
        let cards = match &action {
            Action::PlayCards { cards, .. } => cards.len(),
            Action::Pass { .. } | Action::UseSkill { .. } => 0,
            _ => return Err("unexpected rollout action".into()),
        };
        self.players[seat].played += cards;
        let events = self.game.next_events(action);
        if let Some(winner) = events.iter().find_map(|event| match event {
            Event::GameEnded { winner } => Some(*winner),
            _ => None,
        }) {
            let seat = self
                .game
                .avatars()
                .iter()
                .position(|a| a.id() == winner)
                .ok_or("unknown winning seat")?;
            self.winner = Some(seat);
        }
        Ok(())
    }

    pub fn score(&self, seat: usize) -> f32 {
        let played = self.players[seat].played as f32;
        if self.winner == Some(seat) {
            played
        } else {
            played * 0.5
        }
    }
}

/// With a reference policy, consecutive games share a deal, alternate the learner's
/// seat, and use greedy actions. Self-play samples both seats from the same weights.
pub(super) fn rollout(
    net: &ActorCritic,
    reference: Option<&ActorCritic>,
    seed: u64,
    deals: usize,
    device: Device,
) -> Result<Vec<Episode>> {
    let repeats = if reference.is_some() { 2 } else { 1 };
    play_deals(
        net,
        reference,
        seed,
        deals,
        repeats,
        reference.is_none(),
        device,
    )
}

pub(super) fn grouped_self_play(
    net: &ActorCritic,
    seed: u64,
    deals: usize,
    group_size: usize,
    collect_values: bool,
    device: Device,
) -> Result<Vec<Episode>> {
    play_deals(net, None, seed, deals, group_size, collect_values, device)
}

fn play_deals(
    net: &ActorCritic,
    reference: Option<&ActorCritic>,
    seed: u64,
    deals: usize,
    repeats: usize,
    collect_values: bool,
    device: Device,
) -> Result<Vec<Episode>> {
    let _no_grad = tch::no_grad_guard();
    let mut episodes: Vec<_> = (0..deals * repeats)
        .map(|i| Episode::new(seed.wrapping_add((i / repeats) as u64)))
        .collect();
    for position in 0..MAX_SEQ_LEN {
        let mut groups = [Vec::new(), Vec::new()];
        for (i, episode) in episodes
            .iter_mut()
            .enumerate()
            .filter(|(_, e)| e.winner.is_none())
        {
            for (encoder, player) in episode.encoders.iter_mut().zip(&mut episode.players) {
                player.steps.push(
                    encoder
                        .token(&episode.game)
                        .ok_or("missing pre-action token")?,
                );
            }
            let use_reference = reference.is_some() && episode.game.current_avatar() != i % 2;
            groups[usize::from(use_reference)].push(i);
        }
        for (group, ids) in groups.iter().enumerate().filter(|(_, ids)| !ids.is_empty()) {
            let policy = if group == 0 { net } else { reference.unwrap() };
            let mut tokens = Vec::with_capacity(ids.len() * (position + 1));
            let mut masks = Vec::with_capacity(ids.len() * POLICY_ACTION_COUNT);
            let mut choices = Vec::with_capacity(ids.len());
            for &i in ids {
                let episode = &episodes[i];
                tokens.extend_from_slice(&episode.players[episode.game.current_avatar()].steps);
                let legal = LegalPolicyActions::new(&episode.game);
                if legal.iter().len() == 0 {
                    return Err("empty legal action set".into());
                }
                masks.extend(legal.mask());
                choices.push(legal);
            }
            let input = Tensor::from_slice(tokens.as_flattened())
                .view([ids.len() as i64, position as i64 + 1, STEP_FEATURES as i64])
                .to_device(device);
            let states = policy.encode_steps(&input).select(1, position as i64);
            let mask = Tensor::from_slice(&masks)
                .view([-1, POLICY_ACTION_COUNT as i64])
                .to_device(device);
            let logits = policy.policy_logits(&states, &mask);
            let training = reference.is_none();
            let logp = logits.log_softmax(-1, Kind::Float);
            let actions = if training {
                logp.exp().multinomial(1, false)
            } else {
                logits.argmax(-1, true)
            };
            let to_vec = |t: Tensor| Vec::<f32>::try_from(t.view([-1]).to_device(Device::Cpu));
            let sampled = Vec::<i64>::try_from(actions.view([-1]).to_device(Device::Cpu))?;
            let selected = if training {
                to_vec(logp.gather(1, &actions, false))?
            } else {
                Vec::new()
            };
            let values = if collect_values {
                to_vec(policy.value(&states))?
            } else {
                Vec::new()
            };
            for (j, &i) in ids.iter().enumerate() {
                let episode = &mut episodes[i];
                let seat = episode.game.current_avatar();
                let action = choices[j]
                    .get(sampled[j] as usize)
                    .ok_or("policy chose illegal action")?
                    .clone();
                if training {
                    episode.players[seat].decisions.push(Decision {
                        position,
                        mask: masks[j * POLICY_ACTION_COUNT..(j + 1) * POLICY_ACTION_COUNT]
                            .to_vec(),
                        action: sampled[j],
                        logp: selected[j],
                        value: values.get(j).copied().unwrap_or_default(),
                        reward: match &action {
                            Action::PlayCards { cards, .. } => cards.len() as f32,
                            _ => 0.0,
                        },
                    });
                }
                episode.advance(action)?;
            }
        }
        if episodes.iter().all(|e| e.winner.is_some()) {
            if collect_values {
                for episode in &mut episodes {
                    let loser = &mut episode.players[1 - episode.winner.unwrap()];
                    if let Some(last) = loser.decisions.last_mut() {
                        last.reward -= 0.5 * loser.played as f32;
                    }
                }
            }
            return Ok(episodes);
        }
    }
    Err(format!("game exceeded {MAX_SEQ_LEN} positions").into())
}
