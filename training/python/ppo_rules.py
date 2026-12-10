"""Rank plays and wildcard resolution for the unmodified two-seat PPO rules."""
from collections import Counter
from itertools import combinations
from typing import NamedTuple


SINGLE, PAIR, TRIPLE, THREE_ONE, THREE_PAIR, STRAIGHT, PAIR_RUN, AIRPLANE, BOMB, ROCKET = range(10)
FULL_DECK = (4,) * 13 + (1, 1)


class Pattern(NamedTuple):
    ranks: tuple              # Resolved ranks including wings, in ascending order.
    kind: int
    high: int                 # Highest rank in the body.
    body_len: int             # Number of distinct body ranks.

    def beats(self, table):
        if self.kind >= BOMB and self.kind != table.kind:
            return self.kind > table.kind
        return (self.kind == table.kind and self.body_len == table.body_len
                and len(self.ranks) == len(table.ranks) and self.high > table.high)


def templates(held, wilds=0):
    """Generate basic shapes within the available natural cards and wildcard budget."""
    def with_wings(body, core, budget):
        count = len(core)
        for width, kind in ((1, THREE_ONE), (2, THREE_PAIR)):
            ranks = [r for r in range(15) if r not in core and FULL_DECK[r] >= width
                     and (held[r] >= width or (r < 13 and width - held[r] <= budget))]
            for wings in combinations(ranks, count):
                if sum(max(0, width - held[r]) for r in wings) <= budget:
                    yield Pattern(tuple(sorted(body + wings * width)),
                                  kind if count == 1 else AIRPLANE, core[-1], count)

    for rank, available in enumerate(held):
        maximum = min(4, available + wilds) if rank < 13 else available
        for size in range(1, maximum + 1):
            body = (rank,) * size
            yield Pattern(body, (SINGLE, PAIR, TRIPLE, BOMB)[size - 1], rank, 1)
            if size == 3:
                yield from with_wings(body, (rank,), wilds - max(0, 3 - available))
    if held[13] and held[14]:
        yield Pattern((13, 14), ROCKET, 14, 2)
    for width, minimum, kind in ((1, 5, STRAIGHT), (2, 3, PAIR_RUN), (3, 2, AIRPLANE)):
        for start in range(12):
            budget = wilds
            for end in range(start, 12):
                budget -= max(0, width - held[end])
                if budget < 0:
                    break
                length = end - start + 1
                if length >= minimum:
                    core = tuple(range(start, end + 1))
                    body = tuple(r for r in core for _ in range(width))
                    yield Pattern(body, kind, end, length)
                    if width == 3:
                        yield from with_wings(body, core, budget)


# BasicActionId orders equal-sized plays by counts from big joker down to three.
CATALOG = {p.ranks: (i, p) for i, p in enumerate(
    sorted(templates(FULL_DECK), key=lambda p: (len(p.ranks), p.ranks[::-1])), start=2)}
ACTION_COUNT = len(CATALOG) + 2
assert ACTION_COUNT == 12668


def resolve_wings(counts, wild, core, wing_width):
    """Resolve an exact selection. Natural wings are distinct from the body and each other."""
    outside = [r for r in counts if r not in core]
    wing_count = len(core)
    if len(outside) > wing_count:
        return None
    for r in outside:
        if counts[r] > wing_width or (r >= 13 and counts[r] != wing_width):
            return None
        wild -= wing_width - counts[r]
    additional = wing_count - len(outside)
    if wild != additional * wing_width:
        return None
    spare = [r for r in reversed(range(13)) if r not in core and r not in outside]
    if len(spare) < additional:
        return None
    return tuple(outside + spare[:additional]) * wing_width


def wild_patterns(natural, wild):
    """Interpret all the selected cards, in the recognizer's tie-breaking order."""
    counts = Counter(natural)
    size = len(natural) + len(wild)
    high = wild[-1]
    if size <= 4 and len(counts) <= 1 and (not natural or natural[0] < 13):
        rank = natural[0] if natural else high
        if size == 2:
            rank = max(rank, high)
        yield CATALOG[(rank,) * size][1]

    if size in (4, 5):
        wing_width = size - 3
        for rank in sorted(counts, reverse=True):
            cost = 3 - counts[rank]
            if rank >= 13 or not 0 <= cost <= len(wild):
                continue
            if size == 4 and cost == 0:
                continue  # A natural triple with a lone wild kicker resolves as a bomb.
            wings = resolve_wings(counts, len(wild) - cost, (rank,), wing_width)
            if wings is not None:
                yield CATALOG[tuple(sorted((rank,) * 3 + wings))][1]
        if size == 5:
            # A pure-wild triple can carry a natural, mixed or pure-wild pair.
            for rank in dict.fromkeys(wild[2:]):
                wings = resolve_wings(counts, len(wild) - 3, (rank,), 2)
                if wings is not None and rank not in counts:
                    yield CATALOG[tuple(sorted((rank,) * 3 + wings))][1]

    # An airplane has 3, 4 or 5 cards per body rank depending on its wings.
    for width, wing_width, minimum in ((3, 0, 2), (3, 1, 2), (3, 2, 2),
                                       (2, 0, 3), (1, 0, 5)):
        length, rem = divmod(size, width + wing_width)
        if rem or not minimum <= length <= 12:
            continue
        starts = range(13 - length) if natural else (high + 1 - length,)
        for start in starts:
            if start < 0 or start + length > 12:
                continue
            core = tuple(range(start, start + length))
            if natural and not any(r in counts for r in core):
                continue
            if any(counts[r] > width for r in core):
                continue
            left = len(wild) - sum(width - counts[r] for r in core)
            if left < 0:
                continue
            if not wing_width:
                wings = ()
                if left or any(r not in core for r in counts):
                    continue
            elif natural:
                wings = resolve_wings(counts, left, core, wing_width)
                if wings is None:
                    continue
            else:
                wings = tuple(r for r in range(12) if r not in core)[:length] * wing_width
                if len(wings) != length * wing_width:
                    continue
            yield CATALOG[tuple(sorted(core * width + wings))][1]


def resolve(natural, wild, table):
    if not wild:
        entry = CATALOG.get(natural)
        if entry and (table is None or entry[1].beats(table)):
            return entry[1]
        return None
    patterns = wild_patterns(natural, wild)
    if table is None:
        # Rust max_by_key retains the last entry in case of equality.
        best = None
        for p in patterns:
            if best is None or (p.kind, p.high) >= (best.kind, best.high):
                best = p
        return best
    return min((p for p in patterns if p.beats(table)),
               key=lambda p: (p.kind >= BOMB, len(p.ranks), p.high), default=None)


def wild_plans(held, limit):
    """Deduplicate physical selections before resolving a wildcard's meaning."""
    plans = set()

    def add(natural, used):
        key = (natural, used)
        if key in plans:
            return
        plans.add(key)
        if used < limit:
            for i, rank in enumerate(natural):
                if rank < 13 and (i == 0 or rank != natural[i - 1]):
                    add(natural[:i] + natural[i + 1:], used + 1)

    for pattern in templates(held, limit):
        selected = tuple(r for r, n in Counter(pattern.ranks).items()
                         for _ in range(min(n, held[r])))
        add(selected, len(pattern.ranks) - len(selected))
    # Engine order for equal wildcard costs is lexicographic on 15 rank counts.
    useful = ((ranks, used) for ranks, used in plans if used)
    return sorted(useful, key=lambda p: (tuple(p[0].count(r) for r in range(15)), p[1]))
