use rand::{RngExt, SeedableRng, rngs::StdRng, seq::IteratorRandom};
use tch::{Device, Tensor};
use training::{
    ActorCritic,
    encoding::{DecisionEncoder, DecisionToken, STATE_FEATURES, STEP_FEATURES},
    history::ActionToken,
    network::MAX_SEQ_LEN,
    policy::{LegalPolicyActions, policy_action_id},
    teacher::{teacher_action, training_game},
};

use super::Result;

#[derive(Default)]
pub(super) struct Trajectory {
    pub steps: Vec<DecisionToken>,
    /// (position in this observer's sequence, teacher action ID).
    pub targets: Vec<(usize, i64)>,
    pub random_choices: usize,
    pub changed_ids: usize,
}

pub(super) fn demonstrations(
    first_seed: u64,
    games: usize,
    exploration: f64,
) -> Result<Vec<Trajectory>> {
    let mut trajectories = Vec::with_capacity(2 * games);
    for offset in 0..games {
        let seed = first_seed.wrapping_add(offset as u64);
        let mut game = training_game(seed);
        let mut players = [Trajectory::default(), Trajectory::default()];
        let mut encoders = game
            .avatars()
            .each_ref()
            .map(|p| DecisionEncoder::new(p.id()));
        let mut rng = StdRng::seed_from_u64(seed ^ 0x5e24_b9d6_e01a_734f);
        while let Some(action) = teacher_action(&game) {
            for (row, encoder) in players.iter_mut().zip(&mut encoders) {
                row.steps.push(
                    encoder
                        .token(&game)
                        .ok_or("missing pre-action observation")?,
                );
            }
            let row = &mut players[game.current_avatar()];
            let position = row.steps.len() - 1;
            if position >= MAX_SEQ_LEN {
                return Err(format!("game {seed} exceeds {MAX_SEQ_LEN} decision positions").into());
            }
            let target = policy_action_id(&game, &action)
                .ok_or_else(|| format!("unencodable teacher action {action:?} in game {seed}"))?;
            row.targets.push((position, target as i64));
            let executed = if exploration > 0.0 && rng.random_bool(exploration) {
                let legal = LegalPolicyActions::new(&game);
                let (id, candidate) = legal.iter().choose(&mut rng).ok_or("empty live policy")?;
                row.random_choices += 1;
                row.changed_ids += usize::from(id != target);
                candidate.clone()
            } else {
                action
            };
            game.next_events(executed);
        }
        if !game.has_game_ended() {
            return Err(format!("teacher stopped before game {seed} ended").into());
        }
        trajectories.extend(players.into_iter().filter(|row| !row.targets.is_empty()));
    }
    Ok(trajectories)
}

pub(super) fn decisions(rows: &[Trajectory]) -> usize {
    rows.iter().map(|r| r.targets.len()).sum()
}

/// A batch targets roughly the same number of supervised actions as the prefix trainer.
pub(super) fn decision_batches(
    mut rows: &[Trajectory],
    budget: usize,
) -> impl Iterator<Item = &[Trajectory]> {
    std::iter::from_fn(move || {
        if rows.is_empty() {
            return None;
        }
        let mut count = 0;
        let mut end = 0;
        while end < rows.len() && count < budget {
            count += rows[end].targets.len();
            end += 1;
        }
        let (batch, remaining) = rows.split_at(end);
        rows = remaining;
        Some(batch)
    })
}

/// Gather valid actor positions before projecting to 12,668 classes.
pub(super) fn supervised_states(net: &ActorCritic, batch: &[Trajectory], device: Device) -> Tensor {
    if !net.uses_sequence_inputs() {
        return legacy_states(net, batch, device);
    }
    let width = batch.iter().map(|row| row.steps.len()).max().unwrap();
    let mut padded = vec![[0.; STEP_FEATURES]; batch.len() * width];
    let mut indices = Vec::new();
    for (index, row) in batch.iter().enumerate() {
        let start = index * width;
        padded[start..start + row.steps.len()].copy_from_slice(&row.steps);
        indices.extend(row.targets.iter().map(|&(t, _)| (start + t) as i64));
    }
    let tokens = Tensor::from_slice(padded.as_flattened())
        .view([batch.len() as i64, width as i64, STEP_FEATURES as i64])
        .to_device(device);
    net.encode_steps(&tokens)
        .flatten(0, 1)
        .index_select(0, &Tensor::from_slice(&indices).to_device(device))
}

/// Replay the same actor decisions through older action-history checkpoints for comparison.
fn legacy_states(net: &ActorCritic, batch: &[Trajectory], device: Device) -> Tensor {
    let mut observations = Vec::new();
    let histories: Vec<Vec<ActionToken>> = batch
        .iter()
        .map(|row| {
            row.steps
                .iter()
                .skip(1)
                .map(|step| step[STATE_FEATURES as usize..].try_into().unwrap())
                .collect()
        })
        .collect();
    let mut prefixes = Vec::new();
    for (row, history) in batch.iter().zip(&histories) {
        for &(t, _) in &row.targets {
            observations.extend_from_slice(&row.steps[t][..STATE_FEATURES as usize]);
            prefixes.push(&history[..t]);
        }
    }
    let observations = Tensor::from_slice(&observations)
        .view([-1, STATE_FEATURES])
        .to_device(device);
    net.encode_with_history(&observations, &prefixes)
}
