use crate::session::GdGameSession;
use cards3k_rs::{Action, AvatarId, Event, GameSession, WaitingFor};
use safetensors::SafeTensors;
use tch::{Device, Tensor, nn};
use training::{
    ActorCritic,
    encoding::{DecisionEncoder, DecisionToken},
    network::build_network_with_size,
    policy::LegalPolicyActions,
};

pub(crate) struct ModelOpponent {
    net: ActorCritic,
    seat: AvatarId,
    encoder: DecisionEncoder,
    prefix: Vec<DecisionToken>,
}

impl ModelOpponent {
    pub fn load(model: i64, seat: AvatarId) -> Result<Self, Box<dyn std::error::Error>> {
        let weights: &[u8] = match model {
            GdGameSession::MODEL_PPO => include_bytes!("../models/ppo-200k.safetensors"),
            GdGameSession::MODEL_GRPPO => include_bytes!("../models/grppo-200k.safetensors"),
            GdGameSession::MODEL_GRPO => include_bytes!("../models/grpo-200k.safetensors"),
            GdGameSession::MODEL_GSPO => include_bytes!("../models/gspo-200k.safetensors"),
            _ => return Err("unknown model".into()),
        };
        let _guard = tch::no_grad_guard();
        let store = nn::VarStore::new(Device::Cpu);
        let net = build_network_with_size(&store.root(), 4, 192);
        let data = SafeTensors::deserialize(weights)?;
        for (name, mut variable) in store.variables() {
            let tensor = Tensor::try_from(data.tensor(&name)?)?;
            if variable.size() != tensor.size() {
                return Err(format!("unexpected shape for {name}").into());
            }
            variable.f_copy_(&tensor)?;
        }
        Ok(Self {
            net,
            seat,
            encoder: DecisionEncoder::new(seat),
            prefix: Vec::new(),
        })
    }

    pub fn observe(&mut self, game: &GameSession, events: &[Event]) {
        // Record the opening decision and every accepted action, including the human's casts.
        // A rejected move is still the same decision.
        if (self.prefix.is_empty()
            || events
                .iter()
                .any(|e| matches!(e, Event::ActionAccepted { .. })))
            && let Some(token) = self.encoder.token(game)
        {
            self.prefix.push(token);
        }
    }

    pub fn choose(&self, game: &GameSession, seat: AvatarId) -> Option<Action> {
        if seat != self.seat
            || game.state() != (WaitingFor::AvatarAction { avatar_id: seat })
            || self.prefix.is_empty()
        {
            return None;
        }
        let _guard = tch::no_grad_guard();
        let legal = LegalPolicyActions::new(game);
        let state = self.net.encode_prefix(&self.prefix, Device::Cpu);
        let mask = Tensor::from_slice(&legal.mask()).unsqueeze(0);
        let id = self
            .net
            .policy_logits(&state, &mask)
            .argmax(-1, false)
            .int64_value(&[0]);
        legal.get(id as usize).cloned()
    }
}
