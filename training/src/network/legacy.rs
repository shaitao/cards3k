use super::{MAX_SEQ_LEN, STATE_FEATURES, transformer::DecoderStack};
use crate::history::{ActionToken, HISTORY_FEATURES};
use tch::{Tensor, nn};

/// Exact inference for checkpoints trained with action-only history tokens.
pub(super) struct LegacyEncoder {
    action: nn::Linear,
    state: nn::Linear,
    stack: DecoderStack,
}

impl LegacyEncoder {
    pub(super) fn new(path: &nn::Path<'_>, depth: usize, width: i64) -> Self {
        Self {
            action: nn::linear(
                path / "action",
                HISTORY_FEATURES as i64,
                width,
                Default::default(),
            ),
            state: nn::linear(path / "state", STATE_FEATURES, width, Default::default()),
            stack: DecoderStack::new(path, depth, width),
        }
    }

    pub(super) fn encode(&self, observation: &Tensor, histories: &[&[ActionToken]]) -> Tensor {
        let batch = observation.size()[0];
        let state = observation.apply(&self.state).unsqueeze(1);
        let actions = histories
            .iter()
            .map(|h| h.len())
            .max()
            .unwrap_or(0)
            .min(MAX_SEQ_LEN - 1);
        if actions == 0 {
            return self.stack.forward(&state).squeeze_dim(1);
        }

        // Right-pad each row; insert its state immediately after its last action.
        // Causal attention then excludes all padding from the gathered state.
        let mut padded = vec![[0.0; HISTORY_FEATURES]; histories.len() * actions];
        let mut lengths = Vec::with_capacity(histories.len());
        for (row, history) in padded.chunks_exact_mut(actions).zip(histories) {
            let len = history.len().min(actions);
            row[..len].copy_from_slice(&history[history.len() - len..]);
            lengths.push(len as i64);
        }
        let projected = Tensor::from_slice(padded.as_flattened())
            .reshape([batch, actions as i64, HISTORY_FEATURES as i64])
            .to_device(observation.device())
            .to_kind(observation.kind())
            .apply(&self.action);
        let state_index = Tensor::from_slice(&lengths)
            .to_device(observation.device())
            .reshape([batch, 1, 1])
            .expand([batch, 1, state.size()[2]], false);
        let tokens = projected
            .constant_pad_nd([0, 0, 0, 1])
            .scatter(1, &state_index, &state);
        self.stack
            .forward(&tokens)
            .gather(1, &state_index, false)
            .squeeze_dim(1)
    }
}
