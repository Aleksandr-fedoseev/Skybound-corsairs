"""Мэй: врач. Нарисована лицом влево — вперёд для неё влево (в игре лист отражается, faces_left)."""
import math

import numpy as np

from moves import keys, wave

VIEW = (-620, -260, 2130, 2700)
HEEL = (900, 2600)
AXIS = (750, 2600)
BEND = (-1, -1)         # колени вперёд, то есть влево

PALM_R, PALM_L = (410, 1390), (1210, 1390)
BONES = {
    "root": ((740, 1220), (740, 1090), None),
    "spine": ((740, 1090), (730, 930), "root"),
    "chest": ((730, 930), (760, 620), "spine"),
    "head": ((790, 540), (770, 200), "chest"),
    "hair_l": ((660, 380), (640, 510), "head"),
    "hair_r": ((960, 360), (980, 500), "head"),
    "skirt_l": ((580, 1160), (530, 1370), "root"),
    "skirt_r": ((950, 1140), (1030, 1370), "root"),
    "cape_l": ((620, 640), (440, 1080), "chest"),
    "cape_r": ((980, 640), (1210, 1030), "chest"),
    "shoulder_r": ((590, 690), (560, 950), "chest"),
    "fore_r": ((560, 950), (460, 1240), "shoulder_r"),
    "hand_r": ((460, 1240), (390, 1410), "fore_r"),
    "flask": (PALM_R, (410, 1230), "hand_r"),
    "shoulder_l": ((975, 680), (1050, 930), "chest"),
    "fore_l": ((1050, 930), (1150, 1210), "shoulder_l"),
    "hand_l": ((1150, 1210), (1230, 1400), "fore_l"),
    "bag": ((1130, 1170), (1200, 1480), "root"),
    "thigh_r": ((640, 1330), (560, 1860), None),
    "shin_r": ((560, 1860), (440, 2330), None),
    "foot_r": ((440, 2330), (310, 2570), None),
    "thigh_l": ((930, 1330), (960, 1870), None),
    "shin_l": ((960, 1870), (960, 2360), None),
    "foot_l": ((960, 2360), (880, 2600), None),
}
FLASK_FIT = {"image": "flask", "from": ((756, 2159), (756, 530)), "to": ((420, 1412), (420, 1172))}
PIECES = [
    ("cape", 0.0, ["cape_l", "cape_r", "chest"]),
    ("leg_l", 0.12, ["thigh_l", "shin_l", "foot_l"]),
    ("leg_r", 0.14, ["thigh_r", "shin_r", "foot_r"]),
    ("arm_r", 0.16, ["shoulder_r", "fore_r", "hand_r"]),
    ("torso", 0.2, ["root", "spine", "chest", "head", "hair_l", "hair_r", "skirt_l", "skirt_r"]),
    ("blink", 0.25, ["head"]),
    ("roar", 0.25, ["head"]),
    ("grit", 0.25, ["head"]),
    ("strap", 0.45, ["chest", "spine", "bag"]),
    ("bag", 0.5, ["bag"]),
    ("arm_l", 0.7, ["shoulder_l", "fore_l", "hand_l"]),
    ("cape_top", 0.8, ["chest", "cape_r"]),
    ("flask", 0.17, ["flask"], FLASK_FIT),
]
DEFAULT = ("cape", "leg_l", "leg_r", "arm_r", "torso", "strap", "bag", "arm_l", "cape_top")
TRAILS = {}
TRACK = {"flask": ("flask", (400, 1330)), "palm_l": ("hand_l", PALM_L)}


def tune(pts, bones):
    x, y = pts[:, 0], pts[:, 1]
    out = {}
    if "head" in bones:
        out["head"] = np.clip((545 - y) / 30, 0, 1)
        out["hair_l"] = 0.75 * np.clip((690 - x) / 50, 0, 1) * np.clip((y - 330) / 90, 0, 1) * np.clip((560 - y) / 20, 0, 1)
        out["hair_r"] = 0.75 * np.clip((x - 900) / 50, 0, 1) * np.clip((y - 330) / 90, 0, 1) * np.clip((570 - y) / 20, 0, 1)
        low = np.clip((y - 1150) / 160, 0, 1)
        out["skirt_l"] = 0.9 * low * np.clip((740 - x) / 170, 0, 1)
        out["skirt_r"] = 0.9 * low * np.clip((x - 760) / 170, 0, 1)
        out["root"] = np.clip((y - 1080) / 50, 0, 1) * (1 - low)
    if "cape_r" in bones:
        out["chest"] = np.clip((760 - y) / 120, 0, 1)
    return out


def sway(t, pose, back=0.0, power=1.0, cycles=1.0, lift=0.0):
    """Волосы, накидка, юбка, сумка; `back` > 0 — ветер относит назад (вправо)."""
    w = lambda lag: power * wave(t, cycles, lag)
    pose("hair_l", rot=back * 0.5 + 5 * w(0.2))
    pose("hair_r", rot=back * 0.6 + 5 * w(0.32))
    pose("cape_l", rot=back * 0.4 - lift + 3 * w(0.18))
    pose("cape_r", rot=back + lift + 3.4 * w(0.3))
    pose("skirt_l", rot=back * 0.3 - lift * 0.4 + 1.8 * w(0.24))
    pose("skirt_r", rot=back * 0.4 + lift * 0.4 + 1.8 * w(0.36))
    pose("bag", rot=back * 0.25 + 2.0 * w(0.4))


def idle(t, pose):
    """Стойка, 3 с по кругу: мягко дышит, склянка в поднятой руке, вторая рука у сумки."""
    t /= 3.0
    breath = 0.5 - 0.5 * math.cos(2 * math.pi * t)
    late = 0.5 - 0.5 * math.cos(2 * math.pi * (t - 0.1))
    pose("root", move=(8 * wave(t, 1, 0.2), -8 + 7 * breath))
    pose("spine", rot=0.8 * wave(t, 1, 0.15))
    pose("chest", rot=-0.9 * wave(t, 1, 0.1), move=(0, 6 * breath), scale=(1 + 0.012 * breath, 1 + 0.01 * breath))
    pose("head", rot=1.8 * wave(t, 1, 0.3), move=(0, 2 * late))
    raised(pose, 1, (-1.8 * late, 2.6 * wave(t, 1, 0.3), 2 * wave(t, 1, 0.42)))
    pose("shoulder_l", rot=2.2 * late)
    pose("fore_l", rot=2.0 * wave(t, 1, 0.35))
    pose("hand_l", rot=2.4 * wave(t, 1, 0.45))
    sway(t, pose)
    return {"show": ["flask"] + (["blink"] if 0.60 < t < 0.65 else [])}


# Рука со склянкой в стойке: локоть у пояса, кисть у плеча (плечо, локоть, кисть; минус — вперёд, влево).
REST = (-14, -112, -6)


def raised(pose, k, add=(0, 0, 0), move=(0, 0)):
    for bone, rest, plus in zip(("shoulder_r", "fore_r", "hand_r"), REST, add):
        pose(bone, rot=k * rest + plus, move=move if bone == "shoulder_r" else (0, 0))
    # Склянка стоит ровно, как бы ни повернулась рука.
    pose("flask", rot=-sum(k * r + a for r, a in zip(REST, add)))


def attack(t, pose):
    """Едкая склянка, 1.2 с: отвела руку за плечо, шаг, бросок на 0.40, достала из сумки новую."""
    K = lambda *p: keys(t, *p)
    wind = K((0, 0), (0.24, 1, "out"), (0.30, 1), (0.40, 0, "in"))
    cast = K((0.30, 0), (0.40, 1, "in"), (0.54, 1.06, "out"), (0.86, 0))
    dig = K((0.62, 0), (0.80, 1), (0.90, 1), (1.10, 0))
    pose("root", move=(70 * wind - 90 * cast, -4 - 40 * wind - 40 * cast))
    pose("spine", rot=-6 * wind + 8 * cast)
    pose("chest", rot=-8 * wind + 11 * cast)
    pose("head", rot=8 * wind - 13 * cast + 4 * dig)
    raised(pose, K((0.30, 1), (0.40, 0, "in"), (0.86, 0), (1.12, 1)), (24 * wind - 84 * cast, -26 * wind + 6 * cast, 18 * wind - 12 * cast), (20 * wind - 24 * cast, 0))
    pose("shoulder_l", rot=-10 * wind + 26 * cast)
    pose("fore_l", rot=-14 * wind + 12 * cast - 10 * dig)
    pose("hand_l", rot=0)
    sway(t, pose, -10 * wind + 20 * cast, 1.3)
    held = t < 0.40 or t > 0.98
    return {"show": (["flask"] if held else []) + (["grit"] if 0.10 < t < 0.30 else ["roar"] if 0.30 <= t < 0.62 else []),
            "foot_r": (-120 * cast, 50 * K((0.28, 0), (0.34, 1), (0.40, 0)), 0)}


def skill(t, pose):
    """Перевязка, 1.3 с: собрала свет в ладонях у груди, на 0.50 мягко послала его союзнику."""
    K = lambda *p: keys(t, *p)
    gather = K((0, 0), (0.28, 1, "out"), (0.40, 1), (0.52, 0, "in"))
    give = K((0.40, 0), (0.54, 1, "in"), (0.84, 1), (1.22, 0))
    pose("root", move=(26 * gather - 60 * give, -4 - 60 * gather - 20 * give))
    pose("spine", rot=4 * gather + 4 * give)
    pose("chest", rot=5 * gather + 6 * give)
    pose("head", rot=8 * gather - 7 * give)
    raised(pose, K((0, 1), (0.28, 0.75), (0.52, 0), (0.90, 0), (1.25, 1)), (-8 * gather - 76 * give, 10 * gather - 8 * give, 4 * give))
    pose("shoulder_l", rot=-24 * gather - 58 * give)
    pose("fore_l", rot=-84 * gather - 34 * give)
    pose("hand_l", rot=-20 * gather - 12 * give)
    sway(t, pose, 12 * give, 1.4, 1.5, 6 * give)
    return {"show": (["flask"] if t < 0.10 or t > 1.12 else []) + (["blink"] if 0.16 < t < 0.46 else []),
            "foot_r": (-60 * give, 0, 0)}


def ult(t, pose):
    """Целебный бриз, 2.2 с: присела, на 0.70 раскинула руки вверх — ветер рвёт волосы и накидку."""
    K = lambda *p: keys(t, *p)
    crouch = K((0, 0), (0.36, 1, "out"), (0.52, 1), (0.70, 0, "in"))
    rise = K((0.52, 0), (0.72, 1, "in"), (0.84, 1.05, "out"), (1.70, 1), (2.14, 0))
    pose("root", move=(0, -4 - 85 * crouch + 14 * rise))
    pose("spine", rot=5 * crouch - 4 * rise)
    pose("chest", rot=8 * crouch - 6 * rise, scale=(1 + 0.02 * rise, 1 + 0.02 * rise))
    pose("head", rot=10 * crouch - 9 * rise)
    raised(pose, K((0, 1), (0.34, 0.5), (0.60, 0), (1.72, 0), (2.14, 1)), (-20 * crouch - 116 * rise, -34 * crouch - 18 * rise + 3 * wave(t, 1.5) * rise, -6 * rise))
    pose("shoulder_l", rot=-18 * crouch + 104 * rise)
    pose("fore_l", rot=-66 * crouch + 22 * rise - 3 * wave(t, 1.5) * rise)
    pose("hand_l", rot=-14 * crouch + 8 * rise)
    sway(t, pose, 4 * rise, 1 + 2.4 * rise, 2, 30 * rise)
    lift = K((0.54, 0), (0.70, 1, "out"), (1.70, 1), (2.10, 0))
    return {"show": (["flask"] if t < 0.24 or t > 2.0 else []) + (["blink"] if 0.10 < t < 0.56 or 1.2 < t < 1.8 else ["roar"] if 0.56 <= t < 1.2 else []),
            "foot_r": (-30 * lift, 0, 0), "foot_l": (30 * lift, 0, 0)}


def hit(t, pose):
    """Попадание, 0.9 с: удар спереди (слева) — отбросило вправо, шаг назад, собралась."""
    K = lambda *p: keys(t, *p)
    k = K((0, 0), (0.07, 1, "out"), (0.20, 0.9), (0.42, 0.45), (0.78, 0))
    lag = K((0.02, 0), (0.12, 1, "out"), (0.30, -0.4), (0.46, 0.22), (0.62, 0))
    pose("root", rot=-5 * k, move=(150 * k, -4 - 56 * K((0.05, 0), (0.24, 1, "in"), (0.42, 0.6), (0.80, 0))))
    pose("spine", rot=-10 * k)
    pose("chest", rot=-K((0, 0), (0.09, 13, "out"), (0.28, -7), (0.46, -7), (0.80, 0)))
    pose("head", rot=-K((0, 0), (0.08, -20, "out"), (0.22, 12), (0.40, 3), (0.75, 0)), move=(-10 * lag, -6 * k))
    raised(pose, 1, (-22 * lag, 26 * k + 14 * lag, 14 * lag))
    pose("shoulder_l", rot=-34 * lag - 12 * k)
    pose("fore_l", rot=-34 * lag - 20 * k)
    pose("hand_l", rot=-18 * lag)
    sway(t, pose, -22 * lag, 1 + k, 1 / 0.9)
    return {"show": ["flask"] + (["grit"] if t < 0.72 else []),
            "foot_l": (K((0, 0), (0.05, 0), (0.22, 180, "out"), (0.56, 180), (0.82, 0)),
                       K((0.05, 0), (0.13, 40), (0.22, 0, "in"), (0.56, 0), (0.69, 36), (0.82, 0)), 0)}


def death(t, pose):
    """Поражение, 1.8 с: отшатнулась, склянка выпала, осела на колено, опустила голову."""
    K = lambda *p: keys(t, *p)
    hurt = K((0, 0), (0.12, 1, "out"), (0.42, 0.8), (0.72, 0, "in"))
    sink = K((0.34, 0), (0.76, 1, "in"), (0.86, 0.955, "out"), (0.98, 1))
    slump = K((0.68, 0), (1.12, 0.85, "out"), (1.6, 1))
    thud = K((0.74, 0), (0.81, 1, "out"), (0.98, -0.25), (1.14, 0))
    pose("root", move=(110 * hurt - 30 * sink, -4 - 560 * sink))
    pose("spine", rot=-9 * hurt + 9 * slump + 3 * thud)
    pose("chest", rot=-11 * hurt + 13 * slump + 4 * thud)
    pose("head", rot=14 * hurt + 17 * slump + 6 * thud, move=(-4 * slump, -6 * slump))
    raised(pose, K((0.10, 1), (0.46, 0.1, "in"), (0.8, 0)), (-20 * hurt - 16 * slump, -8 * slump, 0))
    pose("shoulder_l", rot=-26 * hurt - 26 * slump - 4 * thud)
    pose("fore_l", rot=-24 * hurt - 14 * slump - 6 * thud)
    pose("hand_l", rot=-6 * slump)
    sway(t, pose, 14 * hurt, 1 - 0.9 * slump, 0.8, 10 * sink + 6 * thud)
    x = {"show": ["flask", "grit"],
         "foot_l": (250 * sink, -40 * sink, 50 * sink), "foot_r": (-170 * sink, 0, 0), "loose": {}}
    if t >= 0.36:
        k = keys(t, (0.36, 0), (0.70, 1, "in"), (0.78, 0.94, "out"), (0.86, 1, "in"))
        x["loose"]["flask"] = ((400, 1330), (60, 2520), 82, k)
    return x


def victory(t, pose):
    """Победа, 2 с по кругу: приветливо машет поднятой рукой, покачивается."""
    t /= 2.0
    bob = 0.5 - 0.5 * math.cos(4 * math.pi * t)
    pose("root", move=(10 * wave(t, 1, 0.2), -10 + 9 * bob))
    pose("spine", rot=1.6 * wave(t, 1, 0.15))
    pose("chest", rot=-2 + wave(t, 1, 0.1), move=(0, 5 * bob))
    pose("head", rot=6 + 3 * wave(t, 1, 0.3))
    raised(pose, 0, (-46 + 2 * bob, -104 + 13 * wave(t, 2, 0.1), 12 * wave(t, 2, 0.22)))
    pose("shoulder_l", rot=3 * bob)
    pose("fore_l", rot=2 * wave(t, 1, 0.3))
    pose("hand_l", rot=2 * wave(t, 1, 0.4))
    sway(t, pose, 3, 1.5, 2)
    return {"show": ["blink"] if 0.12 < t < 0.62 else []}


CLIPS = {"idle": (3.0, 2, idle), "attack": (1.2, 1, attack), "skill": (1.3, 1, skill), "ult": (2.2, 1, ult),
         "hit": (0.9, 1, hit), "death": (1.8, 2, death), "victory": (2.0, 2, victory)}
