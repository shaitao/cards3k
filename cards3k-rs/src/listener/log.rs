use crate::{AvatarId, Event, STRATEGY_POWER_SCALE, WaitingFor, game::GameSessionInner};

use super::EventListener;

/// 使用 `println!` 输出对局过程的日志监听器。
#[derive(Debug, Default, Clone, Copy)]
pub struct LogListener;

impl LogListener {
    pub const fn new() -> Self {
        Self
    }

    pub fn log_avatars(&mut self, avatars: &[crate::Avatar]) {
        for avatar in avatars {
            println!(
                "{:?} 起手 {} 张：{}",
                avatar.id(),
                avatar.hand().cards().len(),
                format_cards(avatar.hand().cards())
            );
        }
    }

    pub(crate) fn log_initial_state(&mut self, game: &GameSessionInner) {
        self.log_avatars(game.avatars());
    }
}

impl EventListener for LogListener {
    fn on_registered(&mut self, game: &mut GameSessionInner) {
        self.log_initial_state(game);
    }

    fn on_event(&mut self, game: &mut GameSessionInner, event: &Event) {
        match event {
            Event::Parallel(events) => {
                for event in events {
                    self.on_event(game, event);
                }
            }
            Event::GameStarted => println!("对局开始。"),
            Event::CardsDealt { avatar_id, cards } => {
                println!(
                    "{} 发到 {} 张牌：{}。",
                    avatar_label(game, *avatar_id),
                    cards.len(),
                    format_cards(cards)
                );
            }
            Event::CardTransformed {
                avatar_id,
                from,
                to,
            } => {
                println!(
                    "{} 将 {} 变为 {}。",
                    avatar_label(game, *avatar_id),
                    from,
                    to
                );
            }
            Event::GameEnded { winner } => {
                println!("对局结束，胜者：{}。", avatar_label(game, *winner));
            }
            Event::TurnStarted { avatar_id } => {
                println!("{} 的回合开始。", avatar_label(game, *avatar_id));
            }
            Event::TurnEnded { avatar_id } => {
                println!("{} 的回合结束。", avatar_label(game, *avatar_id));
            }
            Event::Wait(WaitingFor::AvatarAction { avatar_id, .. }) => {
                println!("等待 {} 行动。", avatar_label(game, *avatar_id));
            }
            Event::Wait(WaitingFor::None) => {
                println!("没有等待输入。");
            }
            Event::CardsPlayed { avatar_id, pattern } => {
                println!("{} 出牌 {}。", avatar_label(game, *avatar_id), pattern);
            }
            Event::ScoreEffectTriggered {
                avatar_id,
                source_id,
                effect_type,
                score_bonus_units,
                multiplier_bonus,
            } => {
                println!(
                    "{} 触发计分效果 {:?}，来源 {}，积分单位 +{}，倍率 +{}。",
                    avatar_label(game, *avatar_id),
                    effect_type,
                    source_id,
                    score_bonus_units,
                    multiplier_bonus
                );
            }
            Event::StrategyPowerChanged {
                avatar_id,
                source_id,
                amount,
            } => {
                println!(
                    "{} 策力 {:+.1}，来源 {}。",
                    avatar_label(game, *avatar_id),
                    strategy_power_display_value(*amount),
                    source_id
                );
            }
            Event::StrategyPowerCostChanged {
                avatar_id,
                source_id,
                skill,
                coefficient_delta_percent,
            } => {
                println!(
                    "{} 策力消耗系数 {:+}%，技能 {:?}，来源 {}。",
                    avatar_label(game, *avatar_id),
                    coefficient_delta_percent,
                    skill,
                    source_id
                );
            }
            Event::TurnPassed { avatar_id } => {
                println!("{} 不要。", avatar_label(game, *avatar_id));
            }
            Event::TurnTimedOut { avatar_id } => {
                println!("{} 超时。", avatar_label(game, *avatar_id));
            }
            Event::ActionAccepted { action } => {
                println!("动作已接受：{action:?}。");
            }
            Event::ActionRejected { action, reason } => {
                println!("动作被拒绝：{action:?}，原因：{reason:?}。");
            }
        }
    }
}

fn format_cards(cards: &[crate::Card]) -> String {
    cards
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("、")
}

fn avatar_label(game: &GameSessionInner, avatar_id: AvatarId) -> String {
    game.avatars()
        .iter()
        .find(|avatar| avatar.id() == avatar_id)
        .map(|avatar| format!("{:?}", avatar.id()))
        .unwrap_or_else(|| format!("{avatar_id:?}"))
}

fn strategy_power_display_value(units: i64) -> f64 {
    units as f64 / STRATEGY_POWER_SCALE as f64
}
