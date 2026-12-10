use tch::Tensor;

pub mod encoding;
pub mod history;
pub mod network;
pub mod policy;
pub mod teacher;
pub use network::{ActorCritic, build_network};

/// Mean REINFORCE loss for a batch of sampled actions.
///
/// `logits` has shape `[batch, actions]`. `actions` (int64 indices) and
/// `returns` each have shape `[batch]`. All tensors must be on the same device.
pub fn policy_gradient_loss(logits: &Tensor, actions: &Tensor, returns: &Tensor) -> Tensor {
    let log_probs = logits.log_softmax(-1, logits.kind());
    let selected = log_probs
        .gather(1, &actions.unsqueeze(1), false)
        .squeeze_dim(1);
    -(selected * returns.detach()).mean(logits.kind())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tch::{Device, nn, nn::OptimizerConfig};

    fn check_policy_update(device: Device) {
        let store = nn::VarStore::new(device);
        let logits = store.root().zeros("logits", &[2, 2]);
        let actions = Tensor::from_slice(&[0_i64, 1]).to_device(device);
        let returns = Tensor::from_slice(&[1.0_f32, 2.0]).to_device(device);
        let mut optimizer = nn::Sgd::default().build(&store, 0.2).unwrap();

        let loss = policy_gradient_loss(&logits, &actions, &returns);
        let before = loss.double_value(&[]);
        assert!((before - 1.5 * std::f64::consts::LN_2).abs() < 1e-6);
        loss.backward();
        let expected = Tensor::from_slice(&[-0.25_f32, 0.25, 0.5, -0.5])
            .reshape([2, 2])
            .to_device(device);
        assert!(logits.grad().allclose(&expected, 1e-6, 1e-6, false));

        optimizer.step();
        let after = policy_gradient_loss(&logits, &actions, &returns);
        assert!(after.double_value(&[]) < before);
    }

    #[test]
    fn cpu_policy_update() {
        check_policy_update(Device::Cpu);
    }

    #[cfg(feature = "cuda")]
    #[test]
    fn cuda_policy_update() {
        check_policy_update(Device::Cuda(0));
    }
}
