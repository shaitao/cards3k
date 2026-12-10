use tch::{Tensor, nn};

use super::{ATTENTION_HEADS, MAX_SEQ_LEN, mlp};
use crate::encoding::STEP_FEATURES;

const RMS_EPS: f64 = 1e-5;

fn rms_norm(path: nn::Path<'_>, width: i64) -> nn::Func<'static> {
    let scale = path.ones("weight", &[width]);
    nn::func(move |x| x.rms_norm([width], Some(&scale), RMS_EPS))
}

pub(super) struct Transformer {
    input: nn::Linear,
    stack: DecoderStack,
}

impl Transformer {
    pub(super) fn new(path: &nn::Path<'_>, depth: usize, width: i64) -> Self {
        Self {
            input: nn::linear(
                path / "input",
                STEP_FEATURES as i64,
                width,
                Default::default(),
            ),
            stack: DecoderStack::new(path, depth, width),
        }
    }

    /// The full [B,T,79] tensor is projected in one operation.
    pub(super) fn forward(&self, tokens: &Tensor) -> Tensor {
        self.stack.forward(&tokens.apply(&self.input))
    }
}

pub(super) struct DecoderStack {
    positions: Tensor,
    blocks: Vec<DecoderBlock>,
    norm: nn::Func<'static>,
}

impl DecoderStack {
    pub(super) fn new(path: &nn::Path<'_>, depth: usize, width: i64) -> Self {
        Self {
            positions: path.var(
                "positions",
                &[MAX_SEQ_LEN as i64, width],
                nn::Init::Randn {
                    mean: 0.0,
                    stdev: 0.02,
                },
            ),
            blocks: (0..depth)
                .map(|i| DecoderBlock::new(&(path / format!("block_{i}")), width))
                .collect(),
            norm: rms_norm(path / "norm", width),
        }
    }

    pub(super) fn forward(&self, tokens: &Tensor) -> Tensor {
        let positions = self.positions.narrow(0, 0, tokens.size()[1]);
        let mut hidden = tokens + positions;
        for block in &self.blocks {
            hidden = block.forward(&hidden);
        }
        hidden.apply(&self.norm)
    }
}

struct DecoderBlock {
    attention_norm: nn::Func<'static>,
    qkv: nn::Linear,
    output: nn::Linear,
    ffn_norm: nn::Func<'static>,
    ffn: nn::Sequential,
}

impl DecoderBlock {
    fn new(path: &nn::Path<'_>, width: i64) -> Self {
        Self {
            attention_norm: rms_norm(path / "attention_norm", width),
            qkv: nn::linear(path / "qkv", width, 3 * width, Default::default()),
            output: nn::linear(path / "output", width, width, Default::default()),
            ffn_norm: rms_norm(path / "ffn_norm", width),
            ffn: mlp(&(path / "ffn"), width, 2 * width, width),
        }
    }

    fn forward(&self, tokens: &Tensor) -> Tensor {
        let (batch, steps, width) = tokens.size3().expect("expected a token sequence");
        let qkv = tokens
            .apply(&self.attention_norm)
            .apply(&self.qkv)
            .view([batch, steps, 3, ATTENTION_HEADS, width / ATTENTION_HEADS])
            .permute([2, 0, 3, 1, 4])
            .unbind(0);
        let attended = Tensor::scaled_dot_product_attention(
            &qkv[0],
            &qkv[1],
            &qkv[2],
            None::<&Tensor>,
            0.0,
            true,
            None,
            false,
        )
        .transpose(1, 2)
        .reshape([batch, steps, width]);
        let hidden = tokens + attended.apply(&self.output);
        let update = hidden.apply(&self.ffn_norm).apply(&self.ffn);
        hidden + update
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tch::{Device, Kind};

    #[test]
    fn rms_norm_scales_each_token_without_centering() {
        let store = nn::VarStore::new(Device::Cpu);
        let width = crate::network::DEFAULT_WIDTH;
        let norm = rms_norm(store.root(), width);
        let input = Tensor::from_slice(&[0.0_f32, 2.0, 1.0, 1.0])
            .view([2, 2])
            .repeat([1, width / 2]);
        let expected = Tensor::from_slice(&[
            0.0_f32,
            2.0 / (2.0 + RMS_EPS as f32).sqrt(),
            1.0 / (1.0 + RMS_EPS as f32).sqrt(),
            1.0 / (1.0 + RMS_EPS as f32).sqrt(),
        ])
        .view([2, 2])
        .repeat([1, width / 2]);
        assert!(input.apply(&norm).allclose(&expected, 1e-6, 1e-6, false));
    }

    #[test]
    fn later_tokens_cannot_change_an_earlier_representation() {
        let store = nn::VarStore::new(Device::Cpu);
        let transformer = Transformer::new(
            &store.root(),
            crate::network::DEFAULT_DEPTH,
            crate::network::DEFAULT_WIDTH,
        );
        let prefix = Tensor::randn([1, 3, STEP_FEATURES as i64], (Kind::Float, Device::Cpu));
        let suffix = Tensor::randn([1, 4, STEP_FEATURES as i64], (Kind::Float, Device::Cpu));
        let full = transformer.forward(&Tensor::cat(&[&prefix, &suffix], 1));
        let expected = transformer.forward(&prefix);
        assert!(expected.allclose(&full.narrow(1, 0, 3), 1e-4, 1e-5, false));
    }
}
