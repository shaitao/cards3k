use cards3k_rs::{
    Action, AmendType, Amends, Avatar, AvatarId, BASIC_ACTION_COUNT, BasicActionId, Card, CardId,
    Event, GameSession, Pattern, PatternKind, PatternRecognition, Pool, Rank, RejectReason,
    ScoreEffectType, ScoreEffects, SkillKind, Suit, available_patterns, battle_with_draw_count,
    check_pattern, recognize_pattern,
};
use std::collections::BTreeSet;

const P: AvatarId = AvatarId::new(1);
const Q: AvatarId = AvatarId::new(2);

fn card(suit: Suit, rank: Rank) -> Card {
    Card::new_standard(suit, rank).unwrap()
}

fn with_hands(first: &[Card], second: &[Card], amends: &Amends) -> GameSession {
    let mut p = Avatar::new(P);
    p.receive_cards(first.iter().copied());
    p.set_amends(amends.clone());
    p.set_score_effects(ScoreEffects::from_types([
        ScoreEffectType::ZhangbaSnakeSpearBonus,
    ]));
    let mut q = Avatar::new(Q);
    q.receive_cards(second.iter().copied());
    q.set_amends(amends.clone());
    let mut session = battle_with_draw_count(p, q, 1, 0);
    session.next_events(Action::Continue);
    session
}

fn play(avatar_id: AvatarId, cards: &[Card]) -> Action {
    Action::PlayCards {
        avatar_id,
        skill: None,
        cards: cards.to_vec(),
    }
}

fn physical_ids(cards: &[Card]) -> Vec<CardId> {
    let mut ids: Vec<_> = cards.iter().map(|card| card.id()).collect();
    ids.sort_unstable();
    ids
}

#[test]
fn full_catalog_is_stable_unique_and_accepted_by_the_game() {
    let deck = Pool::standard();
    let session = with_hands(deck.cards(), &[Card::new_small_joker()], &Amends::empty());
    let ids = session.legal_basic_action_ids();
    assert_eq!(ids.len(), 12_666);
    assert!(
        BasicActionId::all().eq(std::iter::once(BasicActionId::PASS).chain(ids.iter().copied()))
    );
    assert_eq!(BasicActionId::from_index(BASIC_ACTION_COUNT), None);
    assert_eq!(BasicActionId::from_index(usize::MAX), None);
    let mut fingerprint = 0xcbf29ce484222325u64;
    let mut ordinary_size = 0;
    for (index, id) in std::iter::once(BasicActionId::PASS).chain(ids).enumerate() {
        assert_eq!(id.index(), index);
        assert_eq!(BasicActionId::from_index(index), Some(id));
        assert_eq!(BasicActionId::from_rank_counts(id.rank_counts()), Some(id));
        for &count in id.rank_counts() {
            fingerprint = (fingerprint ^ u64::from(count)).wrapping_mul(0x100000001b3);
        }
        if id != BasicActionId::PASS {
            let action = session.action_for_basic_id(id).unwrap();
            assert_eq!(action.basic_id(), Some(id));
            ordinary_size += usize::from(id.rank_counts().iter().sum::<u8>() <= 20);
        }
    }
    assert_eq!(ordinary_size, 11_509);
    assert_eq!(fingerprint, 0x68967826cd23fa97);
}

#[test]
fn candidates_match_an_independent_exhaustive_subset_check() {
    use Rank::*;
    use Suit::*;
    let hands = [
        vec![
            card(Clubs, Five),
            card(Diamonds, Five),
            card(Hearts, Five),
            card(Clubs, Four),
            card(Spades, Nine),
        ],
        vec![
            card(Clubs, Three),
            card(Diamonds, Three),
            card(Hearts, Three),
            card(Clubs, Four),
            card(Diamonds, Four),
            card(Hearts, Four),
            card(Clubs, Seven),
            card(Hearts, Seven),
            card(Clubs, Two),
            card(Spades, Two),
            Card::new_small_joker(),
            Card::new_big_joker(),
        ],
        vec![
            card(Clubs, Three),
            card(Diamonds, Three),
            card(Clubs, Four),
            card(Clubs, Five),
            card(Spades, Five),
            card(Clubs, Six),
            card(Clubs, Seven),
            card(Clubs, Eight),
        ],
        vec![
            card(Clubs, Five),
            card(Hearts, Five),
            card(Clubs, Four),
            card(Spades, Nine),
            card(Hearts, Nine),
            card(Spades, Three),
            card(Spades, Eight),
            Card::new_wildcard(Six).unwrap(),
            Card::new_wildcard(Queen).unwrap(),
            Card::new_small_joker(),
        ],
    ];
    for hand in &hands {
        for amends in [
            Amends::empty(),
            Amends::from_types([AmendType::GappedStraight]),
        ] {
            let session = with_hands(hand, &[Card::new_big_joker()], &amends);
            let mut expected = BTreeSet::new();
            let mut basic = BTreeSet::new();
            for mask in 1usize..1 << hand.len() {
                let cards: Vec<_> = hand
                    .iter()
                    .enumerate()
                    .filter_map(|(i, card)| (mask & (1 << i) != 0).then_some(*card))
                    .collect();
                if check_pattern(&session, P, Option::None, &cards).is_ok() {
                    expected.insert(physical_ids(&cards));
                    basic.extend(play(P, &cards).basic_id());
                }
            }
            let actual = available_patterns(hand, &amends);
            if hand.iter().all(|card| !card.is_wildcard()) {
                assert_eq!(actual.len(), expected.len());
            }
            assert_eq!(
                actual
                    .iter()
                    .map(|p| physical_ids(p.cards()))
                    .collect::<BTreeSet<_>>(),
                expected
            );
            assert_eq!(
                session.legal_basic_action_ids(),
                basic.into_iter().collect::<Vec<_>>()
            );
        }
    }
}

#[test]
fn one_rank_action_can_choose_either_scoring_suit() {
    use Rank::*;
    use Suit::*;
    let hand = [
        card(Clubs, Five),
        card(Diamonds, Five),
        card(Hearts, Five),
        card(Clubs, Nine),
        card(Spades, Nine),
    ];
    let id = play(P, &[hand[0], hand[1], hand[2], hand[4]])
        .basic_id()
        .unwrap();
    let mut scores = Vec::new();
    id.for_each_card_choice(&hand, |cards| {
        let action = play(P, cards);
        let mut session = with_hands(&hand, &[Card::new_big_joker()], &Amends::empty());
        assert_eq!(action.basic_id(), Some(id));
        session.next_events(action);
        scores.push(session.current_score(P).unwrap());
    });
    assert_eq!(scores, [9, 11]);
    let duplicate = play(P, &[hand[0], hand[0]]);
    assert_eq!(duplicate.basic_id(), Option::None);
}

#[test]
fn airplane_body_stops_at_ace_and_jokers_cannot_form_wild_pair_wings() {
    use Rank::*;
    use Suit::*;
    let high: Vec<_> = [Ace, Two]
        .into_iter()
        .flat_map(|r| [Clubs, Diamonds, Hearts].map(|s| card(s, r)))
        .collect();
    assert_eq!(Pattern::recognize(&high), PatternRecognition::Invalid);
    let mut session = with_hands(&high, &[Card::new_small_joker()], &Amends::empty());
    let events = session.next_events(play(P, &high));
    assert!(matches!(
        events.as_slice(),
        [Event::ActionRejected {
            reason: RejectReason::UnrecognizedPattern,
            ..
        }]
    ));
    assert!(!session.has_game_ended());
    assert!(
        available_patterns(&high, &Amends::empty())
            .iter()
            .all(|p| !matches!(p.kind(), PatternKind::Airplane { .. }))
    );
    let low: Vec<_> = [Three, Four]
        .into_iter()
        .flat_map(|r| [Clubs, Diamonds, Hearts].map(|s| card(s, r)))
        .collect();
    let mut legal = low.clone();
    legal.extend([card(Spades, Two), Card::new_small_joker()]);
    assert!(matches!(
        Pattern::recognize(&legal),
        PatternRecognition::Recognized(_)
    ));
    for joker in [Card::new_small_joker(), Card::new_big_joker()] {
        let wc = Card::new_wildcard(Nine).unwrap();
        let mut triple = low[..3].to_vec();
        triple.extend([joker, wc]);
        let mut plane = low.clone();
        plane.extend([card(Clubs, Seven), card(Hearts, Seven), joker, wc]);
        for bad in [vec![joker, wc], triple, plane] {
            assert_eq!(
                recognize_pattern(Option::None, &bad, &Amends::empty()),
                PatternRecognition::Invalid
            );
            assert!(
                !available_patterns(&bad, &Amends::empty())
                    .iter()
                    .any(|p| p.cards().len() == bad.len())
            );
        }
    }
    let mut backup = low;
    backup.push(card(Hearts, Nine));
    assert!(
        available_patterns(&backup, &Amends::empty())
            .iter()
            .any(|p| matches!(
                p.kind(),
                PatternKind::ThreeWithPair {
                    triple_rank: Three,
                    pair_rank: Four
                }
            ))
    );
}

#[test]
fn gapped_straights_survive_extra_cards_and_can_use_a_wildcard() {
    use Rank::*;
    let base = [Three, Four, Six, Seven, Eight].map(|r| card(Suit::Clubs, r));
    let mixed = [
        base[0],
        base[1],
        Card::new_wildcard(Six).unwrap(),
        base[3],
        base[4],
    ];
    let amends = Amends::from_types([AmendType::GappedStraight]);
    for (selected, extra) in [
        (&base, card(Suit::Hearts, Five)),
        (&base, Card::new_wildcard(Queen).unwrap()),
        (&mixed, card(Suit::Hearts, Two)),
    ] {
        let mut hand = selected.to_vec();
        hand.push(extra);
        let ids = physical_ids(selected);
        assert!(available_patterns(&hand, &amends).iter().any(|p| matches!(
            p.kind(),
            PatternKind::Straight { .. }
        ) && physical_ids(p.cards())
            == ids));
        assert!(
            check_pattern(
                &with_hands(&hand, &[Card::new_small_joker()], &amends),
                P,
                None,
                selected
            )
            .is_ok()
        );
        assert_eq!(
            recognize_pattern(None, selected, &Amends::empty()),
            PatternRecognition::Invalid
        );
        assert_eq!(play(P, selected).basic_id(), None);
    }
    let mut hand = mixed.to_vec();
    hand.extend([card(Suit::Diamonds, Five), card(Suit::Spades, Six)]);
    assert!(available_patterns(&hand, &amends).iter().any(|p| {
        matches!(p.kind(), PatternKind::Straight { ranks } if ranks == &[Three,Four,Six,Seven,Eight])
            && physical_ids(p.cards()) == physical_ids(&mixed)
    }));
}

#[test]
fn action_ids_replay_with_new_physical_card_ids() {
    let start = || {
        let mut s = cards3k_rs::battle(
            Avatar::with_pool(P, Pool::standard()),
            Avatar::with_pool(Q, Pool::standard()),
            731,
        );
        s.next_events(Action::Continue);
        s
    };
    let (mut first, mut replay) = (start(), start());
    for step in 0..100 {
        let ids = first.legal_basic_action_ids();
        assert_eq!(ids, replay.legal_basic_action_ids());
        let id = ids[(step + ids.len() / 2) % ids.len()];
        let a = first.action_for_basic_id(id).unwrap();
        let b = replay.action_for_basic_id(id).unwrap();
        if let (Action::PlayCards { cards: one, .. }, Action::PlayCards { cards: two, .. }) =
            (&a, &b)
        {
            assert_ne!(one, two);
            assert!(
                one.iter()
                    .map(|c| (c.rank(), c.suit()))
                    .eq(two.iter().map(|c| (c.rank(), c.suit())))
            );
        }
        let winners = [first.next_events(a), replay.next_events(b)].map(|events| {
            assert!(
                !events
                    .iter()
                    .any(|e| matches!(e, Event::ActionRejected { .. }))
            );
            events.into_iter().find_map(|e| {
                if let Event::GameEnded { winner } = e {
                    Some(winner)
                } else {
                    None
                }
            })
        });
        assert_eq!(winners[0], winners[1]);
        if winners[0].is_some() {
            return;
        }
    }
    panic!("a basic game must terminate");
}

#[test]
fn mask_and_resolution_follow_turn_comparison_pass_and_terminal_state() {
    use Rank::*;
    let p = [card(Suit::Clubs, Seven), card(Suit::Clubs, Three)];
    let q = [
        card(Suit::Hearts, Seven),
        card(Suit::Hearts, Six),
        card(Suit::Hearts, Eight),
    ];
    let id = |card| play(Q, &[card]).basic_id().unwrap();
    for equal in [false, true] {
        let amends = if equal {
            Amends::from_types([AmendType::EqualRankCanBeatNormal])
        } else {
            Amends::empty()
        };
        let mut session = with_hands(&p, &q, &amends);
        assert_eq!(
            session.action_for_basic_id(BasicActionId::PASS),
            Err(RejectReason::CannotPassWithoutOpponentPattern)
        );
        assert_eq!(
            session.action_for_basic_id(id(q[2])),
            Err(RejectReason::CardsNotInHand)
        );
        session.next_events(session.action_for_basic_id(id(p[0])).unwrap());
        let mask = session.basic_action_mask();
        assert_eq!(mask.len(), BASIC_ACTION_COUNT);
        assert!(mask[BasicActionId::PASS.index()] && mask[id(q[2]).index()]);
        assert_eq!(mask[id(q[0]).index()], equal);
        assert!(!mask[id(q[1]).index()]);
        assert_eq!(
            session.action_for_basic_id(id(q[1])),
            Err(RejectReason::PatternCannotBeatOpponent)
        );
        session.next_events(session.action_for_basic_id(BasicActionId::PASS).unwrap());
        let events = session.next_events(session.action_for_basic_id(id(p[1])).unwrap());
        assert!(events.contains(&Event::GameEnded { winner: P }));
        assert!(!session.basic_action_mask().iter().any(|b| *b));
        assert_eq!(
            session.action_for_basic_id(id(p[0])),
            Err(RejectReason::GameAlreadyEnded)
        );
    }
    let pending = battle_with_draw_count(Avatar::new(P), Avatar::new(Q), 42, 0);
    assert!(pending.legal_basic_action_ids().is_empty());
    assert_eq!(
        pending.action_for_basic_id(BasicActionId::PASS),
        Err(RejectReason::NotWaitingForAction)
    );
    assert_eq!(
        Action::UseSkill {
            avatar_id: P,
            skill: SkillKind::Illusion
        }
        .basic_id(),
        None
    );
}
