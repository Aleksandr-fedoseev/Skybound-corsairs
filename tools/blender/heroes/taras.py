"""Тарас: тюремный смотритель, цепной кистень. Тяжёлый: движения медленнее, шар тянет руку."""
import math

import numpy as np

from moves import keys, wave

VIEW = (-1200, -520, 2460, 2760)
HEEL = (480, 2580)
AXIS = (790, 2580)
BEND = (1, 1)

GRIP, RING = (432, 1475), (442, 1775)
BALL_RING, BALL_END = (442, 2080), (442, 2370)
BONES = {
    "root": ((810, 1260), (810, 1150), None),
    "spine": ((810, 1150), (800, 940), "root"),
    "chest": ((800, 940), (785, 640), "spine"),
    "head": ((775, 545), (790, 230), "chest"),
    "hair": ((640, 400), (560, 500), "head"),
    "shoulder_r": ((440, 700), (375, 1070), "chest"),
    "fore_r": ((375, 1070), (400, 1370), "shoulder_r"),
    "hand_r": ((400, 1370), (440, 1530), "fore_r"),
    "handle": (GRIP, RING, "hand_r"),
    "ball": (BALL_RING, BALL_END, None),
    "shoulder_l": ((1070, 700), (1125, 1060), "chest"),
    "fore_l": ((1125, 1060), (1160, 1340), "shoulder_l"),
    "hand_l": ((1160, 1340), (1185, 1500), "fore_l"),
    "coat_r1": ((560, 1220), (460, 1620), "root"),
    "coat_r2": ((460, 1620), (400, 2140), "coat_r1"),
    "coat_m": ((800, 1240), (800, 1990), "root"),
    "coat_l1": ((1010, 1220), (1070, 1620), "root"),
    "coat_l2": ((1070, 1620), (1130, 2120), "coat_l1"),
    "thigh_r": ((670, 1480), (590, 1950), None),
    "shin_r": ((590, 1950), (500, 2380), None),
    "foot_r": ((500, 2380), (475, 2560), None),
    "thigh_l": ((930, 1480), (945, 1940), None),
    "shin_l": ((945, 1940), (960, 2330), None),
    "foot_l": ((960, 2330), (1130, 2470), None),
}
PIECES = [
    ("coat", 0.0, ["coat_r1", "coat_r2", "coat_m", "coat_l1", "coat_l2"]),
    ("arm_l", 0.1, ["shoulder_l", "fore_l", "hand_l"]),
    ("hips", 0.11, ["root"]),
    ("leg_l", 0.12, ["thigh_l", "shin_l", "foot_l"]),
    ("leg_r", 0.14, ["thigh_r", "shin_r", "foot_r"]),
    ("torso", 0.2, ["root", "spine", "chest", "head", "hair"]),
    ("blink", 0.25, ["head"]),
    ("roar", 0.25, ["head"]),
    ("grit", 0.25, ["head"]),
    ("handle", 0.6, ["handle"], {"from": ((260, 1630), (260, 700)), "to": (GRIP, RING)}),
    ("ball", 0.65, ["ball"], {"from": ((1076, 1060), (1076, 1820)), "to": (BALL_RING, BALL_END)}),
    ("arm_r", 0.7, ["shoulder_r", "fore_r", "hand_r"]),
]
DEFAULT = ("coat", "arm_l", "hips", "leg_l", "leg_r", "torso", "handle", "ball", "arm_r")
CHAIN = (("handle", (442, 1772)), ("ball", (442, 2090)), 330, 0.9, 0.62)
BALL = ("ball", "handle", RING, BALL_RING, 2540)
LEN = 310  # длина цепи, px
SPARK = (0.62, 0.60, 1.0, 0.85)
TRAILS = {"ball": ("ball", (442, 2085), (442, 2400), SPARK)}
TRACK = {"ball": ("ball", (442, 2225)), "palm_l": ("hand_l", (1185, 1450))}


def tune(pts, bones):
    x, y = pts[:, 0], pts[:, 1]
    out = {}
    if "head" in bones:
        face = np.clip((560 - y) / 30, 0, 1) * (x > 640) * (x < 940)          # воротник остаётся на груди
        collar = ((x < 700) & (y > 440)) | ((x > 905) & (y > 450))
        out["head"] = face * ~collar
        out["hair"] = 0.9 * np.clip((650 - x) / 30, 0, 1) * np.clip((520 - y) / 25, 0, 1) * np.clip((y - 340) / 40, 0, 1)
        out["head"] = out["head"] * (1 - out["hair"])
        out["root"] = np.clip((y - 1180) / 60, 0, 1)
    return out


def sway(t, pose, back=0.0, power=1.0, cycles=1.0, lift=0.0):
    w = lambda lag: power * wave(t, cycles, lag)
    pose("hair", rot=-back + 5 * w(0.2))
    pose("coat_r1", rot=-back - lift + 1.2 * w(0.1))
    pose("coat_r2", rot=-back * 0.7 - lift * 0.7 + 2.6 * w(0.28))
    pose("coat_m", rot=-back * 0.6 + 1.4 * w(0.2))
    pose("coat_l1", rot=-back * 0.5 + lift + 1.2 * w(0.16))
    pose("coat_l2", rot=-back * 0.6 + lift * 0.7 + 2.4 * w(0.34))


def idle(t, pose):
    """Стойка, 3 с по кругу: тяжёлое дыхание, шар качается на цепи."""
    t /= 3.0
    breath = 0.5 - 0.5 * math.cos(2 * math.pi * t)
    late = 0.5 - 0.5 * math.cos(2 * math.pi * (t - 0.1))
    pose("root", move=(7 * wave(t, 1, 0.2), -8 + 7 * breath))
    pose("spine", rot=0.7 * wave(t, 1, 0.15))
    pose("chest", rot=-0.8 * wave(t, 1, 0.1), move=(0, 7 * breath), scale=(1 + 0.018 * breath, 1 + 0.01 * breath))
    pose("head", rot=1.4 * wave(t, 1, 0.3), move=(0, 2 * late))
    pose("shoulder_r", rot=-2.4 * late, move=(0, 5 * breath))
    pose("fore_r", rot=1.8 * wave(t, 1, 0.35))
    pose("hand_r", rot=1.8 * wave(t, 1, 0.45))
    pose("shoulder_l", rot=2.4 * late, move=(0, 5 * breath))
    pose("fore_l", rot=2.0 * wave(t, 1, 0.35))
    pose("hand_l", rot=2.0 * wave(t, 1, 0.45))
    sway(t, pose)
    return {"show": ["blink"] if 0.60 < t < 0.65 else [], "swing": (-90 + 7 * wave(t, 1, 0.3), LEN)}


def attack(t, pose):
    """Цепной кистень, 1.4 с: отвёл назад, шар описал дугу сверху и на 0.62 рухнул на врага."""
    K = lambda *p: keys(t, *p)
    wind = K((0, 0), (0.30, 1, "out"), (0.40, 1), (0.62, 0, "in"))
    blow = K((0.40, 0), (0.62, 1, "in"), (0.86, 1), (1.32, 0))
    thud = K((0.62, 0), (0.67, 1, "out"), (0.82, -0.3), (0.98, 0))
    pose("root", move=(-90 * wind + 130 * blow, -4 - 40 * wind - 110 * blow - 20 * thud))
    pose("spine", rot=8 * wind - 10 * blow)
    pose("chest", rot=10 * wind - 13 * blow - 3 * thud)
    pose("head", rot=-11 * wind + 15 * blow - 5 * thud)
    pose("shoulder_r", rot=-44 * wind + 84 * blow, move=(-20 * wind + 40 * blow, 0))
    pose("fore_r", rot=-10 * wind + 10 * blow + 26 * math.sin(math.pi * min(blow, 1.0)))
    pose("hand_r", rot=-30 * wind + 6 * blow)
    pose("shoulder_l", rot=20 * wind - 34 * blow)
    pose("fore_l", rot=16 * wind - 8 * blow)
    sway(t, pose, -8 * wind + 18 * blow, 1.2, 1 / 1.4)
    theta = K((0, -90), (0.30, -128, "out"), (0.40, -142), (0.62, -398, "in"), (0.90, -412, "out"), (1.30, -450))
    return {"foot_l": (190 * blow, 60 * K((0.42, 0), (0.52, 1), (0.61, 0, "in")), 0), "foot_r": (-60 * blow, 0, -8 * blow),
            "show": ["grit"] if 0.08 < t < 0.42 else ["roar"] if 0.42 <= t < 0.92 else [],
            "swing": (theta, LEN + 20 * wind), "trail": {"ball": K((0.38, 0), (0.46, 1), (0.64, 1), (0.74, 0))}}


def skill(t, pose):
    """Вытянуть силы, 1.5 с: протянул левую руку к врагу и на 0.62 рванул кулак к себе — выпрямился, вдохнул."""
    K = lambda *p: keys(t, *p)
    reach = K((0, 0), (0.30, 1, "out"), (0.54, 1.02), (0.68, 0, "in"))
    pull = K((0.54, 0), (0.70, 1, "in"), (0.98, 1), (1.42, 0))
    swell = K((0.70, 0), (0.92, 1, "out"), (1.10, 1), (1.42, 0))
    shake = math.sin(2 * math.pi * 12 * t) * K((0.30, 0), (0.40, 1), (0.54, 1), (0.60, 0))
    pose("root", move=(70 * reach - 80 * pull, -4 - 50 * reach - 40 * pull + 34 * swell))
    pose("spine", rot=-6 * reach + 6 * pull)
    pose("chest", rot=-9 * reach + 9 * pull, scale=(1 + 0.05 * swell, 1 + 0.03 * swell))
    pose("head", rot=10 * reach - 6 * pull + 8 * swell)
    pose("shoulder_l", rot=84 * reach - 26 * pull + shake)
    pose("fore_l", rot=10 * reach + 118 * pull + 1.5 * shake)
    pose("hand_l", rot=8 * pull)
    pose("shoulder_r", rot=-22 * reach - 10 * pull)
    pose("fore_r", rot=8 * reach + 14 * swell)
    pose("hand_r", rot=0)
    sway(t, pose, 10 * reach - 12 * pull, 1.2, 1 / 1.5, 7 * swell)
    x = {"foot_l": (110 * max(reach, pull * 0.6), 0, 0), "swing": (-90 - 16 * reach + 22 * pull - 10 * swell, LEN),
         "show": ["roar"] if 0.54 < t < 0.90 else ["grit"] if 0.16 < t <= 0.54 else ["blink"] if 0.90 <= t < 1.15 else []}
    return x


def ult(t, pose):
    """Грозовые оковы, 2.3 с: раскрутил шар над головой, на 1.20 обрушил в палубу перед собой, рёв."""
    K = lambda *p: keys(t, *p)
    lift = K((0, 0), (0.30, 1, "out"), (1.02, 1), (1.20, 0, "in"))
    slam = K((1.02, 0), (1.20, 1, "in"), (1.66, 1), (2.22, 0))
    thud = K((1.20, 0), (1.25, 1, "out"), (1.42, -0.3), (1.60, 0))
    turn = K((0.18, 0), (1.02, 1, "lin"))
    circle = 2 * math.pi * 3 * turn
    roar = K((1.24, 0), (1.36, 1), (1.72, 1), (2.0, 0))
    shake = math.sin(2 * math.pi * 11 * t) * roar
    pose("root", move=(-40 * lift + 90 * slam + 14 * lift * math.cos(circle), -4 - 40 * lift - 210 * slam - 20 * thud))
    pose("spine", rot=5 * lift - 11 * slam)
    pose("chest", rot=6 * lift - 14 * slam + 5 * roar)
    pose("head", rot=-2 * lift + 17 * slam + 4 * roar + shake)
    # Рука поднята вперёд-вверх (не за голову), кисть ведёт круги.
    pose("shoulder_r", rot=82 * lift + 60 * slam + 5 * lift * math.sin(circle), move=(26 * lift + 30 * slam, 0))
    pose("fore_r", rot=62 * lift + 6 * slam + 8 * lift * math.cos(circle))
    pose("hand_r", rot=20 * lift)
    pose("shoulder_l", rot=-16 * lift - 30 * slam)
    pose("fore_l", rot=34 * lift - 10 * slam)
    sway(t, pose, 6 * lift + 10 * slam, 1.6, 1.5, 8 * thud + 5 * lift)
    # Круг над головой виден сбоку: угол бежит, шар идёт по сплющенному овалу.
    around = math.degrees(math.atan2(0.42 * math.sin(circle) + 0.30, math.cos(circle)))
    reach = LEN * math.hypot(math.cos(circle), 0.42 * math.sin(circle) + 0.30)
    if t < 0.18:
        theta, length = -90 + 40 * t / 0.18, LEN
    elif t < 0.34:
        k = (t - 0.18) / 0.16
        theta, length = -50 + (around + 50) * k * k * (3 - 2 * k), LEN + (reach - LEN) * k
    elif t < 1.02:
        theta, length = around, reach
    else:
        start = math.degrees(math.atan2(0.30, 1.0))
        theta, length = K((1.02, start), (1.10, start + 40), (1.20, -66, "in"), (1.70, -74), (2.25, -90)), LEN
    behind = 0.30 < t < 1.02 and math.sin(circle) > 0.25
    x = {"foot_l": (200 * slam, 0, 0), "foot_r": (-80 * slam, 0, -10 * slam), "swing": (theta, length),
         "show": ["grit"] if 0.10 < t < 1.04 else ["roar"] if t < 1.85 and t >= 1.04 else [],
         "trail": {"ball": K((0.24, 0), (0.40, 1), (1.20, 1), (1.32, 0))}}
    if behind:
        x["z"], x["chain_z"] = {"ball": -0.3}, -0.35
    return x


def hit(t, pose):
    """Попадание, 0.9 с: тяжёлого почти не сдвинуть — корпус качнуло, шар мотнуло."""
    K = lambda *p: keys(t, *p)
    k = K((0, 0), (0.07, 1, "out"), (0.22, 0.9), (0.44, 0.4), (0.80, 0))
    lag = K((0.02, 0), (0.13, 1, "out"), (0.32, -0.4), (0.50, 0.2), (0.68, 0))
    pose("root", rot=4 * k, move=(-110 * k, -4 - 50 * K((0.05, 0), (0.24, 1, "in"), (0.44, 0.6), (0.80, 0))))
    pose("spine", rot=8 * k)
    pose("chest", rot=K((0, 0), (0.09, 12, "out"), (0.28, -6), (0.46, -6), (0.80, 0)))
    pose("head", rot=K((0, 0), (0.08, -18, "out"), (0.22, 10), (0.40, 3), (0.75, 0)), move=(10 * lag, -6 * k))
    pose("shoulder_r", rot=22 * lag + 8 * k)
    pose("fore_r", rot=20 * lag + 10 * k)
    pose("hand_r", rot=8 * lag)
    pose("shoulder_l", rot=26 * lag + 10 * k)
    pose("fore_l", rot=24 * lag + 12 * k)
    sway(t, pose, -20 * lag, 1 + k, 1 / 0.9)
    return {"show": ["grit"] if t < 0.70 else [], "swing": (-90 + 46 * lag, LEN),
            "foot_r": (K((0, 0), (0.05, 0), (0.24, -160, "out"), (0.56, -160), (0.82, 0)),
                       K((0.05, 0), (0.14, 34), (0.24, 0, "in"), (0.56, 0), (0.69, 30), (0.82, 0)), 0)}


def death(t, pose):
    """Поражение, 2.0 с: пошатнулся, шар рухнул, тяжело осел на колено, опёрся на рукоять."""
    K = lambda *p: keys(t, *p)
    hurt = K((0, 0), (0.14, 1, "out"), (0.48, 0.8), (0.82, 0, "in"))
    sink = K((0.42, 0), (0.88, 1, "in"), (0.98, 0.96, "out"), (1.10, 1))
    slump = K((0.80, 0), (1.26, 0.85, "out"), (1.8, 1))
    thud = K((0.86, 0), (0.93, 1, "out"), (1.10, -0.25), (1.26, 0))
    pose("root", move=(-90 * hurt + 40 * sink, -4 - 500 * sink))
    pose("spine", rot=8 * hurt - 10 * slump - 3 * thud)
    pose("chest", rot=9 * hurt - 15 * slump - 4 * thud)
    pose("head", rot=-12 * hurt - 16 * slump - 6 * thud, move=(4 * slump, -6 * slump))
    pose("shoulder_r", rot=16 * hurt + 40 * slump)
    pose("fore_r", rot=14 * hurt + 14 * slump)
    pose("hand_r", rot=-8 * slump)
    pose("shoulder_l", rot=24 * hurt + 16 * slump)
    pose("fore_l", rot=20 * hurt + 14 * slump)
    pose("hand_l", rot=-10 * slump)
    sway(t, pose, -10 * hurt, 1 - 0.9 * slump, 0.8, 7 * sink + 6 * thud)
    return {"show": ["grit"] if t < 1.10 else ["blink"], "swing": (K((0, -90), (0.16, -66, "out"), (0.60, -100), (0.95, -62), (1.4, -40)), LEN),
            "foot_r": (-250 * sink, -60 * sink, -52 * sink), "foot_l": (210 * sink, 0, 0)}


def victory(t, pose):
    """Победа, 2 с по кругу: перекинул шар, медленно крутит его сбоку, хмуро кивает."""
    t /= 2.0
    breath = 0.5 - 0.5 * math.cos(2 * math.pi * t)
    pose("root", move=(6 * wave(t, 1, 0.2), -8 + 7 * breath))
    pose("spine", rot=1.5)
    pose("chest", rot=2, move=(0, 7 * breath), scale=(1.01 + 0.016 * breath, 1))
    pose("head", rot=2 - 4 * breath)
    pose("shoulder_r", rot=48 + 3 * wave(t, 1, 0.1))
    pose("fore_r", rot=44 + 4 * wave(t, 1, 0.2))
    pose("hand_r", rot=4)
    pose("shoulder_l", rot=-4 + 2 * breath)
    pose("fore_l", rot=6)
    sway(t, pose, 3, 1.5, 2)
    return {"swing": (-90 - 360 * t, LEN - 40), "show": [], "trail": {"ball": 0.45}}


CLIPS = {"idle": (3.0, 2, idle), "attack": (1.4, 1, attack), "skill": (1.5, 1, skill), "ult": (2.3, 1, ult),
         "hit": (0.9, 1, hit), "death": (2.0, 2, death), "victory": (2.0, 2, victory)}
