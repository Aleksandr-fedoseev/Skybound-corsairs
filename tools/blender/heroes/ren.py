"""Рэн: две сабли, длинный плащ. Базовая поза — стоит спокойно, сабли опущены (просьба пользователя)."""
import math

import numpy as np

from moves import keys, wave

VIEW = (-700, 60, 2420, 2600)
HEEL = (640, 2250)
AXIS = (780, 2250)      # вокруг чего разворачивается в круговом ударе
SWIRL = (780, 1080, 1080, 0.24)
SWIRL_COLOR = (0.55, 0.82, 1.0)
BEND = (1, 1)           # колени вперёд: Рэн смотрит вправо

GRIP_R, TIP_R = (464, 1372), (142, 2034)
GRIP_L, TIP_L = (1012, 1332), (1470, 1884)
BONES = {
    "root": ((790, 1300), (790, 1210), None),
    "spine": ((790, 1210), (775, 1010), "root"),
    "chest": ((775, 1010), (775, 780), "spine"),
    "head": ((775, 745), (765, 480), "chest"),
    "hair_l": ((690, 620), (625, 640), "head"),
    "hair_r": ((850, 600), (880, 640), "head"),
    "jabot": ((775, 780), (815, 940), "chest"),
    "shoulder_r": ((605, 850), (530, 1075), "chest"),
    "fore_r": ((530, 1075), (465, 1290), "shoulder_r"),
    "hand_r": ((465, 1290), (464, 1420), "fore_r"),
    "saber_r": (GRIP_R, TIP_R, "hand_r"),
    "shoulder_l": ((880, 850), (925, 1060), "chest"),
    "fore_l": ((925, 1060), (990, 1265), "shoulder_l"),
    "hand_l": ((990, 1265), (1020, 1370), "fore_l"),
    "saber_l": (GRIP_L, TIP_L, "hand_l"),
    "coat_r1": ((680, 1200), (590, 1480), "root"),
    "coat_r2": ((590, 1480), (510, 1840), "coat_r1"),
    "coat_m": ((790, 1230), (770, 1690), "root"),
    "coat_l1": ((910, 1200), (970, 1480), "root"),
    "coat_l2": ((970, 1480), (1020, 1810), "coat_l1"),
    "thigh_r": ((710, 1330), (640, 1730), None),
    "shin_r": ((640, 1730), (575, 2070), None),
    "foot_r": ((575, 2070), (565, 2250), None),
    "thigh_l": ((870, 1330), (855, 1730), None),
    "shin_l": ((855, 1730), (850, 2040), None),
    "foot_l": ((850, 2040), (1010, 2150), None),
}
PIECES = [
    ("coat", 0.0, ["coat_r1", "coat_r2", "coat_m", "coat_l1", "coat_l2"]),
    ("saber_l", 0.05, ["saber_l"], {"image": "saber", "from": ((756, 2174), (756, 208)), "to": (GRIP_L, TIP_L)}),
    ("arm_l", 0.1, ["shoulder_l", "fore_l", "hand_l"]),
    ("leg_l", 0.12, ["thigh_l", "shin_l", "foot_l"]),
    ("leg_r", 0.14, ["thigh_r", "shin_r", "foot_r"]),
    ("torso", 0.2, ["root", "spine", "chest", "head", "hair_l", "hair_r", "jabot"]),
    ("blink", 0.25, ["head"]),
    ("roar", 0.25, ["head"]),
    ("grit", 0.25, ["head"]),
    ("saber_r", 0.6, ["saber_r"], {"image": "saber", "from": ((756, 2174), (756, 208)), "to": (GRIP_R, TIP_R), "flip": True}),
    ("arm_r", 0.7, ["shoulder_r", "fore_r", "hand_r"]),
    ("back", 0.9, ["spine"], {"from": ((752, 1977), (752, 918)), "to": ((790, 2250), (790, 540))}),
]
DEFAULT = ("coat", "saber_l", "arm_l", "leg_l", "leg_r", "torso", "saber_r", "arm_r")
BLUE = (0.45, 0.78, 1.0, 0.9)
TRAILS = {"r": ("saber_r", GRIP_R, TIP_R, BLUE), "l": ("saber_l", GRIP_L, TIP_L, BLUE)}
TRACK = {"tip_r": ("saber_r", TIP_R), "tip_l": ("saber_l", TIP_L)}


def tune(pts, bones):
    x, y = pts[:, 0], pts[:, 1]
    out = {}
    if "head" in bones and "chest" in bones:
        out["head"] = np.clip((765 - y) / 40, 0, 1)                          # лицо жёсткое
        soft = np.clip((700 - y) / 60, 0, 1) * np.clip((y - 520) / 60, 0, 1)
        out["hair_l"] = 0.8 * soft * np.clip((690 - x) / 70, 0, 1)           # пряди по краям
        out["hair_r"] = 0.8 * soft * np.clip((x - 845) / 40, 0, 1)
        out["jabot"] = 0.85 * np.clip((y - 780) / 120, 0, 1) * (y < 965) * np.clip(1 - np.abs(x - 815) / 80, 0, 1)
        out["root"] = np.clip((y - 1150) / 60, 0, 1)
    return out


def sway(t, pose, back=0.0, power=1.0, cycles=1.0, lift=0.0):
    """Плащ и волосы: волна сверху вниз; `back` — снос назад (градусы), `lift` — полы разлетаются."""
    w = lambda lag: power * wave(t, cycles, lag)
    pose("coat_r1", rot=-back - lift + 1.6 * w(0.10))
    pose("coat_r2", rot=-back * 0.8 - lift * 0.8 + 3.6 * w(0.28))
    pose("coat_m", rot=-back * 0.7 + 1.8 * w(0.2))
    pose("coat_l1", rot=-back * 0.7 + lift + 1.5 * w(0.16))
    pose("coat_l2", rot=-back * 0.8 + lift * 0.8 + 3.4 * w(0.34))
    pose("hair_l", rot=-back * 0.5 + 5 * w(0.2))
    pose("hair_r", rot=-back * 0.4 + 4 * w(0.35))
    pose("jabot", rot=-back * 0.5 + 2.2 * w(0.3))


def idle(t, pose):
    """Стойка, 3 с по кругу: ровное дыхание, вес чуть переносится, сабли дышат вместе с кистями."""
    t /= 3.0
    breath = 0.5 - 0.5 * math.cos(2 * math.pi * t)
    late = 0.5 - 0.5 * math.cos(2 * math.pi * (t - 0.1))
    pose("root", move=(6 * wave(t, 1, 0.2), -8 + 7 * breath))
    pose("spine", rot=0.7 * wave(t, 1, 0.15))
    pose("chest", rot=-0.8 * wave(t, 1, 0.1), move=(0, 6 * breath), scale=(1 + 0.014 * breath, 1 + 0.01 * breath))
    pose("head", rot=1.5 * wave(t, 1, 0.3), move=(0, 2 * late))
    pose("shoulder_r", rot=-2.4 * late, move=(0, 4 * breath))
    pose("fore_r", rot=2.0 * wave(t, 1, 0.35))
    pose("hand_r", rot=1.6 * wave(t, 1, 0.45))
    pose("shoulder_l", rot=2.2 * late, move=(0, 4 * breath))
    pose("fore_l", rot=-2.0 * wave(t, 1, 0.3))
    pose("hand_l", rot=1.6 * wave(t, 1, 0.42))
    sway(t, pose)
    return {"show": ["blink"] if 0.60 < t < 0.65 else []}


def attack(t, pose):
    """Выпад, 1.1 с: присел и отвёл саблю, на 0.38 укол прямой рукой с широким шагом, задержка, возврат."""
    K = lambda *p: keys(t, *p)
    coil = K((0, 0), (0.22, 1, "out"), (0.28, 1), (0.38, 0, "in"))
    lunge = K((0.27, 0), (0.38, 1, "in"), (0.60, 1.03), (0.95, 0))
    pose("root", move=(-75 * coil + 190 * lunge, -4 - 70 * coil - 150 * lunge))
    pose("spine", rot=9 * coil - 12 * lunge)
    pose("chest", rot=9 * coil - 14 * lunge, scale=(1 + 0.02 * coil, 1))
    pose("head", rot=-12 * coil + 19 * lunge, move=(6 * lunge, 0))
    # Локоть назад, остриё к цели — потом рука выстреливает вперёд.
    pose("shoulder_r", rot=-42 * coil + 108 * lunge, move=(-14 * coil + 60 * lunge, 0))
    pose("fore_r", rot=88 * coil + 8 * lunge)
    pose("hand_r", rot=52 * coil + 24 * lunge)
    pose("shoulder_l", rot=14 * coil - 52 * lunge)
    pose("fore_l", rot=20 * coil - 24 * lunge)
    pose("hand_l", rot=-34 * lunge)
    sway(t, pose, K((0, 0), (0.22, -8, "out"), (0.42, 30, "in"), (0.62, 14), (0.80, -6), (1.05, 0)), 1.0, 1 / 1.1)
    lift = K((0.27, 0), (0.33, 1), (0.38, 0, "in"))
    home = K((0.62, 0), (0.75, 1), (0.90, 0))
    return {"show": ["grit"] if 0.06 < t < 0.27 else ["roar"] if 0.27 <= t < 0.66 else [],
            "foot_l": (330 * lunge, 60 * lift + 50 * home, 14 * lift), "foot_r": (-120 * lunge, 0, -22 * lunge),
            "trail": {"r": K((0.27, 0), (0.33, 1), (0.42, 1), (0.52, 0))}}


def skill(t, pose):
    """Круговой удар, 1.4 с: закрутка, с 0.36 два полных оборота с прямыми саблями в стороны, стойка."""
    K = lambda *p: keys(t, *p)
    wind = K((0, 0), (0.28, 1, "out"), (0.38, 0, "in"))
    out = K((0.28, 0), (0.40, 1, "in"), (1.02, 1), (1.30, 0))
    phase = 720 * K((0.34, 0), (0.48, 0.12, "in"), (0.98, 0.93, "lin"), (1.12, 1, "out"))
    turn = math.cos(math.radians(phase))
    turn = math.copysign(0.5 + 0.5 * abs(turn), turn)  # ребром рисунок не показываем: разворот щелчком
    pose("root", move=(-46 * wind, -4 - 84 * wind - 70 * out))
    pose("spine", rot=10 * wind - 3 * out)
    pose("chest", rot=10 * wind - 3 * out)
    pose("head", rot=-14 * wind + 5 * out)
    # Руки разведены на уровне груди, клинки продолжают руки.
    pose("shoulder_r", rot=34 * wind - 66 * out)
    pose("fore_r", rot=30 * wind - 6 * out)
    pose("hand_r", rot=20 * wind + 12 * out)
    pose("shoulder_l", rot=-10 * wind + 70 * out)
    pose("fore_l", rot=-12 * wind + 6 * out)
    pose("hand_l", rot=-18 * out)
    sway(t, pose, 0, 1 + out, 1 / 1.4 * 3, 26 * out - 6 * wind)
    back = turn < 0
    x = {"foot_l": (60 * out, 0, 0), "foot_r": (-60 * out, 0, 0), "turn": abs(turn) if back else turn,
         "swirl": (phase * 1.0 + 20, K((0.36, 0), (0.46, 0.9), (1.00, 0.9), (1.16, 0))),
         "show": ["grit"] if t < 0.34 else ["roar"] if t < 1.05 else []}
    if back:
        x["hide"], x["show"] = DEFAULT, ["back"]
    return x


def ult(t, pose):
    """Грозовой вальс, 1.8 с: сабли крест-накрест, затем серия размашистых ударов обеими руками.
    Рывки между врагами — в игре; кадры серии она берёт из середины клипа."""
    K = lambda *p: keys(t, *p)
    cross = K((0, 0), (0.30, 1, "out"), (0.42, 0, "in"))
    # Правая и левая рука бьют по очереди: −1 — замах внизу сзади, 1 — удар впереди.
    r = K((0.36, 0), (0.50, 1, "in"), (0.66, 0.1), (0.78, 0.0), (0.92, 1, "in"), (1.08, 0.1), (1.18, 0.0), (1.34, 1.12, "in"), (1.50, 1.05), (1.76, 0))
    l = K((0.40, 0), (0.52, 0.2), (0.70, 1, "in"), (0.86, 0.1), (0.96, 0), (1.12, 1, "in"), (1.22, 0.5), (1.34, 1.05, "in"), (1.50, 1), (1.76, 0))
    low = K((0, 0), (0.30, 1, "out"), (0.44, 0.7), (1.20, 0.8), (1.34, 1.5, "in"), (1.50, 1.4), (1.76, 0))
    lean = r - l
    pose("root", move=(70 * r - 20 * cross, -4 - 75 * low))
    pose("spine", rot=5 * cross - 6 * r - 4 * l + 3 * lean)
    pose("chest", rot=6 * cross - 7 * r - 4 * l + 4 * lean)
    pose("head", rot=-7 * cross + 10 * r + 5 * l - 4 * lean)
    pose("shoulder_r", rot=46 * cross + 96 * r, move=(30 * r, 0))
    pose("fore_r", rot=62 * cross + 30 * math.sin(math.pi * min(r, 1)))
    pose("hand_r", rot=60 * cross + 40 * r)
    pose("shoulder_l", rot=-18 * cross + 66 * l)
    pose("fore_l", rot=-58 * cross + 34 * math.sin(math.pi * min(l, 1)))
    pose("hand_l", rot=-34 * cross + 24 * l)
    sway(t, pose, 16 * max(r, l) - 6 * cross, 1.8, 2 / 1.8, 8 * low)
    fast = K((0.40, 0), (0.46, 1), (1.36, 1), (1.50, 0))
    return {"show": ["blink"] if 0.12 < t < 0.32 else ["roar"] if 0.40 < t < 1.55 else [],
            "foot_l": (150 * low, 0, 0), "foot_r": (-110 * low, 0, 0), "trail": {"r": fast, "l": fast}}


def hit(t, pose):
    """Попадание, 0.9 с: отбросило, голова и руки запаздывают, шаг назад, собрался."""
    K = lambda *p: keys(t, *p)
    k = K((0, 0), (0.07, 1, "out"), (0.20, 0.9), (0.42, 0.45), (0.78, 0))
    lag = K((0.02, 0), (0.12, 1, "out"), (0.30, -0.4), (0.46, 0.22), (0.62, 0))
    pose("root", rot=5 * k, move=(-150 * k, -4 - 60 * K((0.05, 0), (0.24, 1, "in"), (0.42, 0.6), (0.80, 0))))
    pose("spine", rot=11 * k)
    pose("chest", rot=K((0, 0), (0.09, 15, "out"), (0.28, -6), (0.46, -7), (0.80, 0)))
    pose("head", rot=K((0, 0), (0.08, -22, "out"), (0.22, 12), (0.40, 3), (0.75, 0)), move=(12 * lag, -6 * k))
    pose("shoulder_r", rot=26 * lag + 14 * k)
    pose("fore_r", rot=24 * lag + 12 * k)
    pose("hand_r", rot=20 * lag)
    pose("shoulder_l", rot=26 * lag + 6 * k)
    pose("fore_l", rot=12 * lag)
    pose("hand_l", rot=6 * lag)
    sway(t, pose, -24 * lag, 1 + k, 1 / 0.9)
    return {"show": ["grit", "blink"] if t < 0.28 else ["grit"] if t < 0.70 else [],
            "foot_r": (K((0, 0), (0.05, 0), (0.22, -190, "out"), (0.56, -190), (0.82, 0)),
                       K((0.05, 0), (0.13, 40), (0.22, 0, "in"), (0.56, 0), (0.69, 36), (0.82, 0)), 0)}


def death(t, pose):
    """Поражение, 1.8 с: отшатнулся, сабли выпали, рухнул на колено, голова упала на грудь — так и остаётся."""
    K = lambda *p: keys(t, *p)
    hurt = K((0, 0), (0.12, 1, "out"), (0.40, 0.75), (0.66, 0, "in"))
    sink = K((0.30, 0), (0.70, 1, "in"), (0.80, 0.955, "out"), (0.92, 1))
    slump = K((0.62, 0), (1.05, 0.85, "out"), (1.55, 1))
    thud = K((0.68, 0), (0.75, 1, "out"), (0.92, -0.25), (1.08, 0))
    pose("root", move=(-90 * hurt + 40 * sink, -4 - 505 * sink))
    pose("spine", rot=9 * hurt - 9 * slump - 3 * thud)
    pose("chest", rot=11 * hurt - 15 * slump - 4 * thud)
    pose("head", rot=-14 * hurt - 17 * slump - 7 * thud, move=(6 * slump, -8 * slump))
    # Правая рука висит до палубы, левая легла на колено.
    pose("shoulder_r", rot=22 * hurt + 26 * slump + 4 * thud)
    pose("fore_r", rot=20 * hurt + 6 * slump + 8 * thud)
    pose("hand_r", rot=10 * slump)
    pose("shoulder_l", rot=30 * hurt + 10 * slump)
    pose("fore_l", rot=16 * hurt + 14 * slump)
    pose("hand_l", rot=10 * hurt - 30 * slump)
    sway(t, pose, -14 * hurt, 1 - 0.9 * slump, 0.8, 9 * sink + 6 * thud)
    x = {"show": ["grit"] if t < 0.60 else ["grit", "blink"] if t < 0.95 else ["blink"],
         "foot_r": (-230 * sink, -70 * sink, -52 * sink), "foot_l": (190 * sink, 0, 0), "loose": {}}
    for bone, grip, spot, deg, at in (("saber_r", GRIP_R, (190, 2250), -58, 0.40), ("saber_l", GRIP_L, (1290, 2235), 45, 0.46)):
        k = keys(t, (at, 0), (at + 0.30, 1, "in"), (at + 0.37, 0.95, "out"), (at + 0.44, 1, "in"))
        if t >= at:
            x["loose"][bone] = (grip, spot, deg, k)
    return x


def victory(t, pose):
    """Победа, 2 с по кругу: салют саблей перед лицом, лёгкая улыбка, плащ на ветру."""
    t /= 2.0
    breath = 0.5 - 0.5 * math.cos(2 * math.pi * t)
    pose("root", move=(5 * wave(t, 1, 0.2), -8 + 7 * breath))
    pose("spine", rot=2 + 0.6 * wave(t, 1, 0.15))
    pose("chest", rot=3, move=(0, 5 * breath), scale=(1 + 0.012 * breath, 1))
    pose("head", rot=3 + 1.6 * wave(t, 1, 0.3))
    pose("shoulder_r", rot=16 + 1.5 * wave(t, 1, 0.1))
    pose("fore_r", rot=112 + 2 * wave(t, 1, 0.2))
    pose("hand_r", rot=62 + 2 * wave(t, 1, 0.3))
    pose("shoulder_l", rot=-6 + 1.5 * breath)
    pose("fore_l", rot=-6)
    pose("hand_l", rot=-6 + 1.6 * wave(t, 1, 0.3))
    sway(t, pose, 7, 2.0, 2)
    return {"show": ["blink"] if 0.30 < t < 0.55 else []}


CLIPS = {"idle": (3.0, 2, idle), "attack": (1.1, 1, attack), "skill": (1.4, 1, skill), "ult": (1.8, 1, ult),
         "hit": (0.9, 1, hit), "death": (1.8, 2, death), "victory": (2.0, 2, victory)}
