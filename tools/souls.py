# NetherFlow - Copyright (C) 2026 Volodya.rua - GNU GPL v3 only, with additional terms (credit, name and logo): see LICENSE and NOTICE.
# Soul II's figures (pc/assets/souls.png), drawn here from nothing but numbers: a body lying on its back that lifts by
# its chest (24 moments of it), the skeleton inside it as it hangs there, and where the skeleton's dust lies.
#   python tools/souls.py            writes the picture the scene reads
#   python tools/souls.py look.png   a picture to look at, instead
# Everything's in the body's own measure: 1 its height, x towards its feet, y up, its middle where it would balance. The
# picture, 2048 wide, one number a pixel, each how far it is from an outline:
#   from row 0      the 24 moments, 6 to a row, 320 x 200 each
#   from row 800    the skeleton (1024 x 640), the body upright, facing us, the one hanging by its chest (400 x 640 each)
#   from row 1440   8192 points of the bones (x and y, two pixels each), from the middle outwards
#   from row 1456   24 moments each of: the lifted one standing up to face us, then drawn up by its chest into the beam,
#                   then laid down on its back. They turn by a right angle as a whole: that's left to the scene, every
#                   moment drawn with the head to the left (TURN)
import sys
import numpy as np
from PIL import Image

W, H = 1.28, .8  # (what each figure's picture covers)
FAR = .1  # (how far from the outline it's told)
N, M = 24, 24
LOOK = [round(i * (M - 1) / 5) for i in range(6)]  # (of each of the three, what a picture to look at shows)


def vec(a):
    a = np.radians(a)
    return np.array([np.cos(a), np.sin(a)])


# a smooth curve through (t, v, v …) at any t
def through(tab, t):
    tab = np.array(tab, float)
    x, y = tab[:, 0], tab[:, 1:]
    m = np.gradient(y, x, axis=0)
    i = np.clip(np.searchsorted(x, t) - 1, 0, len(x) - 2)
    h = (x[i + 1] - x[i])[:, None]
    u = np.clip((t - x[i])[:, None] / h, 0, 1)
    return (2 * u**3 - 3 * u**2 + 1) * y[i] + (u**3 - 2 * u**2 + u) * h * m[i] + (3 * u**2 - 2 * u**3) * y[i + 1] + (u**3 - u**2) * h * m[i + 1]


# a line of bones: where it starts, each one's length and which way it points, the bends between them rounded over `soft`
class Chain:
    def __init__(self, at, bones, soft, front, t0=0.):
        self.t0, self.front = t0, front
        end = sum(b[0] for b in bones)
        self.t = np.arange(0, end + 1e-9, .001)
        a = np.full_like(self.t, float(bones[0][1]))
        x = 0.
        for (l, w), (_, v) in zip(bones, bones[1:]):
            x += l
            u = np.clip((self.t - x + soft) / (2 * soft), 0, 1)
            a += (v - w) * u * u * (3 - 2 * u)
        self.a = np.radians(a)
        d = np.stack([np.cos(self.a), np.sin(self.a)], 1) * .001
        self.p = np.array(at) + np.concatenate([[[0, 0]], np.cumsum(d[:-1], 0)])

    # (t along it, o out of its front)
    def at(self, t, o=0.):
        t, o = np.atleast_1d(np.asarray(t, float)), np.atleast_1d(np.asarray(o, float))
        i = np.clip(t * 1000, 0, len(self.t) - 1).astype(int)
        d = np.stack([np.cos(self.a[i]), np.sin(self.a[i])], 1)
        n = np.stack([-d[:, 1], d[:, 0]], 1) * self.front
        return self.p[i] + d * (t - self.t[i])[:, None] + n * o[:, None]

    def dir(self, t):
        return np.degrees(self.a[min(int(max(t, 0) * 1000), len(self.a) - 1)])

    # a limb's outline: how far it goes to the front and to the back, along it (the ends rounded)
    def skin(self, tab):
        t = np.linspace(tab[0][0], tab[-1][0], 90)
        w = through(tab, t)
        cap = lambda e: np.sqrt(np.clip(1 - (1 - np.clip(e, 0, 1)) ** 2, 0, 1))
        k = cap((t - t[0]) / .022) * cap((t[-1] - t) / .012)
        return np.concatenate([self.at(t, w[:, 0] * k), self.at(t, -w[:, 1] * k)[::-1]])


# an outline drawn in a place of its own: (along d, along f)
def placed(at, d, f, pts, smooth=True):
    p = np.array(pts, float)
    if smooth:  # (a closed curve through them)
        q = np.concatenate([p[-1:], p, p[:2]])
        out = []
        for i in range(1, len(q) - 2):
            for u in np.linspace(0, 1, 6, endpoint=False):
                a, b, c, e = q[i - 1], q[i], q[i + 1], q[i + 2]
                out.append(.5 * (2 * b + (c - a) * u + (2 * a - 5 * b + 4 * c - e) * u * u + (3 * b - a - 3 * c + e) * u**3))
        p = np.array(out)
    return np.array(at) + p[:, :1] * d + p[:, 1:] * f


class Canvas:
    def __init__(self, w, h, W=W, H=H):
        x = (np.arange(w) + .5) / w * W - W / 2
        y = H / 2 - (np.arange(h) + .5) / h * H
        self.x, self.y = np.meshgrid(x, y)
        self.d = np.full((h, w), 9.)

    def poly(self, p):
        d, wind = np.full_like(self.d, 9.), np.zeros_like(self.d)
        for a, b in zip(p, np.roll(p, -1, 0)):
            v = b - a
            qx, qy = self.x - a[0], self.y - a[1]
            u = np.clip((qx * v[0] + qy * v[1]) / max(v @ v, 1e-12), 0, 1)
            d = np.minimum(d, (qx - v[0] * u) ** 2 + (qy - v[1] * u) ** 2)
            c = v[0] * qy - v[1] * qx
            wind += ((a[1] <= self.y) & (b[1] > self.y) & (c > 0)).astype(int) - ((b[1] <= self.y) & (a[1] > self.y) & (c < 0))
        return np.sqrt(d) * np.where(wind != 0, -1, 1)

    def add(self, d, k=0.):
        if k > 0:
            m = np.clip(k - np.abs(self.d - d), 0, None) / k
            self.d = np.minimum(self.d, d) - m * m * k * .25
        else:
            self.d = np.minimum(self.d, d)

    def cut(self, d):
        self.d = np.maximum(self.d, -d)

    # a line of any thickness, (x, y, r) its points
    def stroke(self, p, r):
        p = np.asarray(p, float)
        r = np.broadcast_to(np.asarray(r, float), len(p))
        for i in range(len(p) - 1):
            v = p[i + 1] - p[i]
            qx, qy = self.x - p[i][0], self.y - p[i][1]
            u = np.clip((qx * v[0] + qy * v[1]) / max(v @ v, 1e-12), 0, 1)
            self.add(np.hypot(qx - v[0] * u, qy - v[1] * u) - (r[i] + (r[i + 1] - r[i]) * u))

    def ball(self, p, r):
        p = np.ravel(p)
        self.add(np.hypot(self.x - p[0], self.y - p[1]) - r)

    def oval(self, p, d, f, rd, rf):
        p = np.ravel(p)
        a = ((self.x - p[0]) * d[0] + (self.y - p[1]) * d[1]) / rd
        b = ((self.x - p[0]) * f[0] + (self.y - p[1]) * f[1]) / rf
        return (np.hypot(a, b) - 1) * min(rd, rf)


HEAD = [(-.034, .018), (-.016, .036), (-.0135, .053), (-.002, .0595), (.0105, .0575), (.0165, .0555), (.0225, .0600), (.0290, .0580), (.0360, .0680), (.0445, .0640), (.0545, .0572), (.063, .0588), (.080, .0560), (.102, .039), (.115, .008), (.106, -.025), (.081, -.0465), (.055, -.0495), (.026, -.038), (.004, -.0285), (-.030, -.0295)]
FOOT = [(.018, .014), (.046, -.002), (.076, -.0135), (.101, -.0205), (.1135, -.0280), (.108, -.0360), (.082, -.0365), (.046, -.0300), (.012, -.0365), (-.016, -.0405), (-.035, -.034), (-.0390, -.018), (-.024, .010), (-.004, .022)]
TRUNK = [(0., .026, .032), (.02, .041, .054), (.055, .0475, .0655), (.10, .0455, .0555), (.15, .0405, .0385), (.20, .0465, .0405), (.25, .0585, .0505), (.295, .0625, .0555), (.325, .0530, .0530), (.35, .0345, .0410), (.375, .0245, .0300), (.40, .0225, .0265), (.43, .0235, .0265)]
LEG = [(-.03, .026, .036), (0., .0430, .0530), (.05, .0455, .0490), (.10, .0430, .0415), (.16, .0370, .0345), (.21, .0315, .0295), (.245, .0320, .0260), (.28, .0255, .0285), (.325, .0225, .0355), (.37, .0200, .0320), (.42, .0170, .0210), (.46, .0155, .0155), (.49, .016, .016)]
ARM = [(-.022, .020, .022), (.0, .0265, .0275), (.035, .0260, .0275), (.08, .0220, .0240), (.13, .0175, .0185), (.163, .0165, .0185), (.195, .0185, .0165), (.25, .0140, .0130), (.295, .0112, .0104), (.31, .011, .010)]
# (facing us: the same to either side)
WIDE = [(-.012, .020), (.005, .052), (.03, .0735), (.06, .0770), (.10, .0700), (.15, .0590), (.19, .0595), (.24, .0715), (.285, .0845), (.318, .0930), (.338, .0800), (.352, .0500), (.368, .0300), (.39, .0245), (.43, .0245)]
FACE = [(-.013, .010), (-.004, .0215), (.012, .0295), (.034, .0350), (.046, .0385), (.058, .0405), (.066, .0375), (.082, .0365), (.102, .0270)]
THICK = [.03, .0410, .0440, .0405, .0350, .0315, .0300, .0275, .0315, .0275, .0195, .0150, .0165]
TOES = [(-.012, .015), (.012, .0175), (.040, .0215), (.066, .0225), (.083, .0165), (.090, .002), (.084, -.0130), (.062, -.0190), (.030, -.0180), (.006, -.0165)]
TS = np.linspace(0, .43, 44)


# an outline told by how far it is from its middle, all the way round: any two can be melted into each other
def round_(pts, mid):
    p = placed((0, 0), np.array([1., 0.]), np.array([0., 1.]), pts) - mid
    e = np.roll(p, -1, 0) - p
    out = []
    for a in np.linspace(0, 2 * np.pi, 160, endpoint=False):
        u = np.array([np.cos(a), np.sin(a)])
        den = u[0] * e[:, 1] - u[1] * e[:, 0]
        den = np.where(np.abs(den) < 1e-12, 1e-12, den)
        t = (p[:, 0] * e[:, 1] - p[:, 1] * e[:, 0]) / den
        v = (p[:, 0] * u[1] - p[:, 1] * u[0]) / den
        on = (t > 0) & (v >= -1e-9) & (v <= 1 + 1e-9)
        out.append(t[on].max())
    return np.array(out)


def outline(r, mid):
    a = np.linspace(0, 2 * np.pi, len(r), endpoint=False)
    return np.stack([mid[0] + r * np.cos(a), mid[1] + r * np.sin(a)], 1)


NECK, SOLE, SOLE2 = (.05, 0.), (.03, -.014), (.036, .0015)
SIDE = dict(girth=through(TRUNK, TS), head=round_(HEAD, NECK), head_at=np.array([.409, -.003]), leg=np.array(LEG)[:, 1:], foot=round_(FOOT, SOLE), sole=np.array(SOLE), soft=np.array(.009))
FRONT = dict(girth=np.repeat(through(WIDE, TS), 2, 1), head=round_(FACE + [(.114, .004)] + [(a, -b) for a, b in FACE[::-1]], NECK), head_at=np.array([.400, .002]), leg=np.stack([THICK, THICK], 1), foot=round_(TOES, SOLE2), sole=np.array(SOLE2), soft=np.array(.022))


# which way every bone points: the trunk from the hip up, the crown; each leg (where it starts along the trunk and out of
# its front; thigh, shin, foot), each arm (the same; upper, fore, hand; its thumb to this side or that), the near one first
def figure(shape, trunk, up, legs, arms):
    return dict(shape, trunk=np.array(trunk, float), up=np.array(float(up)), legs=np.array(legs, float), arms=np.array(arms, float))


LYING = figure(SIDE, [181, 176, 176, 185, 187], 181, [(.056, .004, 1, -2, 80), (.064, .012, 2, -1, 66)], [(.322, -.006, -5, 5, 4, 1), (.310, -.002, -3, 6, 4, 1)])
LIFTED = figure(SIDE, [150, 157, 174, 200, 232], 241, [(.056, .004, -26, -39, -20), (.064, .012, -11, -23, -2)], [(.322, -.006, -40, -16, -9, 1), (.310, -.002, -60, -37, -32, 1)])
UPRIGHT = figure(FRONT, [90] * 5, 93, [(.036, -.043, -94, -91.5, -98), (.036, .043, -84, -95, -84)], [(.318, -.086, -113, -103, -107, 1), (.318, .086, -66, -78, -70, -1)])
HUNG = figure(SIDE, [80, 88, 104, 130, 160], 172, [(.056, .004, -84, -103, -72), (.064, .012, -70, -99, -62)], [(.322, -.006, -103, -88, -84, 1), (.318, .012, -86, -72, -70, 1)])


# between two of them: the trunk goes first, the head and the limbs after it
def between(a, b, k, lead=1.35):
    first = 1 - (1 - k) ** lead
    out = {n: a[n] + (b[n] - a[n]) * k for n in a}
    out["trunk"] = a["trunk"] + (b["trunk"] - a["trunk"]) * np.array([first, first, first, first, k])
    return out


# one of them, turned as a whole, its hip about `at`
class Pose:
    def __init__(self, f, turn=0., at=(0., 0.)):
        self.f, self.t = f, .06
        g = f["trunk"] + turn
        T = self.trunk = Chain(np.array(at) - vec(g[0]) * .06, list(zip((.12, .08, .08, .07, .08), g)), .04, -1)
        self.hip, self.head_at, self.up = T.at(.06)[0], T.at(*f["head_at"])[0], float(f["up"]) + turn
        self.legs = [(Chain(T.at(t, o)[0], [(.245, a + turn), (.24, b + turn)], .02, 1), c + turn) for t, o, a, b, c in f["legs"]]
        self.arms = [(Chain(T.at(t, o)[0], [(.163, a + turn), (.14, b + turn)], .014, 1), c + turn, m) for t, o, a, b, c, m in f["arms"]]


# a hand: the fingers' bones, each a line of points from the wrist (a palm's width, curled a little more at each joint);
# m: its thumb to this side (1), that (-1), or seen from its edge (0)
def fingers(at, a, m=1.):
    out = []
    for i, (o, l, b) in enumerate([(.0105, .95, 9), (.0038, 1.06, 3), (-.0030, 1., -3), (-.0093, .82, -9)]):
        d, n = vec(a), vec(a + 90) * m
        p = [at + n * o * .45, at + d * .045 * (.94 + .06 * l) + n * o]
        w = b * .7
        for j, s in enumerate((.0235, .0155, .0115)):
            w -= (7, 13, 11)[j] + i * 2
            p.append(p[-1] + vec(a + w * m) * s * l)
        out.append(p)
    n = vec(a + 90) * m
    th = [at + n * .006, at + vec(a + 38 * m) * .024 + n * .004]
    th += [th[-1] + vec(a + 24 * m) * .017]
    th += [th[-1] + vec(a + 8 * m) * .013]
    return out, th


def blank(c):
    o = Canvas.__new__(Canvas)
    o.x, o.y, o.d = c.x, c.y, np.full_like(c.d, 9.)
    return o


def palm(c, ch, hand, m):
    o = blank(c)
    w = ch.at(.303)[0]
    fs, th = fingers(w, hand, m)
    d, n = vec(hand), vec(hand + 90) * m
    o.add(c.oval(w + d * .025 + n * .0008, d, vec(hand + 90), .0225, .0128 * max(abs(m), .25)), .004)  # (the palm, its heel round; narrower seen edge-on)
    for p in fs:
        o.stroke(p[:2], (.0074, .0072))
        o.stroke(p[1:], (.0067, .0057, .0052, .0044))  # (thinner to a round tip, a knuckle at each joint)
        o.ball(p[2], .0060), o.ball(p[3], .0054)
    o.stroke([w + n * .002 + d * .008, th[1]], (.0098, .0090))  # (the thumb's ball)
    o.stroke(th[1:], (.0080, .0064, .0050))
    return o.d


def body(c, s):
    f = s.f
    c.add(c.poly(s.trunk.skin(np.column_stack([TS, f["girth"]]))))
    c.add(c.poly(placed(s.head_at, vec(s.up), vec(s.up - 90), outline(f["head"], NECK), False)), .011)
    legs = blank(c)
    for ch, foot in s.legs:
        leg = blank(c)
        leg.d = c.poly(ch.skin(np.column_stack([np.array(LEG)[:, 0], f["leg"]])))
        leg.add(c.poly(placed(ch.at(.484)[0], vec(foot), vec(foot + 90), outline(f["foot"], f["sole"]), False)), .014)
        legs.add(leg.d)
    c.add(legs.d, .011)
    for ch, hand, m in s.arms:
        arm = blank(c)
        arm.d = c.poly(ch.skin(ARM))
        arm.add(palm(c, ch, hand, m), .008)
        c.add(arm.d, float(f["soft"]))


def bones(c, s):
    T, t0 = s.trunk, s.t
    at = lambda t, o: T.at(t0 + np.asarray(t), o)
    # the far side first: nothing but thinner, where it shows
    for side, (ch, foot) in list(enumerate(s.legs))[::-1]:
        q = lambda t, o=0.: ch.at(t, o)[0]
        c.ball(q(0), .0145)
        c.stroke([q(0), q(.018, -.013)], (.0095, .0105))
        c.stroke([q(.018, -.012), q(.06, -.004), q(.13, .003), q(.2, .001), q(.226, -.001)], (.0105, .0078, .0072, .0082, .0115))
        c.ball(q(.233, -.005), .0128)
        c.ball(q(.232, .006), .0110)
        c.ball(q(.236, .0245), .0078)
        c.stroke([q(.2585, .0035), q(.275, .0035), q(.31, .002), q(.40, .0), q(.455, .001), q(.472, .003)], (.0135, .0098, .0066, .0058, .0068, .0092))
        c.stroke([q(.268, -.0165), q(.30, -.0150), q(.40, -.0125), q(.462, -.0105), q(.478, -.010)], (.0052, .0032, .0030, .0034, .0055))
        o, d, n = ch.at(.490)[0], vec(foot), vec(foot + 90)
        g = lambda a, b: o + d * a + n * b
        c.stroke([g(-.003, .002), g(.012, -.006)], (.0105, .0095))  # talus
        c.stroke([g(-.026, -.026), g(-.008, -.017), g(.014, -.016)], (.0118, .0105, .0085))  # heel
        c.stroke([g(.024, -.009), g(.036, -.013)], (.0088, .0078))
        for i, (b, e) in enumerate([(.002, .003), (-.003, -.002), (-.008, -.0065), (-.0125, -.0115)]):
            c.stroke([g(.040, -.012 + b), g(.074 - .003 * i, -.0215 + e)], (.0036, .0034))
            c.stroke([g(.0815 - .003 * i, -.0235 + e), g(.092 - .004 * i, -.0262 + e * .9)], (.0031, .0026))
            c.stroke([g(.0975 - .004 * i, -.0275 + e * .85), g(.1035 - .005 * i, -.0298 + e * .8)], (.0026, .0021))
    # the pelvis: the wing, the ring under it, the tail of the spine
    d, f = vec(T.dir(t0)), vec(T.dir(t0) - 90)
    o = s.hip
    wing = [(.010, .004), (.026, .026), (.046, .041), (.058, .037), (.073, .016), (.078, -.010), (.070, -.034), (.052, -.047), (.030, -.041), (.014, -.026), (-.002, -.016)]
    c.add(c.poly(placed(o, d, f, wing)))
    c.stroke([o + d * a + f * b for a, b in [(0, 0), (-.018, -.016), (-.040, -.020), (-.047, -.008), (-.034, .014), (-.016, .036), (-.004, .034), (.006, .014)]], (.011, .0075, .0088, .0062, .0052, .0072, .0066, .009))
    tail = [(.066, -.046), (.050, -.054), (.034, -.059), (.018, -.0605), (.004, -.058), (-.008, -.052)]
    c.stroke([o + d * a + f * b for a, b in tail], np.linspace(.0092, .0032, len(tail)))
    # the spine: five, twelve, seven
    back = lambda t: np.interp(t, [.06, .10, .15, .22, .29, .335], [-.038, -.0235, -.0275, -.036, -.024, -.008])
    ts = list(np.linspace(.080, .146, 5)) + list(np.linspace(.161, .282, 11)) + list(np.linspace(.2925, .3315, 6))
    for i, t in enumerate(ts):
        r = np.interp(i, [0, 5, 15, 21], [.0070, .0060, .0050, .0040])
        b = back(t)
        c.stroke([at(t, b - .006)[0], at(t, b + .006)[0]], r)
        c.stroke([at(t, b - .007)[0], at(t - (.004 if i < 5 else .009), b - (.018 if i < 5 else .0175 if i < 16 else .012))[0]], (.0030, .0021))  # (its spike)
    # the ribs, the breastbone they meet at, the collarbone, the shoulder blade
    for i in range(11):
        tv = .281 - .0136 * i
        front = [.030, .042, .0495, .0535, .0555, .0565, .0560, .053, .047, .030, .004][i]
        drop = [.012, .021, .028, .034, .039, .043, .047, .050, .052, .045, .030][i]
        w = np.linspace(0, 1, 15)
        o_ = -.0455 + (front + .0455) * (1 - np.cos(np.pi * np.clip((w - .1) / .9, 0, 1))) / 2
        o_[0] = back(tv) - .002
        u = w * w * (3 - 2 * w)
        t = tv - drop * u + (.018 * np.clip(w - .72, 0, 1) / .28 * (i < 9))
        c.stroke(at(t, o_), np.interp(w, [0, .3, .8, 1], [.0036, .0041, .0038, .0031]))
    c.stroke(at([.262, .245, .215, .180, .168], [.0375, .0475, .0570, .0590, .0570]), (.0062, .0052, .0044, .0044, .0028))
    c.stroke(at([.263, .272, .279, .271], [.036, .024, .010, -.008]), (.0048, .0038, .0036, .0046))
    c.stroke(at([.266, .232, .196], [-.050, -.0595, -.0565]), (.0052, .0046, .0030))
    c.stroke(at([.272, .266, .262], [-.012, -.030, -.050]), (.0052, .0040, .0046))
    # the arms
    for side, (ch, hand, _) in list(enumerate(s.arms))[::-1]:
        q = lambda t, o=0.: ch.at(t, o)[0]
        c.ball(q(.002, .001), .0128)
        c.stroke([q(.004, -.002), q(.03, -.001), q(.09, 0), q(.14, 0), q(.155, 0)], (.0105, .0070, .0058, .0062, .0088))
        c.ball(q(.1565, .004), .0078)
        c.stroke([q(.163, -.0085), q(.174, -.0068), q(.23, -.0058), q(.285, -.0060), q(.296, -.0062)], (.0072, .0056, .0037, .0032, .0040))
        c.stroke([q(.171, .0062), q(.181, .0058), q(.23, .0078), q(.285, .0052), q(.296, .0048)], (.0058, .0040, .0037, .0046, .0060))
        w = ch.at(.303)[0]
        fs, th = fingers(w, hand)
        d, n = vec(hand), vec(hand + 90)
        for a, b in [(.004, .006), (.004, -.001), (.005, -.0075), (.0115, .0035), (.012, -.004)]:
            c.ball(w + d * a + n * b, .0036)
        for p in fs:
            p = [p[0] + (p[1] - p[0]) * .34] + p[1:]
            for j in range(4):
                a, b = np.array(p[j]), np.array(p[j + 1])
                v = (b - a) / np.hypot(*(b - a))
                c.stroke([a + v * .0026, (a + b) / 2, b - v * .0026], np.array([.0031, .0022, .0030]) * (1 - .1 * j))
        for j in range(3):
            a, b = np.array(th[j]), np.array(th[j + 1])
            v = (b - a) / np.hypot(*(b - a))
            c.stroke([a + v * (.006 if j == 0 else .0026), b - v * .0026], .0030 - .0002 * j)
    # the skull: the brain's case with the face on it, the holes of the eye and the nose, the jaw let fall a little
    d, f, o = vec(s.up), vec(s.up - 90), s.head_at
    case = [(.018, .006), (.020, .022), (.014, .030), (.0165, .0555), (.030, .0565), (.0345, .0505), (.045, .0580), (.0555, .0535), (.064, .0560), (.080, .0535), (.101, .0370), (.112, .007), (.103, -.026), (.077, -.0455), (.054, -.0475), (.032, -.0370), (.020, -.0180)]
    c.add(c.poly(placed(o, d, f, case)))
    c.cut(c.oval(o + d * .0520 + f * .0365, d, f, .0125, .0112))
    c.cut(c.oval(o + d * .0355 + f * .0505, d, f, .0068, .0042))
    c.cut(c.oval(o + d * .0325 + f * .0150, d, f, .0042, .0120))
    jaw = [(.030, .002), (.027, .012), (.012, .0165), (.0095, .0250), (.0095, .0525), (-.002, .0550), (-.0125, .0500), (-.0105, .0300), (-.001, .0050), (.012, -.0015)]
    hinge, fall = np.array([.028, .005]), np.radians(6)
    turn = np.array([[np.cos(fall), np.sin(fall)], [-np.sin(fall), np.cos(fall)]])
    jaw = [tuple(hinge + turn.T @ (np.array(p) - hinge)) for p in jaw]
    c.add(c.poly(placed(o, d, f, jaw)))


def told(d):  # (how far, finest about the outline itself)
    return np.round((.5 + .5 * np.sign(d) * np.sqrt(np.clip(np.abs(d) / FAR, 0, 1))) * 255).astype(np.uint8)


# (where its hip is when it balances about the middle)
def balanced(f, turn=0.):
    c, at = Canvas(144, 144, 1.28, 1.28), np.zeros(2)
    for _ in range(2):
        c.d[:] = 9.
        body(c, Pose(f, turn, at))
        on = c.d < 0
        at = at - [c.x[on].mean(), c.y[on].mean()]
    return Pose(f, turn, at)


# one of them in pieces, each to turn about its joint (the scene moves them): the trunk, the head, then the near arm's upper
# part and the rest of it, the far arm's, the near leg's, the far leg's. And the joints: shoulders, elbows, hips, knees, neck
def pieces(f):
    s = balanced(f)
    c = Canvas(640, 640, W, W)
    new = lambda: blank(c)
    def two(ch, tab, t):  # (cut at a joint, both its ends round)
        whole = c.poly(ch.skin(tab))
        a, b = through(tab, np.array([t]))[0]
        at, d = ch.at(t, (a - b) / 2)[0], vec(ch.dir(t))
        ball, past = np.hypot(c.x - at[0], c.y - at[1]) - (a + b) / 2, (c.x - at[0]) * d[0] + (c.y - at[1]) * d[1]
        up, low = new(), new()
        up.d, low.d = np.minimum(np.maximum(whole, past), ball), np.minimum(np.maximum(whole, -past), ball)
        return up, low, at
    trunk, head = new(), new()
    trunk.d = c.poly(s.trunk.skin(np.column_stack([TS, f["girth"]])))
    head.d = c.poly(placed(s.head_at, vec(s.up), vec(s.up - 90), outline(f["head"], NECK), False))
    out, at = [trunk.d, head.d], dict(S=[], E=[], H=[], K=[])
    for ch, hand, m in s.arms:
        up, low, e = two(ch, ARM, .163)
        low.add(palm(c, ch, hand, m), .008)
        out += [up.d, low.d]
        at["S"].append(ch.at(0)[0]), at["E"].append(e)
    for ch, foot in s.legs:
        up, low, k = two(ch, np.column_stack([np.array(LEG)[:, 0], f["leg"]]), .245)
        low.add(c.poly(placed(ch.at(.484)[0], vec(foot), vec(foot + 90), outline(f["foot"], f["sole"]), False)), .014)
        out += [up.d, low.d]
        at["H"].append(ch.at(0)[0]), at["K"].append(k)
    return out, [np.concatenate(at[k]) for k in "SEHK"] + [np.concatenate([s.head_at, [0, 0]])]


# where each hand's knuckles are, its way and which side its thumb is (the scene turns the fingers about them): the two it
# stays as, the skeleton, then the 24 moments of the lifting
def hands():
    v = []
    for f in [UPRIGHT, HUNG, LIFTED] + [between(LYING, LIFTED, i / (N - 1), 1.6) for i in range(N)]:
        for ch, hand, m in balanced(f).arms:
            v.append((*(ch.at(.303)[0] + vec(hand) * .045), np.radians(hand), m))
    return f"const HANDS = array<vec4f, {len(v)}>(" + ", ".join("vec4f(" + ", ".join(f"{n:.4f}" for n in q) + ")" for q in v) + ");"


# both of them laid out in a place of the picture, and what the scene must know of it (souls.txt: where each piece is on the
# body, where in the picture, the joints)
def laid(out, x0, y0, wide, high):
    cut = []
    for who, f in enumerate((UPRIGHT, HUNG)):
        ds, joints = pieces(f)
        for d in ds:
            ys, xs = np.nonzero(d < .042)
            cut.append((who, d[ys.min():ys.max() + 1, xs.min():xs.max() + 1], xs.min(), ys.min()))
        cut.append((who, joints, 0, 0))
    at, x, y, row = {}, 0, 0, 0
    for i in sorted((i for i, c in enumerate(cut) if not isinstance(c[1], list)), key=lambda i: -cut[i][1].shape[0]):
        h, w = cut[i][1].shape
        if x + w > wide:
            x, y, row = 0, y + row + 1, 0
        assert y + h <= high, "the pieces don't fit"
        out[y0 + y:y0 + y + h, x0 + x:x0 + x + w] = told(cut[i][1])
        at[i] = (x0 + x + .5, y0 + y + .5)
        x, row = x + w + 1, max(row, h)
    text = ""
    for who, name in enumerate(("UP", "HUNG")):
        mine = [i for i, c in enumerate(cut) if c[0] == who]
        v = []
        for i in mine[:-1]:
            (h, w), px, py = cut[i][1].shape, cut[i][2], cut[i][3]
            v.append(((px + .5) / 500 - .64, .64 - (py + h - .5) / 500, (px + w - .5) / 500 - .64, .64 - (py + .5) / 500))
        for a, b in zip(mine[:-1:2], mine[1:-1:2]):
            v.append(at[a] + at[b])
        v += [tuple(j) for j in cut[mine[-1]][1]]
        text += f"const {name} = array<vec4f, {len(v)}>(" + ", ".join("vec4f(" + ", ".join(f"{n:.4f}".rstrip("0") for n in q) + ")" for q in v) + ");\n"
    return text


# the 24 moments of the lifting, then the three others'  (TURN: how far each is turned back, its first and its last moment)
TURN = [(UPRIGHT, LIFTED, 0, 90), (HUNG, UPRIGHT, 90, 90), (LYING, HUNG, 90, 0)]


def moment(i):
    c = Canvas(320, 200)
    if i < N:
        k = i / (N - 1)
        body(c, balanced(between(LYING, LIFTED, k, 1.6)))
    else:
        to, was, a, b = TURN[(i - N) // M]
        k = (i - N) % M / (M - 1)
        body(c, balanced(between(was, to, k), a + (b - a) * k))
    return c.d


def main():
    look = len(sys.argv) > 1
    from concurrent.futures import ProcessPoolExecutor
    with ProcessPoolExecutor(8) as pool:
        flesh = list(pool.map(moment, range(N + 3 * M) if not look else [N + j * M + i for j in range(3) for i in LOOK]))
    c = Canvas(1024, 640)
    bones(c, balanced(LIFTED))
    # the dust: as many points as will fit, evenly over the bones
    rng = np.random.default_rng(7)
    ys, xs = np.nonzero(c.d < -.0006)
    pick = rng.permutation(len(xs))[:8192]
    p = np.stack([(xs[pick] + rng.random(len(pick))) / 1024 * W - W / 2, H / 2 - (ys[pick] + rng.random(len(pick))) / 640 * H], 1)
    p = p[np.argsort(np.hypot(p[:, 0], p[:, 1]))]
    if look:  # (the three, each turned as the scene turns it)
        rows = []
        for j in range(3):
            row = []
            for n, i in enumerate(LOOK):
                t = TURN[j][2] + (TURN[j][3] - TURN[j][2]) * i / (M - 1)
                d = flesh[j * 6 + n]
                g = np.clip(.5 - d / .004, 0, 1) + .5 * np.exp(-np.clip(d, 0, None) / .02)
                im = Image.new("L", (320, 320))
                im.paste(Image.fromarray((np.clip(g, 0, 1) * 255).astype(np.uint8)), (0, 60))
                row.append(np.array(im.rotate(-t, Image.BICUBIC)))
            rows.append(np.hstack(row))
        Image.fromarray(np.vstack(rows)).save(sys.argv[1])
        return
    out = np.zeros((1456 + M // 2 * 200, 2048), np.uint8)
    for i, d in enumerate(flesh):
        at = (i // 6 * 200, i % 6 * 320) if i < N else (1456 + (i - N) // 6 * 200, (i - N) % 6 * 320)
        out[at[0]:][:200, at[1]:][:, :320] = told(d)
    out[800:1440, :1024] = told(c.d)
    print(laid(out, 1024, 800, 1024, 640) + hands())
    q = np.clip(np.round((p / [W, H] + .5) * 65535), 0, 65535).astype(np.uint32)
    out[1440:1456] = np.stack([q[:, 0] >> 8, q[:, 0] & 255, q[:, 1] >> 8, q[:, 1] & 255], 1).reshape(16, 2048)
    at = __file__.replace("\\", "/").rsplit("/", 2)[0] + "/pc/assets/souls.png"
    Image.fromarray(out).save(at, optimize=True)
    print(at)


if __name__ == "__main__":
    main()
