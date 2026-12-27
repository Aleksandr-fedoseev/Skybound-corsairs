"""Зара: гарпунное ружьё. В стойке — на плече, хват правой рукой."""
import math

import numpy as np

from moves import keys, wave

VIEW = (-640, -260, 2300, 2840)
HEEL = (450, 2560)
AXIS = (760, 2560)
BEND = (1, 1)

GRIP, TIP = (482, 1430), (805, 2415)
BONES = {
    "root": ((830, 1230), (830, 1130), None),
    "spine": ((830, 1130), (830, 960), "root"),
    "chest": ((830, 960), (810, 650), "spine"),
    "head": ((810, 560), (820, 260), "chest"),
    "tail1": ((730, 250), (560, 290), "head"),
    "tail2": ((560, 290), (420, 580), "tail1"),
    "braid": ((650, 400), (490, 680), "head"),
    "shoulder_r": ((590, 720), (510, 1020), "chest"),
    "fore_r": ((510, 1020), (470, 1270), "shoulder_r"),
    "hand_r": ((470, 1270), (480, 1460), "fore_r"),
    "gun": (GRIP, TIP, "hand_r"),
    "shoulder_l": ((990, 720), (1040, 1000), "chest"),
    "fore_l": ((1040, 1000), (1100, 1250), "shoulder_l"),
    "hand_l": ((1100, 1250), (1140, 1430), "fore_l"),
    "coat_r1": ((640, 1200), (500, 1560), "root"),
    "coat_r2": ((500, 1560), (250, 2050), "coat_r1"),
    "coat_m": ((830, 1200), (800, 1830), "root"),
    "coat_l1": ((1010, 1200), (1080, 1560), "root"),
    "coat_l2": ((1080, 1560), (1150, 2040), "coat_l1"),
    "rope": ((650, 1250), (680, 1560), "root"),
    "thigh_r": ((670, 1360), (590, 1900), None),
    "shin_r": ((590, 1900), (470, 2330), None),
    "foot_r": ((470, 2330), (450, 2540), None),
    "thigh_l": ((950, 1360), (930, 1900), None),
    "shin_l": ((930, 1900), (930, 2320), None),
    "foot_l": ((930, 2320), (1090, 2460), None),
}
GUN = {"image": "weapon", "from": ((345, 1350), (1435, 1268)), "to": (GRIP, TIP)}
PIECES = [
    ("coat", 0.0, ["coat_r1", "coat_r2", "coat_m", "coat_l1", "coat_l2"]),
    ("arm_l", 0.1, ["shoulder_l", "fore_l", "hand_l"]),
    ("hips", 0.11, ["root"]),
    ("leg_l", 0.12, ["thigh_l", "shin_l", "foot_l"]),
    ("leg_r", 0.14, ["thigh_r", "shin_r", "foot_r"]),
    ("torso", 0.2, ["root", "spine", "chest", "head", "tail1", "tail2", "braid", "rope"]),
    ("blink", 0.25, ["head"]),
    ("roar", 0.25, ["head"]),
    ("grit", 0.25, ["head"]),
    ("gun", 0.6, ["gun"], GUN),
    ("arm_r", 0.7, ["shoulder_r", "fore_r", "hand_r"]),
    ("arm_l_front", 0.72, ["shoulder_l", "fore_l", "hand_l"], {"image": "arm_l", "from": ((0, 0), (0, 100)), "to": ((0, 0), (0, 100))}),
]
DEFAULT = ("coat", "arm_l", "hips", "leg_l", "leg_r", "torso", "gun", "arm_r")
TRAILS = {}
TRACK = {"muzzle": ("gun", TIP)}
SHOTS = {"attack": [(0.42, "muzzle")], "skill": [(0.55, "muzzle")], "ult": [(0.95, "muzzle")]}

# Ружьё на плече: рука согнута, ствол вверх и назад.
REST = (6, 128, 72)


def tune(pts, bones):
    x, y = pts[:, 0], pts[:, 1]
    out = {}
    if "head" in bones:
        neck = np.clip((585 - y) / 40, 0, 1) * ((x > 690) | (y < 420)) * (x < 1020)
        tail = (x < 700) & (y < 740) & (y < 1.4 * (700 - x) + 330)
        hair = np.clip((700 - x) / 60, 0, 1) * tail
        braid = hair * (y > 380) * (x > 455) * (x > 660 - 0.75 * (y - 380) - 40)
        out["braid"] = 0.95 * braid
        out["tail2"] = 0.95 * (hair - braid).clip(0, 1) * np.clip((600 - x) / 90 + (y - 330) / 200, 0, 1)
        out["tail1"] = 0.95 * (hair - braid).clip(0, 1) * np.clip(1 - (600 - x) / 90 - (y - 330) / 200, 0, 1)
        out["head"] = neck * (1 - hair)
        out["rope"] = 0.7 * np.clip((y - 1330) / 120, 0, 1) * np.clip((760 - x) / 40, 0, 1)
        out["root"] = np.clip((y - 1110) / 50, 0, 1) * (1 - out["rope"])
    return out


def sway(t, pose, back=0.0, power=1.0, cycles=1.0, lift=0.0):
    w = lambda lag: power * wave(t, cycles, lag)
    pose("tail1", rot=-back * 0.5 + 3 * w(0.12))
    pose("tail2", rot=-back * 0.7 + 6 * w(0.28))
    pose("braid", rot=-back * 0.8 + 6 * w(0.34))
    pose("coat_r1", rot=-back - lift + 1.8 * w(0.1))
    pose("coat_r2", rot=-back * 0.6 - lift * 0.7 + 4 * w(0.28))
    pose("coat_m", rot=-back * 0.6 + 2 * w(0.2))
    pose("coat_l1", rot=-back * 0.6 + lift + 1.6 * w(0.16))
    pose("coat_l2", rot=-back * 0.6 + lift * 0.7 + 3.6 * w(0.34))
    pose("rope", rot=-back * 0.4 + 3 * w(0.3))


def right(pose, k, add=(0, 0, 0), move=(0, 0), gun=0.0):
    for bone, rest, plus in zip(("shoulder_r", "fore_r", "hand_r"), REST, add):
        pose(bone, rot=k * rest + plus, move=move if bone == "shoulder_r" else (0, 0))
    pose("gun", rot=gun)


def aim_pose(pose, aim, kick):
    """Прицел с двух рук: приклад у плеча, левая держит ствол. Возвращает прибавку к правой руке."""
    pose("shoulder_l", rot=14 * aim + 9 * kick)
    pose("fore_l", rot=70 * aim + 8 * kick)
    pose("hand_l", rot=6 * aim)
    return (24 * aim + 5 * kick, 70 * aim + 6 * kick, -10 * aim)


def idle(t, pose):
    """Стойка, 3 с по кругу: ружьё на плече, переносит вес, хвост и полы вьются."""
    t /= 3.0
    breath = 0.5 - 0.5 * math.cos(2 * math.pi * t)
    late = 0.5 - 0.5 * math.cos(2 * math.pi * (t - 0.1))
    pose("root", move=(10 * wave(t, 1, 0.2), -8 + 7 * breath))
    pose("spine", rot=1.0 * wave(t, 1, 0.15))
    pose("chest", rot=-1.1 * wave(t, 1, 0.1), move=(0, 6 * breath), scale=(1 + 0.014 * breath, 1 + 0.01 * breath))
    pose("head", rot=2.0 * wave(t, 1, 0.3), move=(0, 2 * late))
    right(pose, 1, (-1.6 * late, 1.6 * wave(t, 1, 0.3), 1.6 * wave(t, 1, 0.4)), (0, 4 * breath))
    pose("shoulder_l", rot=2.2 * late, move=(0, 4 * breath))
    pose("fore_l", rot=2.4 * wave(t, 1, 0.35))
    pose("hand_l", rot=2.4 * wave(t, 1, 0.45))
    sway(t, pose)
    return {"show": ["blink"] if 0.60 < t < 0.65 else []}


def shoot(t, pose, at, back, crouch, seconds):
    """Общий выстрел: сбросила ружьё с плеча, прицелилась, выстрел в `at`, отдача `back`, ружьё на плечо."""
    K = lambda *p: keys(t, *p)
    aim = K((0.04, 0), (at - 0.12, 1, "out"), (at + 0.42, 1), (seconds - 0.05, 0))
    kick = K((at, 0), (at + 0.05, 1, "out"), (at + 0.36, 0))
    slide = K((at, 0), (at + 0.24, 1, "out"), (at + 0.46, 1), (seconds - 0.03, 0)) * back
    dip = K((0, 0), (0.14, 1, "out"), (0.30, 0))
    pose("root", move=(50 * aim - 20 * dip - 40 * kick - slide, -4 - crouch * aim - 40 * dip - 16 * kick))
    pose("spine", rot=2 * dip - 5 * aim + 8 * kick)
    pose("chest", rot=2 * dip - 7 * aim + 9 * kick)
    pose("head", rot=8 * aim - 10 * kick)
    right(pose, 1 - aim, aim_pose(pose, aim, kick), (-34 * kick, 0))
    sway(t, pose, 12 * aim - 26 * kick, 1.2, 1 / seconds)
    x = {"foot_l": (120 * aim - slide, 0, 0), "foot_r": (-110 * aim - slide, 0, -6 * aim), "show": []}
    if aim > 0.35:
        x["hide"], x["show"] = ["arm_l"], ["arm_l_front"]
    return x, aim, kick


def attack(t, pose):
    """Гарпун, 1.2 с: прицел и выстрел на 0.42."""
    x, aim, kick = shoot(t, pose, 0.42, 40, 40, 1.2)
    x["show"] += ["grit"] if 0.40 < t < 0.60 else []
    return x


def skill(t, pose):
    """Сорвать щиты, 1.4 с: выстрел на 0.55, потом рывок ружья на себя — гарпун срывает щит."""
    x, aim, kick = shoot(t, pose, 0.55, 30, 70, 1.5)
    pull = keys(t, (0.72, 0), (0.88, 1, "out"), (1.02, 0.8), (1.26, 0))
    pose("spine", rot=-5 * aim + 8 * kick + 9 * pull)
    pose("chest", rot=-7 * aim + 9 * kick + 11 * pull)
    pose("head", rot=8 * aim - 10 * kick - 12 * pull)
    pose("root", move=(50 * aim - 40 * kick - 130 * pull, -4 - 70 * aim - 60 * pull))
    x["show"] += ["grit"] if t < 0.70 else ["roar"] if t < 1.10 else []
    return x


def ult(t, pose):
    """Пробоина в борту, 2.0 с: долгий прицел с колена, выстрел на 0.95 — отбросило далеко назад."""
    x, aim, kick = shoot(t, pose, 0.95, 210, 190, 2.0)
    x["show"] += ["blink"] if 0.30 < t < 0.55 else ["roar"] if 0.90 < t < 1.50 else []
    return x


def hit(t, pose):
    """Попадание, 0.9 с: отбросило, хвост и ружьё запаздывают, шаг назад."""
    K = lambda *p: keys(t, *p)
    k = K((0, 0), (0.07, 1, "out"), (0.20, 0.9), (0.42, 0.45), (0.78, 0))
    lag = K((0.02, 0), (0.12, 1, "out"), (0.30, -0.4), (0.46, 0.22), (0.62, 0))
    pose("root", rot=5 * k, move=(-150 * k, -4 - 60 * K((0.05, 0), (0.24, 1, "in"), (0.42, 0.6), (0.80, 0))))
    pose("spine", rot=10 * k)
    pose("chest", rot=K((0, 0), (0.09, 14, "out"), (0.28, -7), (0.46, -7), (0.80, 0)))
    pose("head", rot=K((0, 0), (0.08, -20, "out"), (0.22, 12), (0.40, 3), (0.75, 0)), move=(12 * lag, -6 * k))
    right(pose, 1, (10 * lag, -20 * lag - 14 * k, -8 * lag))
    pose("shoulder_l", rot=38 * lag + 10 * k)
    pose("fore_l", rot=26 * lag + 14 * k)
    pose("hand_l", rot=16 * lag)
    sway(t, pose, -28 * lag, 1 + k, 1 / 0.9)
    return {"show": ["grit"] if t < 0.72 else [],
            "foot_r": (K((0, 0), (0.05, 0), (0.22, -190, "out"), (0.56, -190), (0.82, 0)),
                       K((0.05, 0), (0.13, 40), (0.22, 0, "in"), (0.56, 0), (0.69, 36), (0.82, 0)), 0)}


def death(t, pose):
    """Поражение, 1.8 с: отшатнулась, ружьё упало, осела на колено, голова упала."""
    K = lambda *p: keys(t, *p)
    hurt = K((0, 0), (0.12, 1, "out"), (0.42, 0.8), (0.72, 0, "in"))
    sink = K((0.34, 0), (0.76, 1, "in"), (0.86, 0.955, "out"), (0.98, 1))
    slump = K((0.68, 0), (1.12, 0.85, "out"), (1.6, 1))
    thud = K((0.74, 0), (0.81, 1, "out"), (0.98, -0.25), (1.14, 0))
    pose("root", move=(-110 * hurt + 30 * sink, -4 - 560 * sink))
    pose("spine", rot=9 * hurt - 9 * slump - 3 * thud)
    pose("chest", rot=11 * hurt - 14 * slump - 4 * thud)
    pose("head", rot=-14 * hurt - 17 * slump - 6 * thud, move=(4 * slump, -6 * slump))
    right(pose, K((0.10, 1), (0.44, 0.1, "in"), (0.8, 0)), (20 * hurt + 26 * slump, 14 * hurt + 8 * slump, 0))
    pose("shoulder_l", rot=30 * hurt + 14 * slump)
    pose("fore_l", rot=20 * hurt + 14 * slump)
    pose("hand_l", rot=-10 * slump)
    sway(t, pose, -16 * hurt, 1 - 0.9 * slump, 0.8, 8 * sink + 6 * thud)
    x = {"show": ["grit"] if t < 1.0 else ["grit", "blink"],
         "foot_r": (-250 * sink, -60 * sink, -52 * sink), "foot_l": (230 * sink, 0, 0), "loose": {}}
    if t >= 0.36:
        k = keys(t, (0.36, 0), (0.72, 1, "in"), (0.80, 0.95, "out"), (0.90, 1, "in"))
        x["loose"]["gun"] = (GRIP, (1180, 2560), 71, k)
    return x


def victory(t, pose):
    """Победа, 2 с по кругу: ружьё вскинуто над головой, пританцовывает."""
    t /= 2.0
    bob = 0.5 - 0.5 * math.cos(4 * math.pi * t)
    pose("root", move=(12 * wave(t, 1, 0.2), -12 + 11 * bob))
    pose("spine", rot=2 + 1.4 * wave(t, 1, 0.15))
    pose("chest", rot=3, move=(0, 5 * bob))
    pose("head", rot=4 + 3 * wave(t, 1, 0.3))
    right(pose, 0, (72 + 3 * bob, 58 + 5 * wave(t, 2, 0.1), -24))
    pose("shoulder_l", rot=8 + 3 * bob)
    pose("fore_l", rot=6 + 4 * wave(t, 1, 0.3))
    pose("hand_l", rot=3 * wave(t, 1, 0.4))
    sway(t, pose, 5, 1.7, 2)
    return {"show": ["roar"] if 0.08 < t < 0.60 else []}


CLIPS = {"idle": (3.0, 2, idle), "attack": (1.2, 1, attack), "skill": (1.5, 1, skill), "ult": (2.0, 1, ult),
         "hit": (0.9, 1, hit), "death": (1.8, 2, death), "victory": (2.0, 2, victory)}
