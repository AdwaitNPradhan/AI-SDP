"""Draws the art of the office view: 6 rooms by day and by night, and the people.

All art is original. Every shape comes from the code below; the script reads no other picture.
Run: python3 make.py   (needs Pillow; writes the PNG files next to this file)
"""
import random
import sys
from pathlib import Path

from PIL import Image

OUT = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).parent
W, H, WALL = 322, 160, 44
INK = (38, 32, 48)


def mix(a, b, k):
    return tuple(round(x + (y - x) * k) for x, y in zip(a, b))


def lit(c, k):
    return mix(c, (255, 250, 235), k) if k > 0 else mix(c, (24, 16, 44), -k)


class Pen:
    def __init__(self, w, h, fill=(0, 0, 0, 0)):
        self.im = Image.new("RGBA", (w, h), fill)
        self.w, self.h = w, h

    def box(self, x, y, w, h, c):
        if w > 0 and h > 0:
            self.im.paste(c + (255,) if len(c) == 3 else c, (x, y, x + w, y + h))

    def dot(self, x, y, c):
        if 0 <= x < self.w and 0 <= y < self.h:
            self.im.putpixel((x, y), c + (255,))

    def shade(self, x, y, w, h, c, k):
        """Mixes a colour over a block."""
        for j in range(max(y, 0), min(y + h, self.h)):
            for i in range(max(x, 0), min(x + w, self.w)):
                self.im.putpixel((i, j), mix(self.im.getpixel((i, j))[:3], c, k) + (255,))

    def solid(self, x, y, w, h, c, line=INK):
        """A block with an outline, a light top edge and a dark bottom edge."""
        self.box(x, y, w, h, line)
        self.box(x + 1, y + 1, w - 2, h - 2, c)
        self.box(x + 1, y + 1, w - 2, 1, lit(c, 0.25))
        self.box(x + 1, y + h - 2, w - 2, 1, lit(c, -0.2))

    def blob(self, x, y, rows, c):
        """Rows of (offset, width) from the top."""
        for j, (o, w) in enumerate(rows):
            self.box(x + o, y + j, w, 1, c)


# ---------------------------------------------------------------- furniture

def shadow(p, x, y, w, h=3):
    p.shade(x, y, w, h, (20, 14, 40), 0.28)


def plant(p, x, y, pot=(196, 104, 72), leaf=(74, 140, 92)):
    """`x` is the middle and `y` is the floor."""
    shadow(p, x - 7, y - 2, 15)
    for dx, dy, c in [(-6, -20, -0.15), (3, -21, 0), (-3, -25, 0.15), (-8, -15, 0), (5, -16, -0.15), (0, -18, 0.1), (-3, -14, -0.2)]:
        p.blob(x + dx - 1, y + dy, [(2, 3), (1, 5), (0, 7), (0, 6), (1, 4), (2, 2)], lit(leaf, c))
        p.box(x + dx + 2, y + dy + 1, 1, 4, lit(leaf, 0.35))
    p.solid(x - 5, y - 10, 11, 4, lit(pot, 0.1))
    p.solid(x - 4, y - 7, 9, 7, pot)


def chair(p, x, y, c):
    """An empty chair, seen from behind. `y` is the floor."""
    shadow(p, x - 6, y - 2, 13)
    p.box(x, y - 6, 1, 4, INK)
    p.box(x - 4, y - 2, 9, 1, INK)
    p.box(x - 5, y - 1, 2, 1, INK)
    p.box(x + 4, y - 1, 2, 1, INK)
    chair_back(p, x, y, c)


def chair_back(p, x, y, c):
    p.solid(x - 7, y - 15, 15, 10, c)
    p.box(x - 5, y - 12, 11, 1, lit(c, -0.15))
    p.box(x - 5, y - 9, 11, 1, lit(c, -0.15))


def screen(p, x, y, w, h, kind, rng):
    """A screen. `x` is the middle and `y` is the surface under it."""
    p.box(x - 1, y - 3, 3, 3, (92, 94, 110))
    p.box(x - 4, y - 1, 9, 1, INK)
    p.solid(x - w // 2, y - h - 2, w, h, (52, 54, 70))
    ix, iy, iw, ih = x - w // 2 + 2, y - h, w - 4, h - 4
    if kind == "code":
        p.box(ix, iy, iw, ih, (28, 34, 52))
        for j in range(0, ih, 2):
            i = rng.choice([1, 2, 4])
            p.box(ix + i, iy + j, min(rng.randint(3, iw - 4), iw - i - 1), 1, rng.choice([(120, 220, 170), (130, 180, 250), (244, 190, 110), (230, 130, 170)]))
    elif kind == "design":
        p.box(ix, iy, iw, ih, (244, 240, 248))
        p.box(ix, iy, iw, 1, (240, 128, 110))
        p.box(ix + 1, iy + 3, iw // 2 - 1, ih - 4, (130, 190, 240))
        p.box(ix + iw // 2 + 1, iy + 3, iw // 2 - 2, 2, (250, 200, 110))
        p.box(ix + iw // 2 + 1, iy + 6, iw // 2 - 3, 1, (170, 170, 190))
    elif kind == "chart":
        p.box(ix, iy, iw, ih, (236, 244, 246))
        for i in range(1, iw - 1, 3):
            q = rng.randint(2, ih - 1)
            p.box(ix + i, iy + ih - q, 2, q, rng.choice([(70, 170, 150), (90, 140, 220), (240, 160, 80)]))
    else:
        p.box(ix, iy, iw, ih, (250, 246, 236))
        for j in range(1, ih, 2):
            p.box(ix + 1, iy + j, rng.randint(iw // 2, iw - 2), 1, (150, 146, 160))


def clutter(p, x, y, rng):
    """Small things on a desk from the left edge `x`. `y` is the row of the desk top."""
    kind = rng.choice(["mug", "paper", "plant", "books"])
    if kind == "mug":
        p.solid(x, y + 1, 5, 5, rng.choice([(236, 110, 96), (250, 246, 236), (90, 160, 200)]))
        p.dot(x + 5, y + 3, INK)
    elif kind == "paper":
        p.box(x, y + 1, 8, 5, (250, 248, 240))
        p.box(x + 1, y + 2, 5, 1, (160, 160, 176))
        p.box(x + 1, y + 4, 4, 1, (160, 160, 176))
    elif kind == "plant":
        p.blob(x, y - 5, [(2, 2), (1, 5), (0, 7), (1, 5)], (90, 160, 104))
        p.solid(x + 1, y - 1, 5, 5, (240, 236, 226))
    else:
        for k, c in enumerate([(222, 96, 90), (84, 150, 190), (246, 190, 92)]):
            p.box(x, y + 4 - k * 2, 8 - k, 2, c)
            p.box(x, y + 5 - k * 2, 8 - k, 1, lit(c, -0.3))


def desk(p, x, y, wood, kind, rng, w=48, twin=False):
    """A desk with its screen toward the viewer. `x` is the middle, `y` is the row of the desk top."""
    shadow(p, x - w // 2 + 1, y + 18, w)
    p.box(x - w // 2 + 2, y + 10, w - 4, 9, INK)
    p.box(x - w // 2 + 3, y + 10, w - 6, 8, lit(wood, -0.42))
    p.solid(x + w // 2 - 15, y + 9, 13, 10, lit(wood, -0.12))
    p.box(x + w // 2 - 10, y + 12, 4, 1, INK)
    p.box(x + w // 2 - 10, y + 15, 4, 1, INK)
    p.box(x - w // 2 + 2, y + 9, 3, 10, INK)
    p.solid(x - w // 2, y, w, 11, wood)
    for i in range(3):
        p.box(x - w // 2 + 3 + rng.randint(0, 24), y + 3 + i * 2, rng.randint(5, 14), 1, lit(wood, -0.08))
    if twin:
        screen(p, x - 10, y + 3, 19, 13, kind, rng)
        screen(p, x + 10, y + 3, 19, 13, "chart", rng)
    else:
        screen(p, x, y + 3, 22, 14, kind, rng)
    p.box(x - 6, y + 6, 13, 3, INK)
    p.box(x - 5, y + 6, 11, 2, (226, 226, 234))
    clutter(p, x - w // 2 + 2, y + 2, rng)
    if not twin:
        clutter(p, x + w // 2 - 11, y + 2, rng)


def rug(p, x, y, w, h, c, edge):
    p.box(x, y, w, h, edge)
    p.box(x + 2, y + 2, w - 4, h - 4, c)
    p.box(x + 4, y + 4, w - 8, 1, edge)
    p.box(x + 4, y + h - 5, w - 8, 1, edge)
    for i in range(x + 8, x + w - 8, 8):
        for k, n in enumerate([1, 3, 5, 3, 1]):
            p.box(i + 2 - n // 2, y + h // 2 - 2 + k, n, 1, lit(c, 0.3))
    for j in range(y, y + h, 2):
        p.dot(x - 1, j, lit(edge, 0.3))
        p.dot(x + w, j, lit(edge, 0.3))


# ---------------------------------------------------------------- wall things

def window(p, x, y, w, h, night, rng, frame=(246, 240, 226)):
    rng = random.Random(x * 31 + w)  # Its own numbers, so the room is the same by day and by night.
    p.box(x, y, w, h, INK)
    p.box(x + 1, y + 1, w - 2, h - 2, frame)
    ix, iy, iw, ih = x + 3, y + 3, w - 6, h - 6
    top, low = ((26, 30, 66), (74, 62, 112)) if night else ((122, 190, 236), (214, 236, 244))
    for j in range(ih):
        p.box(ix, iy + j, iw, 1, mix(top, low, j / ih))
    if night:
        for _ in range(iw // 5):
            p.dot(ix + rng.randrange(iw), iy + rng.randrange(ih // 2 + 1), (240, 236, 210))
    else:
        cx = ix + rng.randrange(max(iw - 14, 1))
        p.blob(cx, iy + 3, [(3, 5), (1, 10), (0, 13)], (250, 252, 252))
    i = ix
    while i < ix + iw:
        bw, bh = rng.randint(4, 8), rng.randint(ih // 5, ih // 2)
        bw = min(bw, ix + iw - i)
        c = (44, 40, 78) if night else (138, 168, 196)
        p.box(i, iy + ih - bh, bw, bh, lit(c, rng.choice([0, 0.08, -0.08])))
        for j in range(iy + ih - bh + 1, iy + ih - 1, 2):
            for q in range(i + 1, i + bw - 1, 2):
                if rng.random() < 0.45:
                    p.dot(q, j, (250, 212, 130) if night else (190, 212, 228))
        i += bw
    p.box(x + w // 2 - 1, y + 2, 2, h - 4, frame)
    p.box(x - 1, y + h - 1, w + 2, 3, INK)
    p.box(x, y + h, w, 1, frame)


def clock(p, x, y):
    p.blob(x, y, [(3, 5), (1, 9), (1, 9), (0, 11), (0, 11), (0, 11), (0, 11), (0, 11), (1, 9), (1, 9), (3, 5)], INK)
    p.blob(x, y + 1, [(3, 5), (2, 7), (1, 9), (1, 9), (1, 9), (1, 9), (1, 9), (2, 7), (3, 5)], (252, 248, 238))
    p.box(x + 5, y + 2, 1, 4, INK)
    p.box(x + 5, y + 5, 3, 1, (222, 90, 84))


def notes(p, x, y, w, h, rng, board=(222, 184, 132)):
    p.solid(x, y, w, h, board, (110, 74, 56))
    for i in range(x + 4, x + w - 8, 9):
        for j in range(y + 3, y + h - 7, 8):
            if rng.random() < 0.85:
                c = rng.choice([(252, 222, 110), (250, 160, 150), (150, 214, 190), (150, 196, 244)])
                a, b = i + rng.randint(0, 1), j + rng.randint(0, 1)
                p.box(a, b, 6, 6, c)
                p.box(a + 1, b + 2, 4, 1, lit(c, -0.35))
                p.box(a + 1, b + 4, 2, 1, lit(c, -0.35))


def lanes(p, x, y, w, h, rng):
    """A board with 4 lanes of feature cards."""
    p.solid(x, y, w, h, (244, 246, 250), (70, 74, 104))
    lane = (w - 4) // 4
    for k, c in enumerate([(240, 150, 120), (246, 200, 100), (120, 180, 236), (110, 196, 150)]):
        lx = x + 3 + k * lane
        p.box(lx, y + 3, lane - 3, 2, c)
        for j in range(y + 7, y + h - 5, 6):
            if rng.random() < 0.8:
                p.box(lx, j, lane - 3, 4, (214, 220, 234))
                p.box(lx, j, 1, 4, c)
                p.box(lx + 3, j + 1, rng.randint(4, max(lane - 8, 5)), 1, (120, 126, 150))


def poster(p, x, y, w, h, c, mark):
    p.solid(x, y, w, h, c)
    m, cx, cy = lit(c, 0.7), x + w // 2, y + h // 2
    if mark == "lock":
        p.box(cx - 3, cy - 5, 7, 1, m)
        p.box(cx - 3, cy - 5, 1, 5, m)
        p.box(cx + 3, cy - 5, 1, 5, m)
        p.box(cx - 5, cy - 1, 11, 7, m)
        p.box(cx, cy + 1, 1, 3, c)
    elif mark == "shapes":
        p.box(x + 3, y + 3, 6, 6, (250, 200, 110))
        p.blob(x + w - 9, y + 4, [(1, 4), (0, 6), (0, 6), (0, 6), (1, 4)], (110, 190, 200))
        p.blob(cx - 4, y + h - 9, [(4, 1), (3, 3), (2, 5), (1, 7), (0, 9)], m)
    elif mark == "check":
        for i in range(4):
            p.box(cx - 5 + i, cy + i, 2, 2, m)
        for i in range(7):
            p.box(cx - 2 + i, cy + 3 - i, 2, 2, m)
    else:
        for i, q in enumerate([4, 7, 5, 9, 11]):
            p.box(x + 3 + i * 3, y + h - 3 - q, 2, q, m)


def shelf(p, x, y, w, rng):
    """A book shelf that stands at the wall. `y` is the floor."""
    p.solid(x, y - 40, w, 40, (142, 94, 70))
    for j in range(3):
        top = y - 37 + j * 12
        p.box(x + 2, top, w - 4, 10, (84, 54, 50))
        i = x + 3
        while i < x + w - 5:
            bw, bh = rng.choice([2, 2, 3]), rng.randint(6, 9)
            c = rng.choice([(222, 96, 90), (84, 150, 190), (246, 190, 92), (120, 176, 130), (180, 130, 200), (240, 232, 214)])
            p.box(i, top + 10 - bh, bw, bh, c)
            p.box(i, top + 11 - bh, bw, 1, lit(c, 0.35))
            i += bw + (2 if rng.random() < 0.15 else 0)
    shadow(p, x, y, w, 2)


def rack(p, x, y, rng):
    """A server rack at the wall. `y` is the floor."""
    p.solid(x, y - 42, 22, 42, (58, 62, 82))
    for j in range(y - 39, y - 4, 5):
        p.box(x + 3, j, 16, 4, (34, 36, 54))
        p.box(x + 4, j + 1, 7, 1, (76, 82, 106))
        for i in range(3):
            p.dot(x + 13 + i * 2, j + 1, rng.choice([(110, 236, 160), (110, 236, 160), (250, 190, 90), (110, 180, 250)]))
    shadow(p, x, y, 22, 2)


# ---------------------------------------------------------------- rooms

def shell(wall, trim):
    p = Pen(W, H, (0, 0, 0, 255))
    p.box(0, 0, W, WALL, wall)
    p.box(0, 0, W, 2, lit(wall, 0.25))
    p.box(0, WALL - 9, W, 9, trim)
    p.box(0, WALL - 9, W, 1, lit(trim, 0.3))
    p.box(0, WALL - 1, W, 1, INK)
    return p


def planks(p, c, rng):
    for j in range(WALL, H, 8):
        p.box(0, j, W, 8, lit(c, rng.choice([0, 0.05, -0.04])))
        p.box(0, j + 7, W, 1, lit(c, -0.18))
        i = rng.randint(0, 40)
        while i < W:
            p.box(i, j, 1, 7, lit(c, -0.18))
            p.box(i + rng.randint(4, 20), j + rng.randint(1, 5), rng.randint(4, 12), 1, lit(c, -0.08))
            i += rng.randint(34, 60)


def carpet(p, c):
    p.box(0, WALL, W, H - WALL, c)
    for j in range(WALL, H):
        for i in range(W):
            if (i * 7 + j * 13) % 11 == 0:
                p.dot(i, j, lit(c, 0.09))
            elif (i * 5 + j * 3) % 17 == 0:
                p.dot(i, j, lit(c, -0.1))


def tiles(p, c, step=20):
    for n, j in enumerate(range(WALL, H, step // 2 + 2)):
        for m, i in enumerate(range(0, W, step)):
            p.box(i, j, step, step // 2 + 2, lit(c, 0.05 if (n + m) % 2 else -0.03))
            p.box(i, j, step, 1, lit(c, 0.12))
            p.box(i, j, 1, step // 2 + 2, lit(c, 0.12))


DESK_X, ROW = (32, 88, 234, 290), (58, 110)


def grid(p, wood, seat, kind, rng, twin=False):
    """The 8 desks: 2 blocks with an aisle between them."""
    for y in ROW:
        for x in DESK_X:
            desk(p, x, y, wood, kind, rng, 50, twin)
            chair(p, x, y + 33, seat)


def discuss(night, rng):
    p = shell((134, 168, 146), (92, 126, 110))
    planks(p, (206, 154, 106), rng)
    window(p, 18, 5, 52, 28, night, rng)
    window(p, 252, 5, 52, 28, night, rng)
    notes(p, 116, 4, 90, 29, rng)
    clock(p, 86, 11)
    poster(p, 216, 8, 24, 22, (226, 124, 96), "bars")
    rug(p, 22, 70, 278, 66, (232, 190, 104), (176, 98, 76))
    # 1 long table. 4 people sit behind it and 4 in front of it.
    for x in (68, 130, 192, 254):
        p.solid(x - 7, 70, 15, 14, (92, 128, 142))
    shadow(p, 44, 118, 238, 4)
    p.box(50, 104, 6, 15, INK)
    p.box(266, 104, 6, 15, INK)
    p.solid(40, 108, 242, 7, (138, 84, 60))
    p.solid(40, 86, 242, 24, (186, 118, 80))
    for i in range(12):
        p.box(46 + rng.randint(0, 200), 90 + rng.randint(0, 14), rng.randint(8, 26), 1, (172, 106, 72))
    for x in (68, 130, 192, 254):
        p.box(x - 7, 100, 15, 7, INK)
        p.box(x - 6, 101, 13, 4, (120, 200, 210))
        p.box(x - 6, 105, 13, 1, (226, 226, 234))
        p.box(x - 5, 89, 11, 6, (250, 248, 240))
        p.box(x - 3, 91, 6, 1, (160, 160, 176))
        p.box(x - 3, 93, 5, 1, (160, 160, 176))
        clutter(p, x + 14, 92, rng)
    for x in (68, 130, 192, 254):
        chair(p, x, 134, (92, 128, 142))
    plant(p, 14, 66)
    plant(p, 306, 66)
    plant(p, 14, 152, (90, 130, 160))
    return p


def feature(night, rng):
    p = shell((78, 96, 140), (54, 66, 104))
    carpet(p, (124, 138, 172))
    lanes(p, 104, 3, 114, 31, rng)
    poster(p, 72, 6, 24, 24, (222, 108, 92), "lock")
    window(p, 8, 5, 54, 28, night, rng)
    clock(p, 230, 11)
    shelf(p, 254, 50, 56, rng)
    rug(p, 132, 86, 58, 44, (214, 122, 98), (120, 60, 74))
    grid(p, (170, 110, 78), (214, 122, 98), "doc", rng)
    plant(p, 128, 64)
    plant(p, 194, 64)
    return p


def prototype(night, rng):
    p = shell((242, 178, 150), (214, 134, 112))
    planks(p, (232, 204, 166), rng)
    window(p, 100, 4, 122, 30, night, rng)
    poster(p, 12, 6, 28, 25, (92, 100, 160), "shapes")
    for k, c in enumerate([(236, 100, 96), (246, 176, 84), (250, 222, 120), (120, 190, 150), (100, 160, 220), (160, 130, 210)]):
        p.solid(48 + (k % 3) * 13, 6 + (k // 3) * 13, 12, 12, c)
    notes(p, 236, 5, 70, 28, rng, (250, 244, 234))
    rug(p, 132, 86, 58, 44, (120, 188, 186), (66, 120, 134))
    grid(p, (246, 240, 232), (92, 160, 166), "design", rng)
    plant(p, 128, 64, (250, 244, 234))
    plant(p, 194, 64, (250, 244, 234))
    return p


def review(night, rng):
    p = shell((104, 72, 116), (76, 50, 90))
    carpet(p, (146, 104, 146))
    # The large screen shows the prototype. The rows of seats look at it.
    p.shade(92, 44, 138, 34, (255, 236, 190), 0.16)
    p.solid(96, 1, 130, 40, (58, 44, 72))
    p.box(99, 4, 124, 33, (250, 248, 244))
    p.box(99, 4, 124, 4, (236, 116, 104))
    p.box(104, 12, 40, 20, (150, 200, 240))
    p.blob(112, 20, [(6, 3), (4, 7), (2, 11), (0, 15), (0, 24), (0, 24)], (96, 150, 200))
    for j in range(3):
        p.box(150, 13 + j * 7, 44 - j * 8, 2, (120, 112, 140))
        p.box(150, 16 + j * 7, 34, 1, (190, 186, 204))
    p.solid(202, 14, 16, 16, (96, 184, 140))
    for i in range(3):
        p.box(206 + i, 22 + i, 2, 2, (250, 252, 250))
    for i in range(5):
        p.box(208 + i, 24 - i, 2, 2, (250, 252, 250))
    poster(p, 60, 7, 24, 24, (92, 164, 140), "check")
    poster(p, 238, 7, 24, 24, (222, 108, 92), "lock")
    for x in (20, 292):
        p.box(x + 4, 8, 2, 28, INK)
        p.solid(x, 6, 10, 9, (250, 216, 140))
        p.shade(x - 8, 14, 26, 20, (255, 224, 150), 0.18)
    rug(p, 132, 86, 58, 44, (232, 180, 100), (150, 84, 90))
    grid(p, (124, 84, 104), (226, 164, 92), "design", rng)
    return p


def build(night, rng):
    p = shell((92, 108, 120), (66, 78, 92))
    tiles(p, (156, 172, 176))
    for x in (6, 30, 270, 294):
        rack(p, x, 50, rng)
    p.solid(98, 3, 126, 31, (40, 44, 64))
    for j in range(7, 31, 3):
        i = 104 + rng.choice([0, 4, 8, 12])
        for _ in range(rng.randint(1, 3)):
            n = rng.randint(6, 24)
            p.box(i, j, n, 1, rng.choice([(120, 220, 170), (130, 180, 250), (244, 190, 110), (230, 130, 170), (170, 176, 200)]))
            i += n + 3
    window(p, 58, 5, 36, 28, night, rng, (190, 200, 208))
    window(p, 230, 5, 36, 28, night, rng, (190, 200, 208))
    p.box(0, 3, 58, 2, (214, 140, 84))
    p.box(266, 3, 56, 2, (214, 140, 84))
    rug(p, 132, 86, 58, 44, (96, 132, 160), (52, 72, 100))
    grid(p, (196, 150, 104), (70, 86, 112), "code", rng, True)
    plant(p, 128, 64, (214, 140, 84))
    plant(p, 194, 64, (214, 140, 84))
    return p


def ship(night, rng):
    p = shell((110, 172, 190), (232, 226, 212))
    tiles(p, (222, 218, 206), 26)
    window(p, 84, 1, 154, 35, night, rng)
    # A rocket on its stand behind the glass.
    x, y = 140, 6
    p.blob(x, y, [(5, 2), (4, 4), (3, 6), (3, 6), (2, 8), (2, 8), (2, 8), (2, 8), (2, 8), (2, 8), (2, 8), (2, 8), (2, 8), (1, 10), (0, 12), (0, 12), (0, 12), (0, 3)], (250, 246, 240))
    p.blob(x, y, [(5, 2), (4, 4), (3, 6), (3, 6)], (232, 96, 88))
    p.box(x + 8, y + 4, 2, 9, (212, 210, 222))
    p.box(x + 4, y + 7, 4, 4, (74, 130, 180))
    p.box(x, y + 14, 3, 4, (232, 96, 88))
    p.box(x + 9, y + 14, 3, 4, (232, 96, 88))
    p.box(x + 16, y + 2, 2, 24, (190, 100, 84))
    p.box(x + 13, y + 9, 4, 1, (190, 100, 84))
    p.solid(8, 6, 66, 26, (52, 62, 92))
    for i in range(9):
        p.box(12 + i * 6, 24 - [2, 5, 4, 8, 7, 10, 12, 11, 15][i], 5, 2, (110, 226, 170))
    p.box(12, 28, 40, 1, (150, 160, 190))
    poster(p, 250, 6, 24, 25, (236, 150, 84), "check")
    clock(p, 288, 11)
    for i in range(0, W, 12):
        for k in range(4):
            p.box(i + k, WALL + k, 6, 1, (244, 192, 84))
    rug(p, 132, 86, 58, 44, (236, 150, 110), (178, 86, 80))
    grid(p, (120, 164, 176), (236, 150, 84), "chart", rng)
    for bx, by, c in [(120, 64, (204, 156, 104)), (186, 64, (204, 156, 104)), (124, 54, (218, 172, 120))]:
        p.solid(bx, by - 11, 15, 12, c)
        p.box(bx + 6, by - 10, 3, 10, (240, 214, 160))
    return p


ROOMS = {"discuss": discuss, "feature": feature, "prototype": prototype, "review": review, "build": build, "ship": ship}


def room(name, night, n):
    p = ROOMS[name](night, random.Random(n * 100 + 7))
    # The opening for people: on the side that faces the middle of the building.
    left = n % 2 == 1
    x = 0 if left else W - 5
    p.box(x, 132, 5, 28, (70, 56, 66))
    p.box(x + (0 if left else 1), 135, 4, 25, (250, 226, 170))
    if night:
        lamp = p.im.copy()
        for j in range(H):
            for i in range(W):
                c = p.im.getpixel((i, j))[:3]
                glows = max(c) > 215 and max(c) - min(c) > 105 and min(c) < 160
                lamp.putpixel((i, j), mix(c, (22, 22, 62), 0.12 if glows else 0.42) + (255,))
        return lamp
    return p.im


# ---------------------------------------------------------------- people

FW, FH = 20, 32
HUES = [  # The order of `Hue` in the rules.
    (74, 118, 200), (78, 150, 96), (138, 104, 196), (224, 126, 62), (54, 152, 148),
    (92, 98, 190), (222, 172, 62), (214, 104, 138), (66, 154, 200), (116, 126, 142),
]
LOOKS = [  # Skin, hair, style.
    ((250, 212, 178), (96, 60, 44), "short"),
    ((222, 168, 126), (44, 36, 46), "bob"),
    ((146, 96, 70), (36, 28, 36), "puff"),
    ((252, 220, 190), (226, 156, 78), "bun"),
    ((190, 132, 94), (60, 42, 44), "beard"),
    ((240, 194, 156), (178, 182, 196), "sweep"),
]
# The character of the user: the only one with a cap, and with a shirt in the ink colour.
YOU, YOU_SHIRT, CAP = ((240, 194, 156), (92, 62, 48), "cap"), (62, 56, 82), (238, 98, 74)


def person(look, shirt, view, step=0, sit=False, arms=0, paper=False):
    """1 frame. `view` is front, back or side. `step` moves the legs, `arms` moves the hands."""
    skin, hair, style = look
    p = Pen(FW, FH)
    dark, bob = lit(shirt, -0.28), 1 if step else 0
    y = (5 if sit else 1) + bob
    trousers = (58, 62, 92)
    if not sit:
        lift = {0: (0, 0), 1: (2, 0), 2: (0, 2)}[step]
        if view == "side":
            spread = {0: 0, 1: 2, 2: 3}[step]
            p.box(7 - spread, 25, 4, 5, lit(trousers, -0.25))
            p.box(6 - spread, 29, 5, 2, INK)
            p.box(8 + spread, 25, 4, 5, trousers)
            p.box(8 + spread, 29, 5, 2, INK)
        else:
            for k, x in enumerate((6, 11)):
                p.box(x, 24, 4, 6 - lift[k], trousers)
                p.box(x - (k == 0), 30 - lift[k], 5, 2, INK)
    # Body.
    if view == "side":
        p.box(5, y + 14, 10, 11, INK)
        p.box(6, y + 15, 8, 9, shirt)
        p.box(6, y + 15, 2, 9, dark)
        hand = 14 + arms if sit else 9 + {0: 0, 1: 3, 2: -3}[step]
        p.box(9, y + 17, 3, 4, dark)
        p.box(min(9, hand), y + 20, max(hand - 9, 9 - hand) + 3, 2, dark)
        p.box(hand + 1, y + 20, 2, 2, skin)
    else:
        p.box(4, y + 14, 12, 11, INK)
        p.box(5, y + 15, 10, 9, shirt)
        p.box(5, y + 15, 10, 1, lit(shirt, 0.25))
        p.box(5, y + 22, 10, 2, dark)
        swing = {0: 0, 1: 1, 2: -1}[step]
        for x, s in ((2, swing), (15, -swing)):
            up = arms if (x == 2) else (1 - arms if sit else 0)
            p.box(x, y + 15, 3, 9 + s - (up if sit else 0), INK)
            p.box(x + (x == 2), y + 16, 2, 6 + s - (up if sit else 0), dark)
            p.box(x + (x == 2), y + 21 + s - (up if sit else 0), 2, 2, skin)
        if view == "front":
            p.box(8, y + 15, 4, 2, skin)
            p.box(9, y + 17, 2, 1, lit(shirt, 0.5))
        if paper:
            p.box(5, y + 17, 10, 8, INK)
            p.box(6, y + 18, 8, 6, (252, 250, 242))
            p.box(7, y + 19 + arms, 5, 1, (150, 150, 170))
            p.box(7, y + 21, 6, 1, (150, 150, 170))
            p.box(4, y + 20, 2, 2, skin)
            p.box(14, y + 20, 2, 2, skin)
    # Head.
    head = [(3, 8), (2, 10), (1, 12), (1, 12), (1, 12), (1, 12), (1, 12), (1, 12), (1, 12), (1, 12), (2, 10), (3, 8)]
    p.blob(3, y + 2, [(o - 1, w + 2) for o, w in head] + [(4, 6)], INK)
    p.blob(3, y + 3, head[:-1], skin)
    top, shine = hair, lit(hair, 0.25)
    if view == "back":
        p.blob(3, y + 2, head[:-2], top)
        p.box(6, y + 4, 6, 1, shine)
        if style in ("bob", "sweep"):
            p.box(4, y + 11, 12, 3, top)
        else:
            p.box(6, y + 12, 8, 1, skin)
    elif view == "side":
        p.blob(3, y + 2, [(3, 8), (2, 11), (1, 12), (1, 11)], top)
        p.box(4, y + 6, 5, 5 if style != "bob" else 8, top)
        p.box(7, y + 4, 5, 1, shine)
        p.box(13, y + 8, 1, 3, INK)
        p.box(15, y + 9, 1, 2, lit(skin, -0.12))
        if style == "beard":
            p.box(9, y + 11, 6, 3, top)
    else:
        p.blob(3, y + 2, [(3, 8), (2, 10), (1, 12), (1, 12)], top)
        p.box(6, y + 3, 5, 1, shine)
        fringe = {"short": [(4, 5, 4), (9, 2, 7)], "bob": [(4, 9, 2), (14, 9, 2), (6, 1, 8)], "puff": [(4, 3, 2), (14, 3, 2)],
                  "bun": [(4, 4, 2), (14, 4, 2), (6, 1, 3)], "beard": [(4, 2, 2), (14, 2, 2)], "cap": [(4, 4, 2), (14, 4, 2)], "sweep": [(4, 7, 2), (6, 2, 7), (14, 3, 2)]}[style]
        for x, h, w in fringe:
            p.box(x, y + 6, w, h, top)
        for x in (7, 12):
            p.box(x, y + 9, 1, 1 if paper else 2, INK)
        p.box(5, y + 11, 2, 1, mix(skin, (240, 110, 110), 0.4))
        p.box(13, y + 11, 2, 1, mix(skin, (240, 110, 110), 0.4))
        if style == "beard":
            p.blob(4, y + 11, [(0, 12), (1, 10), (2, 8)], top)
            p.box(8, y + 12, 4, 1, skin)
        else:
            p.box(9, y + 12, 2, 1, lit(skin, -0.4))
    if style == "cap":
        p.blob(3, y + 2, [(3, 8), (2, 10), (1, 12), (1, 12)] + [(1, 12)] * (view == "back"), CAP)
        p.box(6, y + 3, 5, 1, lit(CAP, 0.4))
        brim = {"front": (4, 6, 12), "back": (4, 7, 12), "side": (9, 6, 9)}[view]
        p.box(brim[0], y + brim[1], brim[2], 1, lit(CAP, -0.35))
    if style == "bun":
        p.box(7, y - 1, 6, 4, INK)
        p.box(8, y, 4, 3, top)
    if style == "puff":
        p.blob(2, y - 1, [(4, 8), (2, 12), (1, 14), (0, 16), (0, 16)], INK)
        p.blob(2, y, [(4, 8), (2, 12), (1, 14), (1, 14)], top)
        p.box(5, y + 1, 5, 1, shine)
    return p.im


# The order of the frames of 1 person. `art.rs` uses the same numbers.
FRAMES = [
    dict(view="front"), dict(view="front", step=1), dict(view="front", step=2),
    dict(view="front", paper=True), dict(view="front", paper=True, arms=1),
    dict(view="front", sit=True), dict(view="front", sit=True, arms=1),
    dict(view="back"), dict(view="back", step=1), dict(view="back", step=2),
    dict(view="back", sit=True), dict(view="back", sit=True, arms=1),
    dict(view="side"), dict(view="side", step=1), dict(view="side", step=2),
]


def people(look, shirts=HUES):
    """1 row for each shirt. The frames of the view to the left are the mirrored side frames at the end."""
    sheet = Image.new("RGBA", (FW * (len(FRAMES) + 3), FH * len(shirts)))
    for j, shirt in enumerate(shirts):
        for i, f in enumerate(FRAMES):
            sheet.paste(person(look, shirt, **f), (i * FW, j * FH))
        for k in range(3):
            side = sheet.crop(((12 + k) * FW, j * FH, (13 + k) * FW, (j + 1) * FH))
            sheet.paste(side.transpose(Image.FLIP_LEFT_RIGHT), ((15 + k) * FW, j * FH))
    return sheet


def save(im, name, k):
    """`k` is the size of 1 art pixel in the file."""
    # The app draws pictures with a smooth filter. Large pixels stay sharp.
    im.resize((im.width * k, im.height * k), Image.NEAREST).save(OUT / name, optimize=True)


if __name__ == "__main__":
    for n, name in enumerate(ROOMS):
        save(room(name, False, n), f"{name}-day.png", 4)
        save(room(name, True, n), f"{name}-night.png", 4)
    for n, look in enumerate(LOOKS):
        save(people(look), f"people-{n}.png", 3)
    save(people(YOU, [YOU_SHIRT]), "you.png", 3)
