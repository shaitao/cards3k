use super::{Result, rollout::Episode};
use tch::{Device, Kind, Reduction, Tensor, nn};
use training::{
    ActorCritic, encoding::STEP_FEATURES, network::MAX_SEQ_LEN, policy::POLICY_ACTION_COUNT,
};

const CLIP_LOW: f64 = 0.8;
const CLIP_HIGH: f64 = 1.2;

#[derive(Clone, Copy)]
pub(super) enum PolicyClip {
    Hard { low: f64, high: f64 },
    Softplus { tau: f64 },
}

impl PolicyClip {
    pub(super) const STANDARD: Self = Self::Hard {
        low: CLIP_LOW,
        high: CLIP_HIGH,
    };

    pub(super) fn bounds(self) -> (f64, f64) {
        match self {
            Self::Hard { low, high } => (low, high),
            Self::Softplus { .. } => (CLIP_LOW, CLIP_HIGH),
        }
    }

    fn surrogate(self, ratio: &Tensor, advantages: &Tensor) -> Tensor {
        match self {
            Self::Hard { low, high } => {
                (ratio * advantages).minimum(&(ratio.clamp(low, high) * advantages))
            }
            Self::Softplus { tau } => {
                // Anchor each branch at its bound to avoid subtracting large ratios.
                let upper = CLIP_HIGH - ((CLIP_HIGH - ratio) / tau).softplus() * tau;
                let lower = CLIP_LOW + ((ratio - CLIP_LOW) / tau).softplus() * tau;
                upper.where_self(&advantages.ge(0.), &lower) * advantages
            }
        }
    }
}

pub(super) enum PolicyTargets<'a> {
    Returns,
    GroupedActions(&'a [[f32; 2]]),
    SeatSequences(&'a [[f32; 2]]),
}

struct SeatSequences {
    // Dense sequence index for each decision, and decision count per nonempty seat.
    owners: Tensor,
    lengths: Tensor,
}

pub(super) struct SequenceClipStats {
    pub trajectories: i64,
    pub active: i64,
    pub clipped_decisions: i64,
}

impl SeatSequences {
    fn ratios(&self, log_ratios: &Tensor) -> Tensor {
        let sums = self
            .lengths
            .zeros_like()
            .index_add(0, &self.owners, log_ratios);
        (sums / &self.lengths).exp()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asymmetric_hard_clip_only_stops_gradients_in_the_favored_direction() {
        let clip = PolicyClip::Hard {
            low: 0.9997,
            high: 1.0004,
        };
        let ratios = Tensor::from_slice(&[0.9996_f64, 1.0003, 1.0005, 0.9996, 0.9998, 1.0005])
            .set_requires_grad(true);
        let advantages = Tensor::from_slice(&[1_f64, 1., 1., -1., -1., -1.]);
        clip.surrogate(&ratios, &advantages)
            .sum(Kind::Double)
            .backward();
        let expected = Tensor::from_slice(&[1_f64, 1., 0., 0., -1., -1.]);
        assert!(ratios.grad().equal(&expected));
    }

    #[test]
    fn softplus_surrogate_uses_the_active_bound_and_has_half_slope_there() {
        let tau = 0.02;
        let ratio =
            Tensor::from_slice(&[1.2_f64, 0.8, 0.5, 1.5, 1000., 0.1, 1.]).set_requires_grad(true);
        let advantages = Tensor::from_slice(&[2_f64, -3., 2., -3., 2., -3., 0.]);
        let objective = PolicyClip::Softplus { tau }.surrogate(&ratio, &advantages);
        let offset = tau * std::f64::consts::LN_2;
        let expected = Tensor::from_slice(&[
            2. * (1.2 - offset),
            -3. * (0.8 + offset),
            1.,
            -4.5,
            2.4,
            -2.4,
            0.,
        ]);
        assert!(objective.allclose(&expected, 1e-10, 1e-10, false));
        objective.sum(Kind::Double).backward();
        let gradients = Tensor::from_slice(&[1_f64, -1.5, 2., -3., 0., 0., 0.]);
        assert!(ratio.grad().allclose(&gradients, 1e-10, 1e-10, false));
    }

    #[test]
    fn sequence_ratios_average_log_probs_and_weight_seats_equally() {
        let seats = SeatSequences {
            owners: Tensor::from_slice(&[0i64, 0, 1]),
            lengths: Tensor::from_slice(&[2f32, 1.]),
        };
        let log_ratios = Tensor::from_slice(&[1.25f32, 0.8, 1.1])
            .log()
            .set_requires_grad(true);
        let ratios = seats.ratios(&log_ratios);
        let expected = Tensor::from_slice(&[1f32, 1.1]);
        assert!(ratios.allclose(&expected, 1e-6, 1e-6, false));
        ratios.mean(Kind::Float).backward();
        let gradients = Tensor::from_slice(&[0.25f32, 0.25, 0.55]);
        assert!(log_ratios.grad().allclose(&gradients, 1e-6, 1e-6, false));
    }
}

pub(super) struct Batch {
    tokens: Tensor,
    pub(super) positions: Tensor,
    legal: Tensor,
    actions: Tensor,
    old_logp: Tensor,
    returns: Option<Tensor>,
    advantages: Tensor,
    sequences: Option<SeatSequences>,
}

impl Batch {
    pub(super) fn from_games(
        episodes: &[Episode],
        first_round: bool,
        targets: PolicyTargets<'_>,
        device: Device,
        final_game_positions: usize,
    ) -> Result<Self> {
        let rows = episodes.len() * 2;
        let mut tokens = vec![[0.; STEP_FEATURES]; rows * MAX_SEQ_LEN];
        let mut positions = Vec::new();
        let mut masks = Vec::new();
        let mut actions = Vec::new();
        let mut old_logp = Vec::new();
        let mut returns = Vec::new();
        let mut advantages = Vec::new();
        let mut owners = Vec::new();
        let mut lengths = Vec::new();
        for (game, episode) in episodes.iter().enumerate() {
            for (seat, row) in episode.players.iter().enumerate() {
                let start = (2 * game + seat) * MAX_SEQ_LEN;
                tokens[start..start + row.steps.len()].copy_from_slice(&row.steps);
                let mut remaining = 0.0;
                let first_decision = positions.len();
                for d in row.decisions.iter().rev() {
                    // A short benchmark can stop partway through the last game.
                    // The full suffix still contributes to its Monte Carlo returns.
                    if game + 1 == episodes.len() && d.position >= final_game_positions {
                        remaining += d.reward;
                        continue;
                    }
                    positions.push((start + d.position) as i64);
                    masks.extend_from_slice(&d.mask);
                    actions.push(d.action);
                    old_logp.push(d.logp);
                    match targets {
                        PolicyTargets::GroupedActions(scores) => {
                            advantages.push(scores[game][seat])
                        }
                        PolicyTargets::SeatSequences(_) => {}
                        PolicyTargets::Returns => {
                            remaining += d.reward;
                            returns.push(remaining);
                            advantages.push(if first_round {
                                remaining
                            } else {
                                remaining - d.value
                            });
                        }
                    }
                }
                if let PolicyTargets::SeatSequences(scores) = targets
                    && positions.len() > first_decision
                {
                    owners.resize(positions.len(), lengths.len() as i64);
                    lengths.push((positions.len() - first_decision) as f32);
                    advantages.push(scores[game][seat]);
                }
                if matches!(targets, PolicyTargets::Returns) && remaining != episode.score(seat) {
                    return Err(format!("seat {seat}: returns do not sum to terminal score").into());
                }
            }
        }
        Ok(Self {
            tokens: Tensor::from_slice(tokens.as_flattened())
                .view([rows as i64, MAX_SEQ_LEN as i64, STEP_FEATURES as i64])
                .to_device(device),
            positions: Tensor::from_slice(&positions).to_device(device),
            legal: Tensor::from_slice(&masks)
                .view([-1, POLICY_ACTION_COUNT as i64])
                .to_device(device),
            actions: Tensor::from_slice(&actions).unsqueeze(1).to_device(device),
            old_logp: Tensor::from_slice(&old_logp).to_device(device),
            returns: matches!(targets, PolicyTargets::Returns)
                .then(|| Tensor::from_slice(&returns).to_device(device)),
            advantages: Tensor::from_slice(&advantages).to_device(device),
            sequences: matches!(targets, PolicyTargets::SeatSequences(_)).then(|| SeatSequences {
                owners: Tensor::from_slice(&owners).to_device(device),
                lengths: Tensor::from_slice(&lengths).to_device(device),
            }),
        })
    }

    pub(super) fn update(
        &self,
        net: &ActorCritic,
        optimizer: &mut nn::Optimizer,
        pass: usize,
        clip: PolicyClip,
    ) -> Result<([f64; 4], Option<SequenceClipStats>)> {
        let states = net
            .encode_steps(&self.tokens)
            .flatten(0, 1)
            .index_select(0, &self.positions);
        let logp = net
            .policy_logits(&states, &self.legal)
            .log_softmax(-1, Kind::Float)
            .gather(1, &self.actions, false)
            .squeeze_dim(1);
        let log_ratios = logp - &self.old_logp;
        let ratio = match &self.sequences {
            Some(sequences) => sequences.ratios(&log_ratios),
            None => log_ratios.exp(),
        };
        let delta = (&ratio - 1.).abs();
        let max_delta = delta.max().double_value(&[]);
        let (low, high) = clip.bounds();
        let outside = ratio.lt(low).logical_or(&ratio.gt(high));
        let clip_fraction = outside
            .to_kind(Kind::Float)
            .mean(Kind::Float)
            .double_value(&[]);
        let policy = -clip.surrogate(&ratio, &self.advantages).mean(Kind::Float);
        let value = self
            .returns
            .as_ref()
            .map(|targets| net.value(&states).mse_loss(targets, Reduction::Mean));
        let metrics = [
            max_delta,
            clip_fraction,
            policy.double_value(&[]),
            value.as_ref().map_or(0., |v| v.double_value(&[])),
        ];
        if !metrics.iter().all(|x| x.is_finite()) || (pass == 1 && max_delta > 0.002) {
            return Err(format!("invalid policy replay on pass {pass}: {metrics:?}").into());
        }
        let sequence_clips = self.sequences.as_ref().map(|sequences| {
            let active = ratio
                .gt(high)
                .logical_and(&self.advantages.gt(0.))
                .logical_or(&ratio.lt(low).logical_and(&self.advantages.lt(0.)));
            SequenceClipStats {
                trajectories: ratio.size()[0],
                active: active.sum(Kind::Int64).int64_value(&[]),
                clipped_decisions: sequences
                    .lengths
                    .masked_fill(&active.logical_not(), 0.)
                    .sum(Kind::Int64)
                    .int64_value(&[]),
            }
        });
        if self.sequences.is_some() && pass == 1 {
            let action_replay_error = (log_ratios.exp() - 1.).abs().max().double_value(&[]);
            if !action_replay_error.is_finite() || action_replay_error > 0.002 {
                return Err(format!(
                    "invalid action replay before GSPO update: {action_replay_error}"
                )
                .into());
            }
        }
        let loss = match value {
            Some(value) => policy + value * 0.5,
            None => policy,
        };
        optimizer.backward_step_clip_norm(&loss, 1.0);
        Ok((metrics, sequence_clips))
    }
}
