"""The game's rand_core seed expansion, ChaCha8 stream and partial deck shuffle."""

MASK32 = (1 << 32) - 1
MASK64 = (1 << 64) - 1


def rotate(word, bits):
    return ((word << bits) | (word >> (32 - bits))) & MASK32


def chacha_words(seed):
    key = []
    for _ in range(8):
        seed = (seed * 0x5851F42D4C957F2D + 0xA17654E46FBE17F3) & MASK64
        word = (((seed >> 18) ^ seed) >> 27) & MASK32
        key.append(rotate(word, 32 - (seed >> 59)))

    counter = 0
    while True:
        initial = [0x61707865, 0x3320646E, 0x79622D32, 0x6B206574,
                   *key, counter & MASK32, counter >> 32, 0, 0]
        words = initial.copy()
        for _ in range(4):
            for a, b, c, d in ((0, 4, 8, 12), (1, 5, 9, 13), (2, 6, 10, 14),
                                (3, 7, 11, 15), (0, 5, 10, 15), (1, 6, 11, 12),
                                (2, 7, 8, 13), (3, 4, 9, 14)):
                for d_rotation, b_rotation in ((16, 12), (8, 7)):
                    words[a] = (words[a] + words[b]) & MASK32
                    words[d] = rotate(words[d] ^ words[a], d_rotation)
                    words[c] = (words[c] + words[d]) & MASK32
                    words[b] = rotate(words[b] ^ words[c], b_rotation)
        yield from ((x + y) & MASK32 for x, y in zip(initial, words))
        counter += 1


class DealRng:
    def __init__(self, seed):
        self.words = chacha_words(seed)

    def index(self, upper):
        zone = MASK64 - MASK64 % upper
        while True:
            value = next(self.words) | (next(self.words) << 32)
            if value < zone:
                return value % upper

    def draw(self):
        deck = list(range(54))
        for end in range(53, 33, -1):
            pick = self.index(end + 1)
            deck[end], deck[pick] = deck[pick], deck[end]
        return deck[34:]
