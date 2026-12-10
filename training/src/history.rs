use crate::encoding::RANKS;
use cards3k_rs::{Action, AvatarId, Event, PatternKind, Rank, SkillKind};

/// Relative actor (self = 0), play/pass/Illusion flags, then counts of the 15
/// resolved ranks from three to big joker. The two players share this layout.
pub(crate) const RANK_OFFSET: usize = 4;
pub const HISTORY_FEATURES: usize = RANK_OFFSET + RANKS;
pub type ActionToken = [f32; HISTORY_FEATURES];

/// Builds a single player's view of the public actions in an episode prefix.
/// Pass only the events that happened before the decision being predicted.
pub fn public_action_history(observer: AvatarId, events: &[Event]) -> Vec<ActionToken> {
    let mut history = Vec::new();
    visit_public_actions(observer, events, &mut |token| history.push(token));
    history
}

pub(crate) fn visit_public_actions(
    observer: AvatarId,
    events: &[Event],
    visit: &mut impl FnMut(ActionToken),
) {
    for event in events {
        let mut token = [0.0; HISTORY_FEATURES];
        let (actor, kind) = match event {
            Event::Parallel(events) => {
                visit_public_actions(observer, events, visit);
                continue;
            }
            Event::CardsPlayed { avatar_id, pattern } => {
                token[RANK_OFFSET..].copy_from_slice(&played_ranks(pattern.kind()).map(f32::from));
                (avatar_id, 1)
            }
            Event::TurnPassed { avatar_id } => (avatar_id, 2),
            Event::ActionAccepted {
                action:
                    Action::UseSkill {
                        avatar_id,
                        skill: SkillKind::Illusion,
                    },
            } => (avatar_id, 3),
            _ => continue,
        };
        token[0] = u8::from(*actor != observer) as f32;
        token[kind] = 1.0;
        visit(token);
    }
}

pub(crate) fn played_ranks(pattern: &PatternKind) -> [u8; RANKS] {
    let mut counts = [0; RANKS];
    let mut add = |rank: Rank, count: u8| counts[usize::from(rank.sort_index())] += count;
    match pattern {
        PatternKind::Single { rank } => add(*rank, 1),
        PatternKind::Pair { rank } => add(*rank, 2),
        PatternKind::Triple { rank } => add(*rank, 3),
        PatternKind::Bomb { rank } => add(*rank, 4),
        PatternKind::ThreeWithOne {
            triple_rank,
            single_rank,
        } => {
            add(*triple_rank, 3);
            add(*single_rank, 1);
        }
        PatternKind::ThreeWithPair {
            triple_rank,
            pair_rank,
        } => {
            add(*triple_rank, 3);
            add(*pair_rank, 2);
        }
        PatternKind::Straight { ranks } => ranks.iter().for_each(|&r| add(r, 1)),
        PatternKind::PairSequence { ranks } => ranks.iter().for_each(|&r| add(r, 2)),
        PatternKind::Airplane {
            triple_ranks,
            single_ranks,
            pair_ranks,
        } => {
            triple_ranks.iter().for_each(|&r| add(r, 3));
            single_ranks.iter().for_each(|&r| add(r, 1));
            pair_ranks.iter().for_each(|&r| add(r, 2));
        }
        PatternKind::JokerBomb => {
            add(Rank::SmallJoker, 1);
            add(Rank::BigJoker, 1);
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;
    use cards3k_rs::{
        Action, Amends, Card, PatternRecognition, SkillKind, Suit, recognize_pattern,
    };

    #[test]
    fn history_records_casts_without_revealing_the_transformed_card() {
        let me = AvatarId::new(1);
        let other = AvatarId::new(2);
        let ace = Card::new_standard(Suit::Spades, Rank::Ace).unwrap();
        let two = Card::new_standard(Suit::Hearts, Rank::Two).unwrap();
        let wildcard = Card::new_wildcard(Rank::Two).unwrap();
        let PatternRecognition::Recognized(pair) =
            recognize_pattern(None, &[ace, wildcard], &Amends::empty())
        else {
            panic!("expected a pair");
        };
        let events = [
            Event::CardsDealt {
                avatar_id: other,
                cards: vec![ace, two],
            },
            Event::ActionAccepted {
                action: Action::UseSkill {
                    avatar_id: other,
                    skill: SkillKind::Illusion,
                },
            },
            Event::CardTransformed {
                avatar_id: other,
                from: two,
                to: wildcard,
            },
            Event::ActionAccepted {
                action: Action::PlayCards {
                    avatar_id: other,
                    skill: None,
                    cards: vec![ace, wildcard],
                },
            },
            Event::CardsPlayed {
                avatar_id: other,
                pattern: pair,
            },
            Event::TurnPassed { avatar_id: me },
        ];
        let tokens = public_action_history(me, &events);
        assert_eq!(tokens.len(), 3);
        assert_eq!(tokens[0][..RANK_OFFSET], [1.0, 0.0, 0.0, 1.0]);
        assert!(tokens[0][RANK_OFFSET..].iter().all(|&n| n == 0.0));
        assert_eq!(tokens[1][..RANK_OFFSET], [1.0, 1.0, 0.0, 0.0]);
        assert_eq!(
            tokens[1][RANK_OFFSET + usize::from(Rank::Two.sort_index())],
            2.0
        );
        assert_eq!(tokens[1][RANK_OFFSET..].iter().sum::<f32>(), 2.0);
        assert_eq!(tokens[2][..RANK_OFFSET], [0.0, 0.0, 1.0, 0.0]);
        assert!(tokens[2][RANK_OFFSET..].iter().all(|&n| n == 0.0));
        let other_view = public_action_history(other, &events[..5]);
        assert_eq!(other_view.len(), 2);
        for (ours, theirs) in tokens.iter().zip(&other_view) {
            assert_eq!(ours[0] + theirs[0], 1.0);
            assert_eq!(ours[1..], theirs[1..]);
        }
    }
}
