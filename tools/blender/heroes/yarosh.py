"""Ярош: меч из лопасти винта в двух руках. В стойке клинок лежит на плече."""
import math

import numpy as np

from moves import keys, wave

VIEW = (-1300, -1060, 2750, 2940)
HEEL = (290, 2630)
AXIS = (650, 2630)
SWIRL = (650, 1060, 1500, 0.24)
SWIRL_COLOR = (1.0, 0.62, 0.30)
BEND = (1, 1)

GRIP, TIP = (235, 1490), (235, 2800)
SECOND = (235, 1322)   # место второй руки: ближе к концу рукояти
PALM_L = (995, 1490)
BONES = {
    "root": ((670, 1290), (670, 1180), None),
    "spine": ((670, 1180), (660, 980), "root"),
    "chest": ((660, 980), (635, 680), "spine"),
    "head": ((620, 570), (610, 260), "chest"),
    "shoulder_r": ((370, 680), (190, 1040), "chest"),
    "fore_r": ((190, 1040), (215, 1370), "shoulder_r"),
    "hand_r": ((215, 1370), (250, 1540), "fore_r"),
    "sword": (GRIP, TIP, "hand_r"),
    "shoulder_l": ((855, 730), (930, 1060), "chest"),
    "fore_l": ((930, 1060), (985, 1360), "shoulder_l"),
    "hand_l": ((985, 1360), (1000, 1520), "fore_l"),
    "sash_r": ((420, 1330), (310, 1740), "root"),
    "sash_l": ((890, 1420), (970, 1800), "root"),
    "thigh_r": ((520, 1440), (420, 2000), None),
    "shin_r": ((420, 2000), (315, 2380), None),
    "foot_r": ((315, 2380), (285, 2600), None),
    "thigh_l": ((790, 1440), (750, 2000), None),
    "shin_l": ((750, 2000), (755, 2350), None),
    "foot_l": ((755, 2350), (910, 2520), None),
}
PIECES = [
    ("arm_l", 0.1, ["shoulder_l", "fore_l", "hand_l"]),
    ("hips", 0.11, ["root"]),
    ("leg_l", 0.12, ["thigh_l", "shin_l", "foot_l"]),
    ("leg_r", 0.14, ["thigh_r", "shin_r", "foot_r"]),
    ("torso", 0.2, ["root", "spine", "chest", "head"]),
    ("sash", 0.22, ["root", "sash_r", "sash_l"]),
    ("blink", 0.25, ["head"]),
    ("roar", 0.25, ["head"]),
    ("grit", 0.25, ["head"]),
    ("sword", 0.6, ["sword"], {"image": "weapon", "from": ((758, 1960), (758, 110)), "to": (GRIP, TIP)}),
    ("fore_l", 0.65, ["shoulder_l", "fore_l", "hand_l"]),
    ("arm_r", 0.7, ["shoulder_r", "fore_r", "hand_r"]),
    ("back", 0.9, ["spine"], {"from": ((430, 2215), (430, 680)), "to": ((650, 2545), (650, 260))}),
]
DEFAULT = ("arm_l", "hips", "leg_l", "leg_r", "torso", "sash", "sword", "arm_r")
ARMS = {"l": ("shoulder_l", "fore_l", PALM_L)}
FIRE = (1.0, 0.58, 0.22, 0.9)
TRAILS = {"sword": ("sword", (235, 1750), TIP, FIRE)}
TRACK = {"tip": ("sword", TIP)}

# Клинок на плече: плечо, локоть, кисть. Меч лежит вверх-назад под углом ~125°.
REST = (8, 124, 83)


def tune(pts, bones):
    x, y = pts[:, 0], pts[:, 1]
    out = {}
    if "head" in bones:
        out["head"] = np.clip((575 - y) / 30, 0, 1) * (x > 460) * (x < 760) * ~((y > 500) & ((x < 505) | (x > 700)))
        out["root"] = np.clip((y - 1160) / 50, 0, 1)
    if "sash_r" in bones:
        low = np.clip((y - 1330) / 160, 0, 1)
        out["sash_r"] = low * (x < 660)
        out["sash_l"] = low * (x >= 660)
        out["root"] = 1 - low
    return out


def sway(t, pose, back=0.0, power=1.0, cycles=1.0):
    w = lambda lag: power * wave(t, cycles, lag)
    pose("sash_r", rot=-back + 2.6 * w(0.15))
    pose("sash_l", rot=-back * 0.8 + 3.2 * w(0.3))


def sword_arm(pose, k, add=(0, 0, 0), move=(0, 0)):
    for bone, rest, plus in zip(("shoulder_r", "fore_r", "hand_r"), REST, add):
        pose(bone, rot=k * rest + plus, move=move if bone == "shoulder_r" else (0, 0))


def idle(t, pose):
    """Стойка, 3 с по кругу: лопасть на плече, хищно покачивается."""
    t /= 3.0
    breath = 0.5 - 0.5 * math.cos(2 * math.pi * t)
    late = 0.5 - 0.5 * math.cos(2 * math.pi * (t - 0.1))
    pose("root", move=(10 * wave(t, 1, 0.2), -10 + 9 * breath))
    pose("spine", rot=1.0 * wave(t, 1, 0.15))
    pose("chest", rot=-1.1 * wave(t, 1, 0.1), move=(0, 7 * breath), scale=(1 + 0.018 * breath, 1 + 0.012 * breath))
    pose("head", rot=2.0 * wave(t, 1, 0.3), move=(0, 3 * late))
    sword_arm(pose, 1, (-1.8 * late, 1.6 * wave(t, 1, 0.3), 2.0 * wave(t, 1, 0.42)), (0, 5 * breath))
    pose("shoulder_l", rot=2.4 * late, move=(0, 5 * breath))
    pose("fore_l", rot=2.6 * wave(t, 1, 0.35))
    pose("hand_l", rot=2.4 * wave(t, 1, 0.45))
    sway(t, pose)
    return {"show": ["blink"] if 0.60 < t < 0.65 else []}


def attack(t, pose):
    """Рубка лопастью, 1.4 с: вторая рука легла на рукоять, замах вверх, на 0.62 рубит сверху вниз."""
    K = lambda *p: keys(t, *p)
    wind = K((0, 0), (0.32, 1, "out"), (0.44, 1), (0.60, 0, "in"))
    chop = K((0.44, 0), (0.62, 1, "in"), (0.88, 1.02), (1.32, 0))
    thud = K((0.62, 0), (0.67, 1, "out"), (0.82, -0.3), (0.98, 0))
    pose("root", move=(-90 * wind + 170 * chop, -4 - 30 * wind - 180 * chop - 16 * thud))
    pose("spine", rot=8 * wind - 12 * chop)
    pose("chest", rot=9 * wind - 16 * chop - 3 * thud, scale=(1 + 0.03 * wind, 1))
    pose("head", rot=-10 * wind + 20 * chop - 4 * thud)
    # Кисти перед лицом, клинок отведён назад; затем обе руки идут вниз-вперёд.
    sword_arm(pose, K((0, 1), (0.32, 0, "out"), (0.90, 0), (1.34, 1)), (66 * wind + 62 * chop, 50 * wind + 20 * chop, 80 * wind + 2 * chop), (30 * wind + 40 * chop, 0))
    hold = K((0.08, 0), (0.28, 1), (0.96, 1), (1.22, 0))
    sway(t, pose, -10 * wind + 26 * chop, 1.4, 1 / 1.4)
    x = {"foot_l": (290 * chop, 80 * K((0.44, 0), (0.53, 1), (0.61, 0, "in")), 0), "foot_r": (-90 * chop, 0, -16 * chop),
         "grab": {"l": ("sword", SECOND, hold, -1)}, "trail": {"sword": K((0.44, 0), (0.52, 1), (0.64, 1), (0.74, 0))},
         "show": ["grit"] if 0.08 < t < 0.44 else ["roar"] if 0.44 <= t < 0.92 else []}
    if hold > 0.3:
        x["show"] = x["show"] + ["fore_l"]
    return x


def skill(t, pose):
    """Раскол неба, 1.6 с: присел, прыгнул с занесённой лопастью и на 0.80 обрушил её в палубу."""
    K = lambda *p: keys(t, *p)
    crouch = K((0, 0), (0.24, 1, "out"), (0.36, 0, "in"))
    air = K((0.30, 0), (0.56, 1, "out"), (0.64, 1), (0.80, 0, "in"))
    wind = K((0.10, 0), (0.44, 1, "out"), (0.66, 1), (0.80, 0, "in"))
    slam = K((0.66, 0), (0.80, 1, "in"), (1.14, 1), (1.52, 0))
    thud = K((0.80, 0), (0.85, 1, "out"), (1.00, -0.3), (1.16, 0))
    pose("root", move=(-50 * crouch + 60 * air + 150 * slam, -4 - 190 * crouch + 340 * air - 270 * slam - 20 * thud))
    pose("spine", rot=-6 * crouch + 9 * wind - 13 * slam)
    pose("chest", rot=-6 * crouch + 10 * wind - 17 * slam - 3 * thud)
    pose("head", rot=8 * crouch - 12 * wind + 21 * slam)
    sword_arm(pose, K((0, 1), (0.40, 0, "out"), (1.16, 0), (1.54, 1)), (68 * wind + 50 * slam, 50 * wind + 16 * slam, 80 * wind - 4 * slam), (30 * wind + 40 * slam, 0))
    hold = K((0.10, 0), (0.34, 1), (1.20, 1), (1.44, 0))
    sway(t, pose, -18 * air + 26 * slam, 1.6, 1.0)
    tuck = 320 * air
    x = {"foot_l": (90 * air + 280 * slam, tuck, 16 * air), "foot_r": (-60 * air - 110 * slam, tuck * 1.15, -34 * air - 18 * slam),
         "grab": {"l": ("sword", SECOND, hold, -1)}, "trail": {"sword": K((0.62, 0), (0.70, 1), (0.82, 1), (0.92, 0))},
         "show": ["grit"] if 0.06 < t < 0.40 else ["roar"] if 0.40 <= t < 1.20 else []}
    if hold > 0.3:
        x["show"] = x["show"] + ["fore_l"]
    return x


def ult(t, pose):
    """Мельница, 2.2 с: закрутился, с 0.45 четыре оборота с вытянутой лопастью, затормозил."""
    K = lambda *p: keys(t, *p)
    wind = K((0, 0), (0.32, 1, "out"), (0.46, 0, "in"))
    out = K((0.32, 0), (0.48, 1, "in"), (1.78, 1), (2.14, 0))
    phase = 1440 * K((0.40, 0), (0.60, 0.09, "in"), (1.68, 0.94, "lin"), (1.88, 1, "out"))
    turn = math.cos(math.radians(phase))
    turn = math.copysign(0.5 + 0.5 * abs(turn), turn)
    pose("root", move=(-60 * wind, -4 - 90 * wind - 90 * out))
    pose("spine", rot=9 * wind - 4 * out)
    pose("chest", rot=10 * wind - 4 * out)
    pose("head", rot=-14 * wind + 7 * out)
    # Лопасть вытянута вперёд на уровне груди.
    sword_arm(pose, K((0, 1), (0.40, 0, "in"), (1.80, 0), (2.16, 1)), (10 * wind + 74 * out, 30 * wind + 18 * out, 20 * wind + 6 * out), (40 * out, 0))
    hold = K((0.06, 0), (0.28, 1), (1.84, 1), (2.08, 0))
    sway(t, pose, 0, 3, 3)
    back = turn < 0
    x = {"foot_l": (80 * out, 0, 0), "foot_r": (-80 * out, 0, 0), "turn": turn,
         "swirl": (-phase + 30, K((0.44, 0), (0.56, 0.95), (1.74, 0.95), (1.92, 0))), "grab": {"l": ("sword", SECOND, hold, -1)},
         "show": ["grit"] if t < 0.42 else ["roar"] if t < 1.90 else []}
    if hold > 0.3:
        x["show"] = x["show"] + ["fore_l"]
    if back:
        x["hide"], x["show"] = DEFAULT, ["back"]
    return x


def hit(t, pose):
    """Попадание, 0.9 с: мотнуло назад, оскалился, клинок соскользнул с плеча и вернулся."""
    K = lambda *p: keys(t, *p)
    k = K((0, 0), (0.07, 1, "out"), (0.20, 0.9), (0.42, 0.45), (0.78, 0))
    lag = K((0.02, 0), (0.12, 1, "out"), (0.30, -0.4), (0.46, 0.22), (0.62, 0))
    pose("root", rot=4 * k, move=(-130 * k, -4 - 60 * K((0.05, 0), (0.24, 1, "in"), (0.42, 0.6), (0.80, 0))))
    pose("spine", rot=9 * k)
    pose("chest", rot=K((0, 0), (0.09, 13, "out"), (0.28, -7), (0.46, -7), (0.80, 0)))
    pose("head", rot=K((0, 0), (0.08, -20, "out"), (0.22, 12), (0.40, 3), (0.75, 0)), move=(12 * lag, -6 * k))
    sword_arm(pose, 1, (-6 * lag, 6 * lag - 4 * k, 10 * lag))
    pose("shoulder_l", rot=36 * lag + 10 * k)
    pose("fore_l", rot=26 * lag + 14 * k)
    pose("hand_l", rot=12 * lag)
    sway(t, pose, -30 * lag, 1 + k, 1 / 0.9)
    return {"show": ["grit"] if t < 0.72 else [],
            "foot_r": (K((0, 0), (0.05, 0), (0.22, -180, "out"), (0.56, -180), (0.82, 0)),
                       K((0.05, 0), (0.13, 40), (0.22, 0, "in"), (0.56, 0), (0.69, 36), (0.82, 0)), 0)}


def death(t, pose):
    """Поражение, 1.9 с: пошатнулся, лопасть рухнула на палубу, упал на колено, голова на грудь."""
    K = lambda *p: keys(t, *p)
    hurt = K((0, 0), (0.12, 1, "out"), (0.44, 0.8), (0.76, 0, "in"))
    sink = K((0.38, 0), (0.80, 1, "in"), (0.90, 0.955, "out"), (1.02, 1))
    slump = K((0.72, 0), (1.18, 0.85, "out"), (1.7, 1))
    thud = K((0.78, 0), (0.85, 1, "out"), (1.02, -0.25), (1.18, 0))
    pose("root", move=(-100 * hurt + 40 * sink, -4 - 550 * sink))
    pose("spine", rot=9 * hurt - 10 * slump - 3 * thud)
    pose("chest", rot=10 * hurt - 15 * slump - 4 * thud)
    pose("head", rot=-14 * hurt - 16 * slump - 6 * thud, move=(4 * slump, -6 * slump))
    sword_arm(pose, K((0.08, 1), (0.42, 0.1, "in"), (0.8, 0)), (20 * hurt + 28 * slump, 12 * hurt + 8 * slump, 0))
    pose("shoulder_l", rot=28 * hurt + 14 * slump)
    pose("fore_l", rot=20 * hurt + 12 * slump)
    pose("hand_l", rot=-10 * slump)
    sway(t, pose, -14 * hurt, 1 - 0.9 * slump, 0.8)
    x = {"show": ["grit"] if t < 1.1 else ["grit", "blink"],
         "foot_r": (-250 * sink, -60 * sink, -52 * sink), "foot_l": (260 * sink, 0, 0), "loose": {}}
    if t >= 0.34:
        k = keys(t, (0.34, 0), (0.72, 1, "in"), (0.80, 0.96, "out"), (0.90, 1, "in"))
        x["loose"]["sword"] = (GRIP, (1000, 2575), 88, k)
    return x


def victory(t, pose):
    """Победа, 2 с по кругу: вскинул лопасть к небу и орёт."""
    t /= 2.0
    bob = 0.5 - 0.5 * math.cos(4 * math.pi * t)
    pose("root", move=(10 * wave(t, 1, 0.2), -14 + 12 * bob))
    pose("spine", rot=2 + 1.2 * wave(t, 1, 0.15))
    pose("chest", rot=4, move=(0, 6 * bob), scale=(1.01 + 0.014 * bob, 1))
    pose("head", rot=7 + 3 * wave(t, 1, 0.3))
    sword_arm(pose, 0, (92 + 3 * bob, 42 + 4 * wave(t, 2, 0.1), 36))
    pose("shoulder_l", rot=20 + 4 * bob)
    pose("fore_l", rot=62 + 6 * wave(t, 2, 0.2))
    pose("hand_l", rot=8)
    sway(t, pose, 4, 1.8, 2)
    return {"show": ["roar"] if 0.06 < t < 0.66 else []}


CLIPS = {"idle": (3.0, 2, idle), "attack": (1.4, 1, attack), "skill": (1.6, 1, skill), "ult": (2.2, 1, ult),
         "hit": (0.9, 1, hit), "death": (1.9, 2, death), "victory": (2.0, 2, victory)}
