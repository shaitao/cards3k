//! One causal representation and one fixed policy action space per decision position.

use std::path::Path;
use tch::{Device, TchError, Tensor, nn};
mod legacy;
mod transformer;
use legacy::LegacyEncoder;
use transformer::Transformer;

use crate::encoding::{DecisionToken, STEP_FEATURES};
pub use crate::encoding::{HAND_FEATURES, STATE_FEATURES};
pub use crate::policy::POLICY_ACTION_COUNT;
/// Maximum number of causal positions in one forward pass.
pub const MAX_SEQ_LEN: usize = 128;
pub const DEFAULT_DEPTH: usize = 3;

pub const DEFAULT_WIDTH: i64 = 160;
pub const ATTENTION_HEADS: i64 = 4;
enum Encoder {
    Sequence(Transformer),
    Legacy(LegacyEncoder),
}

pub struct ActorCritic {
    encoder: Encoder,
    policy_head: nn::Linear,
    value_head: nn::Sequential,
}

/// Registers the shared encoder and both heads in the caller's variable store.
pub fn build_network(path: &nn::Path<'_>) -> ActorCritic {
    build_network_with_depth(path, DEFAULT_DEPTH)
}

/// Builds a trainable RMSNorm model with the requested number of blocks.
pub fn build_network_with_depth(path: &nn::Path<'_>, depth: usize) -> ActorCritic {
    build_network_with_size(path, depth, DEFAULT_WIDTH)
}

/// Builds a sequence model with `width` channels shared by all decoder blocks.
pub fn build_network_with_size(path: &nn::Path<'_>, depth: usize, width: i64) -> ActorCritic {
    build(path, depth, width, true)
}

/// Restores the hidden width and input layout from an RMSNorm checkpoint.
pub fn load_network_for_inference(
    checkpoint: &Path,
    depth: usize,
    device: Device,
) -> Result<ActorCritic, TchError> {
    let tensors = match checkpoint.extension().and_then(|ext| ext.to_str()) {
        Some("safetensors") => Tensor::read_safetensors(checkpoint),
        Some("bin" | "pt") => Tensor::loadz_multi_with_device(checkpoint, Device::Cpu),
        _ => Tensor::load_multi_with_device(checkpoint, Device::Cpu),
    }?;
    let tensors: std::collections::HashMap<_, _> = tensors.into_iter().collect();
    let width = tensors
        .get("encoder.norm.weight")
        .ok_or_else(|| {
            TchError::TensorNameNotFound(
                "encoder.norm.weight".into(),
                checkpoint.display().to_string(),
            )
        })?
        .size1()?;
    if width <= 0 || width % ATTENTION_HEADS != 0 {
        return Err(TchError::Shape(format!("invalid checkpoint width {width}")));
    }
    let split_sequence = tensors.contains_key("sequence_inputs_v1");
    let sequence_inputs = split_sequence || tensors.contains_key("encoder.input.weight");
    if tensors.contains_key("encoder.norm.bias") {
        return Err(TchError::FileFormat(
            "inference requires an RMSNorm checkpoint; found a LayerNorm bias".into(),
        ));
    }
    drop(tensors);
    let mut weights = nn::VarStore::new(device);
    let net = build(&weights.root(), depth, width, sequence_inputs);
    if split_sequence {
        warm_start(&mut weights, checkpoint)?;
    } else {
        weights.load(checkpoint)?;
    }
    Ok(net)
}

/// Initialize a sequence model from an earlier two-projection checkpoint by joining the
/// two weight matrices along the feature dimension and summing their biases.
pub fn warm_start(store: &mut nn::VarStore, checkpoint: &Path) -> Result<(), TchError> {
    let mut missing = store.load_partial(checkpoint)?;
    if missing.is_empty() {
        return Ok(());
    }
    missing.sort();
    if missing != ["encoder.input.bias", "encoder.input.weight"] {
        return Err(TchError::TensorNameNotFound(
            missing.join(", "),
            checkpoint.display().to_string(),
        ));
    }
    let mut variables = store.variables();
    let width = variables["encoder.input.bias"].size1()?;
    let mut source = nn::VarStore::new(store.device());
    let state = nn::linear(
        source.root() / "encoder" / "state",
        STATE_FEATURES,
        width,
        Default::default(),
    );
    let action = nn::linear(
        source.root() / "encoder" / "action",
        crate::history::HISTORY_FEATURES as i64,
        width,
        Default::default(),
    );
    source.load(checkpoint)?;
    tch::no_grad(|| {
        variables
            .get_mut("encoder.input.weight")
            .unwrap()
            .f_copy_(&Tensor::cat(&[state.ws, action.ws], 1))?;
        variables
            .get_mut("encoder.input.bias")
            .unwrap()
            .f_copy_(&(state.bs.unwrap() + action.bs.unwrap()))
    })
}

fn build(path: &nn::Path<'_>, depth: usize, width: i64, sequence_inputs: bool) -> ActorCritic {
    assert!(depth > 0, "expected at least one Transformer block");
    assert!(
        width > 0 && width % ATTENTION_HEADS == 0,
        "width must be a positive multiple of {ATTENTION_HEADS}"
    );
    let encoder = if sequence_inputs {
        Encoder::Sequence(Transformer::new(&(path / "encoder"), depth, width))
    } else {
        Encoder::Legacy(LegacyEncoder::new(&(path / "encoder"), depth, width))
    };
    let policy_head = nn::linear(
        path / "policy",
        width,
        POLICY_ACTION_COUNT as i64,
        Default::default(),
    );
    let value_head = mlp(&(path / "value"), width, width, 1);
    ActorCritic {
        encoder,
        policy_head,
        value_head,
    }
}

fn mlp(path: &nn::Path<'_>, input_size: i64, hidden_size: i64, output_size: i64) -> nn::Sequential {
    nn::seq()
        .add(nn::linear(
            path / "hidden",
            input_size,
            2 * hidden_size,
            Default::default(),
        ))
        .add_fn(swiglu)
        .add(nn::linear(
            path / "out",
            hidden_size,
            output_size,
            Default::default(),
        ))
}

fn swiglu(projected: &Tensor) -> Tensor {
    let gate_and_value = projected.chunk(2, -1);
    gate_and_value[0].silu() * &gate_and_value[1]
}

impl ActorCritic {
    pub fn width(&self) -> i64 {
        self.policy_head.ws.size()[1]
    }

    pub fn uses_sequence_inputs(&self) -> bool {
        matches!(self.encoder, Encoder::Sequence(_))
    }

    /// Right-padded [batch, time, 79] -> [batch, time, width]. Each row is one observer.
    pub fn encode_steps(&self, steps: &Tensor) -> Tensor {
        assert!(
            matches!(steps.size().as_slice(), [_, t, w] if (1..=MAX_SEQ_LEN as i64).contains(t) && *w == STEP_FEATURES as i64)
        );
        match &self.encoder {
            Encoder::Sequence(net) => net.forward(steps),
            Encoder::Legacy(_) => panic!("legacy checkpoint expects public action histories"),
        }
    }

    /// Live inference: call after appending this pre-action token to the observer's history.
    pub fn encode_prefix(&self, prefix: &[DecisionToken], device: Device) -> Tensor {
        assert!(!prefix.is_empty());
        let prefix = &prefix[prefix.len().saturating_sub(MAX_SEQ_LEN)..];
        let steps = Tensor::from_slice(prefix.as_flattened())
            .view([1, prefix.len() as i64, STEP_FEATURES as i64])
            .to_device(device);
        self.encode_steps(&steps).select(1, prefix.len() as i64 - 1)
    }

    /// Encodes opening decisions with empty histories, returning `[batch, width]`.
    pub fn encode_state(&self, observation: &Tensor) -> Tensor {
        if self.uses_sequence_inputs() {
            return self
                .encode_steps(
                    &observation
                        .constant_pad_nd([0, crate::history::HISTORY_FEATURES as i64])
                        .unsqueeze(1),
                )
                .squeeze_dim(1);
        }
        let batch = observation
            .size2()
            .expect("expected batched observations")
            .0 as usize;
        self.encode_with_history(observation, &vec![&[][..]; batch])
    }

    /// Legacy action-history checkpoints: one decision per row of `observation` (`[batch, 60]`). Each history
    /// contains both players' public actions, oldest first, strictly before that
    /// decision and relative to that row's player. The latest 127 actions and
    /// the current state form the context. Returns state embeddings `[batch, width]`.
    pub fn encode_with_history(
        &self,
        observation: &Tensor,
        histories: &[&[crate::history::ActionToken]],
    ) -> Tensor {
        let Encoder::Legacy(encoder) = &self.encoder else {
            assert!(
                histories.len() as i64 == observation.size()[0]
                    && histories.iter().all(|h| h.is_empty()),
                "sequence checkpoints need per-position observations; use encode_prefix or encode_steps"
            );
            return self.encode_state(observation);
        };
        assert!(
            matches!(observation.size().as_slice(), [_, STATE_FEATURES]),
            "expected current observations [batch, {STATE_FEATURES}]"
        );
        assert_eq!(
            observation.size()[0] as usize,
            histories.len(),
            "expected one history per observation"
        );
        encoder.encode(observation, histories)
    }

    /// Projects each position independently: [B,H] or [B,T,H] -> [B,K] or [B,T,K].
    pub fn raw_policy_logits(&self, state: &Tensor) -> Tensor {
        assert_eq!(
            state.size().last(),
            Some(&self.width()),
            "expected Transformer state embeddings"
        );
        state.apply(&self.policy_head)
    }

    /// Masks the logits for choosing a move in a live game. Each boolean mask
    /// row must enable at least one action. Illegal IDs receive negative infinity.
    pub fn policy_logits(&self, state: &Tensor, legal: &Tensor) -> Tensor {
        assert_eq!(
            legal.kind(),
            tch::Kind::Bool,
            "expected a boolean policy mask"
        );
        let logits = self.raw_policy_logits(state);
        assert_eq!(
            legal.size(),
            logits.size(),
            "expected a fixed-size mask per decision"
        );
        logits.masked_fill(&legal.logical_not(), f64::NEG_INFINITY)
    }

    /// Estimates one return per visible state, retaining the batch and optional time axes.
    pub fn value(&self, state: &Tensor) -> Tensor {
        state.apply(&self.value_head).squeeze_dim(-1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::{HISTORY_FEATURES, RANK_OFFSET};
    use tch::{Device, Kind, Reduction};

    #[test]
    fn swiglu_gates_each_value_on_the_last_axis() {
        let input = Tensor::from_slice(&[-1.0_f32, 1.0, 3.0, -2.0])
            .reshape([1, 1, 4])
            .set_requires_grad(true);
        let output = swiglu(&input);
        let expected = Tensor::from_slice(&[-0.8068243_f32, -1.4621172]).reshape([1, 1, 2]);
        assert!(output.allclose(&expected, 1e-6, 1e-6, false));
        output.sum(Kind::Float).backward();
        let expected_grad =
            Tensor::from_slice(&[0.21698846_f32, -1.8553411, -0.26894143, 0.7310586])
                .reshape([1, 1, 4]);
        assert!(input.grad().allclose(&expected_grad, 1e-6, 1e-6, false));
    }

    fn check_actor_critic(device: Device) {
        use crate::{
            encoding::DecisionEncoder,
            policy::{LegalPolicyActions, PASS, policy_action_id},
            teacher::{teacher_action, training_game},
        };
        let store = nn::VarStore::new(device);
        let net = build_network_with_depth(&store.root(), 4);
        let mut game = training_game(42);
        let mut encoders = game
            .avatars()
            .each_ref()
            .map(|p| DecisionEncoder::new(p.id()));
        let first_actor = game.current_avatar();
        let first = encoders.each_mut().map(|enc| enc.token(&game).unwrap());
        let first_legal = LegalPolicyActions::new(&game);
        let opening = teacher_action(&game).unwrap();
        let first_label = policy_action_id(&game, &opening).unwrap();
        game.next_events(opening);
        let second_actor = game.current_avatar();
        let second = encoders.each_mut().map(|enc| enc.token(&game).unwrap());
        let second_legal = LegalPolicyActions::new(&game);
        let second_label = policy_action_id(&game, &teacher_action(&game).unwrap()).unwrap();
        let steps = [first[0], second[0], first[1], second[1]];
        let sequence = net.encode_steps(
            &Tensor::from_slice(steps.as_flattened())
                .view([2, 2, STEP_FEATURES as i64])
                .to_device(device),
        );
        let sequence_logits = net.raw_policy_logits(&sequence);
        assert_eq!(sequence_logits.size(), [2, 2, 12_668]);
        assert_eq!(net.value(&sequence).size(), [2, 2]);
        for (seat, row) in steps.chunks_exact(2).enumerate() {
            for t in 0..2 {
                let live = net.raw_policy_logits(&net.encode_prefix(&row[..=t], device));
                let batched = sequence_logits.get(seat as i64).get(t as i64);
                assert!(live.squeeze_dim(0).allclose(&batched, 1e-4, 2e-5, false));
            }
        }
        let legal = Tensor::from_slice(&[first_legal.mask(), second_legal.mask()].concat())
            .reshape([2, POLICY_ACTION_COUNT as i64])
            .to_device(device);
        let state = Tensor::stack(
            &[
                sequence.get(first_actor as i64).get(0),
                sequence.get(second_actor as i64).get(1),
            ],
            0,
        );
        assert_eq!(state.size(), [2, DEFAULT_WIDTH]);
        let raw = net.raw_policy_logits(&state);
        assert_eq!(raw.size(), [2, 12_668]);
        assert_eq!(raw.isfinite().all().int64_value(&[]), 1);
        let logits = net.policy_logits(&state, &legal);
        let probs = logits.softmax(-1, Kind::Float);
        assert_eq!(
            probs
                .masked_select(&legal.logical_not())
                .sum(Kind::Float)
                .double_value(&[]),
            0.0
        );
        assert_eq!(logits.double_value(&[0, PASS as i64]), f64::NEG_INFINITY);
        assert!(logits.double_value(&[1, PASS as i64]).is_finite());
        let greedy = logits.argmax(-1, false);
        for (row, actions) in [&first_legal, &second_legal].iter().enumerate() {
            assert!(
                actions
                    .get(greedy.int64_value(&[row as i64]) as usize)
                    .is_some()
            );
        }

        let values = net.value(&state);
        assert_eq!(values.size(), [2]);
        let targets = Tensor::from_slice(&[1.0_f32, -1.0]).to_device(device);
        let actions =
            Tensor::from_slice(&[first_label as i64, second_label as i64]).to_device(device);
        let policy_loss = raw.cross_entropy_for_logits(&actions);
        assert!(policy_loss.double_value(&[]).is_finite());
        let value_loss = values.mse_loss(&targets, Reduction::Mean);
        (policy_loss + value_loss).backward();
        let params = store.variables();
        assert_eq!(
            params["encoder.input.weight"].size(),
            [DEFAULT_WIDTH, STEP_FEATURES as i64]
        );
        assert!(
            !params
                .keys()
                .any(|key| key.starts_with("encoder.state.") || key.starts_with("encoder.action."))
        );
        assert!(!params.keys().any(|name| name.ends_with("norm.bias")));
        for name in [
            "encoder.input.weight",
            "encoder.input.bias",
            "encoder.positions",
            "encoder.block_0.qkv.weight",
            "encoder.block_1.ffn.hidden.weight",
            "encoder.block_2.ffn.hidden.weight",
            "encoder.block_3.attention_norm.weight",
            "encoder.block_3.ffn_norm.weight",
            "encoder.norm.weight",
            "policy.weight",
            "value.out.weight",
        ] {
            let norm = params[name].grad().norm().double_value(&[]);
            assert!(
                norm.is_finite() && norm > 0.0,
                "missing gradient for {name}"
            );
        }
    }

    #[test]
    fn cpu_actor_critic() {
        check_actor_critic(Device::Cpu);
    }

    #[test]
    fn warm_start_joins_the_old_projection_weights_in_token_order() {
        let old = nn::VarStore::new(Device::Cpu);
        let _legacy = build(&old.root(), 1, DEFAULT_WIDTH, false);
        let path = std::env::temp_dir().join(format!(
            "cards3k-projection-{}.safetensors",
            rand::random::<u128>()
        ));
        old.save(&path).unwrap();
        let mut new = nn::VarStore::new(Device::Cpu);
        let _sequence = build_network_with_depth(&new.root(), 1);
        let result = warm_start(&mut new, &path);
        std::fs::remove_file(path).unwrap();
        result.unwrap();
        let steps = Tensor::randn([3, 4, STEP_FEATURES as i64], (Kind::Float, Device::Cpu));
        let a = old.variables();
        let b = new.variables();
        let expected = steps
            .narrow(-1, 0, STATE_FEATURES)
            .linear(&a["encoder.state.weight"], Some(&a["encoder.state.bias"]))
            + steps
                .narrow(-1, STATE_FEATURES, HISTORY_FEATURES as i64)
                .linear(&a["encoder.action.weight"], Some(&a["encoder.action.bias"]));
        let actual = steps.linear(&b["encoder.input.weight"], Some(&b["encoder.input.bias"]));
        assert!(actual.allclose(&expected, 1e-5, 1e-5, false));
    }

    #[test]
    fn restored_predictions_match_checkpoint_width_and_input_layout() {
        let observation = Tensor::ones([2, STATE_FEATURES], (Kind::Float, Device::Cpu));
        for (width, sequence) in [(192, true), (160, true), (128, true), (128, false)] {
            let store = nn::VarStore::new(Device::Cpu);
            let net = build(&store.root(), 1, width, sequence);
            let state = net.encode_state(&observation);
            let path = std::env::temp_dir().join(format!(
                "cards3k-norm-{}.safetensors",
                rand::random::<u128>()
            ));
            store.save(&path).unwrap();
            let loaded = load_network_for_inference(&path, 1, Device::Cpu);
            std::fs::remove_file(path).unwrap();
            let loaded = loaded.unwrap();
            assert_eq!(loaded.width(), width);
            assert_eq!(loaded.uses_sequence_inputs(), sequence);
            let restored = loaded.encode_state(&observation);
            assert!(
                net.raw_policy_logits(&state)
                    .equal(&loaded.raw_policy_logits(&restored))
            );
            assert!(net.value(&state).equal(&loaded.value(&restored)));
        }
    }

    #[test]
    fn inference_rejects_checkpoints_with_a_layer_norm_bias() {
        let store = nn::VarStore::new(Device::Cpu);
        let _net = build_network_with_depth(&store.root(), 1);
        let _bias = (store.root() / "encoder" / "norm").zeros("bias", &[DEFAULT_WIDTH]);
        let path = std::env::temp_dir().join(format!(
            "cards3k-layer-norm-{}.safetensors",
            rand::random::<u128>()
        ));
        store.save(&path).unwrap();
        let result = load_network_for_inference(&path, 1, Device::Cpu);
        std::fs::remove_file(path).unwrap();
        assert!(
            matches!(result, Err(TchError::FileFormat(reason)) if reason.contains("LayerNorm"))
        );
    }

    #[test]
    fn variable_histories_match_individual_decisions_and_keep_the_newest_actions() {
        let store = nn::VarStore::new(Device::Cpu);
        let net = build(&store.root(), DEFAULT_DEPTH, DEFAULT_WIDTH, false);
        let observation = Tensor::ones([1, STATE_FEATURES], (Kind::Float, Device::Cpu));
        let mut play = [0.0; HISTORY_FEATURES];
        play[1] = 1.0;
        play[RANK_OFFSET] = 1.0;
        let mut pass = [0.0; HISTORY_FEATURES];
        pass[0] = 1.0;
        pass[2] = 1.0;
        let short = [play, pass];
        let mut long = vec![pass; MAX_SEQ_LEN + 2];
        long[0] = play;
        let batch = net.encode_with_history(&observation.repeat([3, 1]), &[&[], &short, &long]);
        let opening = net.encode_state(&observation);
        let with_actions = net.encode_with_history(&observation, &[&short]);
        let suffix =
            net.encode_with_history(&observation, &[&long[long.len() - (MAX_SEQ_LEN - 1)..]]);
        for (i, expected) in [opening, with_actions, suffix].iter().enumerate() {
            assert!(
                batch
                    .get(i as i64)
                    .allclose(&expected.get(0), 1e-4, 1e-5, false)
            );
        }
        let reversed = net.encode_with_history(&observation, &[&[pass, play]]);
        assert!(!batch.get(1).allclose(&reversed.get(0), 1e-5, 1e-6, false));
    }

    #[cfg(feature = "cuda")]
    #[test]
    fn cuda_actor_critic() {
        check_actor_critic(Device::Cuda(0));
    }
}
