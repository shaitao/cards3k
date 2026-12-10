"""Standalone Python environment for the PPO training game (two standard decks, Illusion)."""
from itertools import combinations
from typing import NamedTuple

from deal_rng import DealRng
from ppo_rules import ACTION_COUNT, CATALOG, resolve, templates, wild_plans


RANK = tuple(range(13)) * 4 + (13, 14)
PASS, ILLUSION = 0, 1


class Play(NamedTuple):
    natural: tuple             # Physical indices in this seat's original 54-card deck.
    wild: tuple


def rank_counts(ranks):
    result = [0] * 15
    for rank in ranks:
        result[rank] += 1
    return result


class TrainingGame:
    def __init__(self, seed):
        self.rng = DealRng(seed)
        self.hands = [self.rng.draw(), self.rng.draw()]
        self.wild = [set(), set()]
        self.seat = 0
        self.winner = -1
        self.energy = [0, 0]
        self.table = None
        self.played = [[0] * 15, [0] * 15]
        self.last_actor = None
        self.last_action = [0] * 18

    def tokens(self):
        if self.winner >= 0:
            raise ValueError("game has ended")
        rows = []
        for seat in range(2):
            hand = [0] * 28
            for card in self.hands[seat]:
                hand[RANK[card] + (15 if card in self.wild[seat] else 0)] += 1
            table_ranks = self.table.ranks if self.table and self.seat == seat else ()
            state = hand + rank_counts(table_ranks)
            state.extend((len(self.hands[1 - seat]), self.energy[seat] / 10))
            state.extend(self.played[1 - seat])
            state.append(int(self.last_actor is not None and self.last_actor != seat))
            rows.append(state + self.last_action)
        return rows

    def choices(self):
        """Build the full PPO mask and an executable representative for each legal ID."""
        actions = {}
        mask = bytearray(ACTION_COUNT)
        if self.winner >= 0:
            return actions, mask
        hand = self.hands[self.seat]
        wild = self.wild[self.seat]
        groups = [[] for _ in range(15)]
        for card in sorted(hand):
            if card not in wild:
                groups[RANK[card]].append(card)
        held = tuple(map(len, groups))

        def physical(ranks):
            # Ranks are sorted. Within each rank consume clubs through spades.
            cards = []
            previous = -1
            index = 0
            for rank in ranks:
                if rank != previous:
                    index = 0
                    previous = rank
                cards.append(groups[rank][index])
                index += 1
            return tuple(cards)

        for pattern in templates(held):
            if self.table is None or pattern.beats(self.table):
                actions[CATALOG[pattern.ranks][0]] = Play(physical(pattern.ranks), ())
        if wild:
            ordered = sorted(wild, key=lambda c: (RANK[c], c))
            by_count = {}
            for used in range(1, len(wild) + 1):
                unique = {}
                for cards in combinations(ordered, used):
                    unique.setdefault(tuple(RANK[c] for c in cards), cards)
                by_count[used] = unique
            for natural, used in wild_plans(held, len(wild)):
                for wild_ranks, cards in by_count[used].items():
                    pattern = resolve(natural, wild_ranks, self.table)
                    if pattern is None:
                        continue
                    entry = CATALOG[pattern.ranks][0]
                    if entry not in actions or len(actions[entry].wild) > used:
                        actions[entry] = Play(physical(natural), cards)
        if self.table is not None:
            actions[PASS] = None
        if self.energy[self.seat] >= 4 and any(held[:13]):
            actions[ILLUSION] = None
        for entry in actions:
            mask[entry] = 1
        return actions, mask

    def step(self, action_id, choices=None):
        """Apply one decision and return the played-card reward and terminal winner.

        Supply choices from this position to avoid enumerating the same mask twice.
        PPO charges the losing seat half its total cards played on its last decision.
        """
        if self.winner >= 0:
            raise ValueError("game has ended")
        if choices is None:
            choices, _ = self.choices()
        play = choices[action_id]
        seat = self.seat
        hand, wild = self.hands[seat], self.wild[seat]
        counts = [0] * 15
        spent = 0
        if action_id == ILLUSION:
            targets = [c for c in hand if RANK[c] < 13 and c not in wild]
            if self.energy[seat] < 4 or not targets:
                raise ValueError("illegal Illusion")
            wild.add(targets[self.rng.index(len(targets))])
            self.energy[seat] -= 4
            flags = [0, 0, 1]
        else:
            if action_id == PASS:
                if self.table is None:
                    raise ValueError("cannot pass on lead")
                self.table = None
                flags = [0, 1, 0]
            else:
                natural_ranks = tuple(RANK[c] for c in play.natural)
                wild_ranks = tuple(RANK[c] for c in play.wild)
                pattern = resolve(natural_ranks, wild_ranks, self.table)
                if pattern is None or CATALOG[pattern.ranks][0] != action_id:
                    raise ValueError("play does not resolve to selected action")
                selected = play.natural + play.wild
                if (len(set(selected)) != len(selected) or not set(selected).issubset(hand)
                        or wild.intersection(play.natural) or not wild.issuperset(play.wild)):
                    raise ValueError("cards not in hand in the selected form")
                for card in selected:
                    hand.remove(card)
                wild.difference_update(play.wild)
                self.table = pattern
                spent = len(selected)
                counts = rank_counts(pattern.ranks)
                for r in pattern.ranks:
                    self.played[seat][r] += 1
                flags = [1, 0, 0]
            self.energy[seat] = min(10, self.energy[seat] + 1)
            if hand:
                self.seat = 1 - seat
            else:
                self.winner = seat
        self.last_actor = seat
        self.last_action = flags + counts
        return spent, self.winner

    def score(self, seat):
        if self.winner < 0:
            raise ValueError("game still in progress")
        played = sum(self.played[seat])
        return played if seat == self.winner else played * 0.5
