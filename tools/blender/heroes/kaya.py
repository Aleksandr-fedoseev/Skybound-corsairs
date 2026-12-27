"""Кая: два пистоля. В стойке левый поднят стволом вверх, правый — вниз у бедра (образец пользователя, №48)."""
import math

import numpy as np

from moves import keys, wave

VIEW = (-640, 60, 2140, 2520)
HEEL = (510, 2380)
AXIS = (720, 2380)
BEND = (1, 1)

GRIP_R, MUZZLE_R = (443, 1448), (406, 1813)
GRIP_L, MUZZLE_L = (985, 1425), (1168, 1743)
BONES = {
    "root": ((720, 1400), (720, 1290), None),
    "spine": ((720, 1290), (720, 1130), "root"),
    "chest": ((720, 1130), (715, 870), "spine"),
    "head": ((705, 830), (690, 480), "chest"),
    "hair_l": ((560, 700), (490, 740), "head"),
    "hair_r": ((840, 640), (860, 760), "head"),
    "shoulder_r": ((565, 920), (490, 1180), "chest"),
    "fore_r": ((490, 1180), (445, 1370), "shoulder_r"),
    "hand_r": ((445, 1370), (440, 1500), "fore_r"),
    "gun_r": (GRIP_R, MUZZLE_R, "hand_r"),
    "shoulder_l": ((855, 920), (895, 1160), "chest"),
    "fore_l": ((895, 1160), (965, 1340), "shoulder_l"),
    "hand_l": ((965, 1340), (1005, 1460), "fore_l"),
    "gun_l": (GRIP_L, MUZZLE_L, "hand_l"),
    "sash": ((705, 1330), (695, 1480), "root"),
    "thigh_r": ((610, 1450), (560, 1810), None),
    "shin_r": ((560, 1810), (500, 2190), None),
    "foot_r": ((500, 2190), (510, 2370), None),
    "thigh_l": ((830, 1450), (840, 1810), None),
    "shin_l": ((840, 1810), (840, 2180), None),
    "foot_l": ((840, 2180), (1010, 2300), None),
}
# Пистоль нарисован лёжа, стволом вправо: рукоять и дуло → их места в руке.
GUN = ((250, 1390), (1417, 1250))
PIECES = [
    ("gun_l", 0.05, ["gun_l"], {"image": "pistol", "from": GUN, "to": (GRIP_L, MUZZLE_L)}),
    ("arm_l", 0.1, ["shoulder_l", "fore_l", "hand_l"]),
    ("hips", 0.11, ["root"]),
    ("leg_l", 0.12, ["thigh_l", "shin_l", "foot_l"]),
    ("leg_r", 0.14, ["thigh_r", "shin_r", "foot_r"]),
    ("torso", 0.2, ["root", "spine", "chest", "head", "hair_l", "hair_r", "sash"]),
    ("blink", 0.25, ["head"]),
    ("roar", 0.25, ["head"]),
    ("grit", 0.25, ["head"]),
    ("gun_r", 0.6, ["gun_r"], {"image": "pistol", "from": GUN, "to": (GRIP_R, MUZZLE_R)}),
    ("arm_r", 0.7, ["shoulder_r", "fore_r", "hand_r"]),
]
DEFAULT = ("gun_l", "arm_l", "hips", "leg_l", "leg_r", "torso", "gun_r", "arm_r")
TRAILS = {}
TRACK = {"muzzle_r": ("gun_r", MUZZLE_R), "muzzle_l": ("gun_l", MUZZLE_L)}
SHOTS = {"attack": [(0.33, "muzzle_r")], "skill": [(0.45, "muzzle_r"), (0.45, "muzzle_l")],
         "ult": [(0.74 + 0.16 * i, "muzzle_r" if i % 2 == 0 else "muzzle_l") for i in range(8)]}

# Стойка: левая рука согнута, пистоль стволом вверх у плеча.
REST_L = (16, 128, -4)


def tune(pts, bones):
    x, y = pts[:, 0], pts[:, 1]
    out = {}
    if "head" in bones:
        out["head"] = np.clip((845 - y) / 35, 0, 1) * ((x > 590) | (y < 790)) * (x < 900)
        out["hair_l"] = 0.8 * np.clip((570 - x) / 70, 0, 1) * np.clip((830 - y) / 40, 0, 1) * np.clip((y - 520) / 80, 0, 1)
        out["hair_r"] = 0.7 * np.clip((x - 825) / 35, 0, 1) * np.clip((790 - y) / 30, 0, 1) * np.clip((y - 600) / 50, 0, 1)
        out["sash"] = 0.85 * np.clip((y - 1370) / 90, 0, 1) * np.clip(1 - np.abs(x - 690) / 70, 0, 1)
        out["root"] = np.clip((y - 1240) / 60, 0, 1)
    return out


def sway(t, pose, back=0.0, power=1.0, cycles=1.0):
    w = lambda lag: power * wave(t, cycles, lag)
    pose("hair_l", rot=-back * 0.7 + 6 * w(0.2))
    pose("hair_r", rot=-back * 0.5 + 5 * w(0.35))
    pose("sash", rot=-back * 0.8 + 5 * w(0.25))


def left(pose, k, rot=(0, 0, 0), move=(0, 0)):
    """Левая рука: `k` — доля позы стойки, `rot` — прибавка к плечу, локтю, кисти."""
    for bone, rest, add in zip(("shoulder_l", "fore_l", "hand_l"), REST_L, rot):
        pose(bone, rot=k * rest + add, move=move if bone == "shoulder_l" else (0, 0))


def idle(t, pose):
    """Стойка, 3 с по кругу: дышит, покачивает поднятым пистолем, переносит вес."""
    t /= 3.0
    breath = 0.5 - 0.5 * math.cos(2 * math.pi * t)
    late = 0.5 - 0.5 * math.cos(2 * math.pi * (t - 0.1))
    pose("root", move=(9 * wave(t, 1, 0.2), -8 + 7 * breath))
    pose("spine", rot=0.9 * wave(t, 1, 0.15))
    pose("chest", rot=-1.0 * wave(t, 1, 0.1), move=(0, 6 * breath), scale=(1 + 0.014 * breath, 1 + 0.01 * breath))
    pose("head", rot=1.8 * wave(t, 1, 0.3), move=(0, 2 * late))
    pose("shoulder_r", rot=-2.4 * late, move=(0, 4 * breath))
    pose("fore_r", rot=2.2 * wave(t, 1, 0.35))
    pose("hand_r", rot=2.6 * wave(t, 1, 0.45))
    left(pose, 1, (1.6 * late, 2.4 * wave(t, 1, 0.3), 3.4 * wave(t, 1, 0.42)), (0, 4 * breath))
    sway(t, pose)
    return {"show": ["blink"] if 0.60 < t < 0.65 else []}


def attack(t, pose):
    """Мушкет, 1.0 с: вскинула правый пистоль, выстрел на 0.33, отдача вверх, плавно опустила."""
    K = lambda *p: keys(t, *p)
    dip = K((0, 0), (0.12, 1, "out"), (0.24, 0.25))
    dip *= K((0.30, 1), (0.6, 0))
    aim = K((0.06, 0), (0.24, 1, "out"), (0.62, 1), (0.95, 0))
    kick = K((0.33, 0), (0.37, 1, "out"), (0.62, 0))
    pose("root", move=(-30 * dip + 40 * aim - 70 * kick, -4 - 46 * dip - 26 * aim - 12 * kick))
    pose("spine", rot=3 * dip - 4 * aim + 7 * kick)
    pose("chest", rot=3 * dip - 6 * aim + 9 * kick)
    pose("head", rot=-3 * dip + 5 * aim - 8 * kick)
    pose("shoulder_r", rot=-16 * dip + 104 * aim + 6 * kick, move=(34 * aim - 26 * kick, 0))
    pose("fore_r", rot=34 * dip + 2 * aim + 11 * kick)
    pose("hand_r", rot=13 * kick)
    left(pose, 1, (-18 * aim - 8 * kick, 6 * aim + 10 * kick, -10 * kick))
    sway(t, pose, 10 * aim - 22 * kick)
    return {"show": ["grit"] if 0.30 < t < 0.46 else [], "foot_l": (70 * aim, 0, 0), "foot_r": (-60 * aim, 0, 0)}


def skill(t, pose):
    """Картечь, 1.3 с: оба пистоля вперёд, присела, двойной залп на 0.45 — отбросило назад, проехала."""
    K = lambda *p: keys(t, *p)
    wind = K((0, 0), (0.18, 1, "out"), (0.34, 0))
    aim = K((0.12, 0), (0.34, 1, "out"), (0.84, 1), (1.22, 0))
    kick = K((0.45, 0), (0.50, 1, "out"), (0.88, 0))
    slide = K((0.45, 0), (0.70, 1, "out"), (0.92, 1), (1.24, 0))
    pose("root", move=(-40 * wind + 60 * aim - 60 * kick - 170 * slide, -4 - 60 * wind - 110 * aim - 30 * kick))
    pose("spine", rot=5 * wind - 8 * aim + 12 * kick)
    pose("chest", rot=6 * wind - 9 * aim + 14 * kick)
    pose("head", rot=-7 * wind + 12 * aim - 15 * kick)
    pose("shoulder_r", rot=-20 * wind + 108 * aim + 12 * kick, move=(34 * aim - 30 * kick, 0))
    pose("fore_r", rot=40 * wind + 4 * aim + 14 * kick)
    pose("hand_r", rot=16 * kick)
    left(pose, 1 - aim, (78 * aim + 13 * kick, 8 * aim + 14 * kick, -2 * aim + 15 * kick))
    sway(t, pose, 16 * aim - 34 * kick)
    return {"show": ["roar"] if 0.34 < t < 0.90 else ["grit"] if 0.08 < t < 1.05 else [],
            "foot_l": (120 * aim - 170 * slide, 0, 10 * kick), "foot_r": (-110 * aim - 170 * slide, 0, -8 * aim)}


def ult(t, pose):
    """Свинцовый ливень, 2.4 с: крутанула пистоли, с 0.74 палит с двух рук по очереди, сдула дым."""
    K = lambda *p: keys(t, *p)
    spin = K((0.05, 0), (0.50, 1, "lin"))
    aim = K((0.40, 0), (0.66, 1, "out"), (2.02, 1), (2.36, 0))
    low = K((0, 0), (0.25, 0.4), (0.62, 1), (2.0, 1), (2.36, 0))

    def recoil(n):  # отдача своей руки после каждого её выстрела
        return max([K((s, 0), (s + 0.035, 1, "out"), (s + 0.22, 0)) for s, m in SHOTS["ult"] if m == n] + [0.0])

    r, l = recoil("muzzle_r"), recoil("muzzle_l")
    jolt = max(r, l)
    pose("root", move=(50 * low - 34 * jolt, -4 - 105 * low + 8 * jolt))
    pose("spine", rot=-6 * low + 3 * jolt)
    pose("chest", rot=-8 * low + 7 * r - 1 * l)
    pose("head", rot=11 * low - 5 * jolt)
    twirl = spin % 1.0  # полный круг — та же поза
    pose("shoulder_r", rot=40 * math.sin(math.pi * spin) + 104 * aim + 8 * r, move=(34 * aim - 30 * r, 0))
    pose("fore_r", rot=54 * math.sin(math.pi * spin) + 4 * aim + 13 * r)
    pose("hand_r", rot=14 * r)
    pose("gun_r", rot=720 * twirl)
    left(pose, 1 - aim, (80 * aim + 8 * l, 4 * aim + 13 * l, 14 * l), (-24 * l, 0))
    pose("gun_l", rot=-720 * twirl)
    sway(t, pose, 14 * low - 18 * jolt, 1.4, 1.5)
    return {"show": ["blink"] if 2.1 < t < 2.3 else ["roar"] if 0.66 < t < 1.98 else [],
            "foot_l": (150 * low, 0, 0), "foot_r": (-140 * low, 0, -8 * low)}


def hit(t, pose):
    """Попадание, 0.9 с: согнуло и отбросило, руки мотнуло, шаг назад, вскинулась обратно."""
    K = lambda *p: keys(t, *p)
    k = K((0, 0), (0.07, 1, "out"), (0.20, 0.9), (0.42, 0.45), (0.78, 0))
    lag = K((0.02, 0), (0.12, 1, "out"), (0.30, -0.4), (0.46, 0.22), (0.62, 0))
    pose("root", rot=5 * k, move=(-150 * k, -4 - 60 * K((0.05, 0), (0.24, 1, "in"), (0.42, 0.6), (0.80, 0))))
    pose("spine", rot=11 * k)
    pose("chest", rot=K((0, 0), (0.09, 14, "out"), (0.28, -8), (0.46, -8), (0.80, 0)))
    pose("head", rot=K((0, 0), (0.08, -20, "out"), (0.22, 12), (0.40, 3), (0.75, 0)), move=(12 * lag, -6 * k))
    pose("shoulder_r", rot=30 * lag + 16 * k)
    pose("fore_r", rot=30 * lag + 14 * k)
    pose("hand_r", rot=24 * lag)
    left(pose, 1, (26 * lag, -34 * k - 18 * lag, -20 * lag))
    sway(t, pose, -26 * lag, 1 + k)
    return {"show": ["grit"] if t < 0.72 else [],
            "foot_r": (K((0, 0), (0.05, 0), (0.22, -190, "out"), (0.56, -190), (0.82, 0)),
                       K((0.05, 0), (0.13, 40), (0.22, 0, "in"), (0.56, 0), (0.69, 36), (0.82, 0)), 0)}


def death(t, pose):
    """Поражение, 1.8 с: отшатнулась, выронила пистоли, осела на колено и уронила голову."""
    K = lambda *p: keys(t, *p)
    hurt = K((0, 0), (0.12, 1, "out"), (0.42, 0.8), (0.70, 0, "in"))
    sink = K((0.34, 0), (0.74, 1, "in"), (0.84, 0.955, "out"), (0.96, 1))
    slump = K((0.66, 0), (1.10, 0.85, "out"), (1.6, 1))
    thud = K((0.72, 0), (0.79, 1, "out"), (0.96, -0.25), (1.12, 0))
    pose("root", move=(-110 * hurt + 30 * sink, -4 - 440 * sink))
    pose("spine", rot=10 * hurt - 10 * slump - 3 * thud)
    pose("chest", rot=12 * hurt - 16 * slump - 4 * thud)
    pose("head", rot=-16 * hurt - 18 * slump - 7 * thud, move=(4 * slump, -6 * slump))
    pose("shoulder_r", rot=30 * hurt + 28 * slump + 5 * thud)
    pose("fore_r", rot=26 * hurt + 8 * slump + 8 * thud)
    pose("hand_r", rot=8 * slump)
    left(pose, K((0.10, 1), (0.46, 0.15, "in"), (0.8, 0)), (34 * hurt + 14 * slump, 12 * slump, -16 * slump))
    sway(t, pose, -18 * hurt - 6 * thud, 1 - 0.9 * slump, 0.8)
    x = {"show": ["grit"],
         "foot_r": (-230 * sink, -60 * sink, -52 * sink), "foot_l": (190 * sink, 0, 0), "loose": {}}
    for bone, grip, spot, deg, at in (("gun_r", GRIP_R, (330, 2370), -110, 0.42), ("gun_l", GRIP_L, (1330, 2330), 70, 0.40)):
        k = keys(t, (at, 0), (at + 0.32, 1, "in"), (at + 0.40, 0.95, "out"), (at + 0.48, 1, "in"))
        if t >= at:
            x["loose"][bone] = (grip, spot, deg, k)
    return x


def victory(t, pose):
    """Победа, 2 с по кругу: подбоченилась, крутит пистоль на пальце, смеётся."""
    t /= 2.0
    bob = 0.5 - 0.5 * math.cos(4 * math.pi * t)
    pose("root", move=(8 * wave(t, 1, 0.2), -10 + 9 * bob))
    pose("spine", rot=2 + 1.2 * wave(t, 1, 0.15))
    pose("chest", rot=3, move=(0, 5 * bob), scale=(1 + 0.012 * bob, 1))
    pose("head", rot=4 + 3 * wave(t, 1, 0.3))
    pose("shoulder_r", rot=22 + 3 * wave(t, 2, 0.1), move=(0, 5 * bob))
    pose("fore_r", rot=74 + 4 * wave(t, 2, 0.2))
    pose("hand_r", rot=6)
    pose("gun_r", rot=-720 * t)
    left(pose, 1, (2 * bob, 4 * wave(t, 1, 0.1), 4 * wave(t, 1, 0.2)))
    sway(t, pose, 5, 1.6, 2)
    return {"show": ["roar"] if 0.10 < t < 0.60 else []}


CLIPS = {"idle": (3.0, 2, idle), "attack": (1.0, 1, attack), "skill": (1.3, 1, skill), "ult": (2.4, 1, ult),
         "hit": (0.9, 1, hit), "death": (1.8, 2, death), "victory": (2.0, 2, victory)}
