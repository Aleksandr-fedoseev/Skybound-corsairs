"""Рэн: две сабли, длинный плащ. Базовая поза — стоит спокойно, сабли опущены (просьба пользователя)."""
import math

import numpy as np

from drawn import Part, drawn_body
from moves import drag, keys, spring, wave

VIEW = (-800, 0, 2720, 2600)
HEEL = (640, 2250)
AXIS = (780, 2250)      # вокруг чего разворачивается в круговом ударе
SWIRL = (780, 1080, 1080, 0.24)
SWIRL_COLOR = (0.55, 0.82, 1.0)
BEND = (1, 1)           # колени вперёд: Рэн смотрит вправо
# Один оборот по кадру на ракурс: со спины вполоборота, со спины, то же зеркально, лицом зеркально, лицом.
SPIN = (("spin1", 0.92), ("spin2", 1.0), ("spin1", -0.92), ("spin3", -0.74), ("spin3", 0.82))
SPIN_FROM, SPIN_FRAMES = 7, 10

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


# Сильные действия — цельные рисунки поз (p_*.png) с костями; рост на рисунках разный, `scale` уравнивает.
BODIES = {
    "dash": drawn_body("p_dash", (320, 2215), (250, 2250), (900, 1330), (1040, 930), {
        "head": Part((1060, 930), (1150, 720), [(990, 660), (1340, 660), (1340, 970), (1200, 990), (1090, 960), (1000, 880)]),
        "coat": Part((700, 1350), (290, 1650), [(240, 1470), (420, 1360), (620, 1290), (600, 1490), (480, 1600), (300, 1770), (240, 1750)], "root"),
        "coat2": Part((830, 1480), (800, 1770), [(710, 1580), (930, 1520), (900, 1660), (800, 1810), (700, 1710)], "root"),
        "leg_f": Part((1000, 1420), (1200, 1600), [(1020, 1430), (1260, 1490), (1260, 1720), (1080, 1780), (950, 1930), (980, 2150), (840, 2150), (700, 1910), (730, 1800), (1000, 1620)], "root", 60),
        "arms": Part((880, 930), (420, 1180), [(-80, 1390), (300, 1050), (480, 970), (700, 850), (870, 960), (790, 1060), (750, 1270), (490, 1350), (340, 1560), (130, 1930), (-80, 1930)]),
    }, still=BONES, bend=BEND),
    "feint": drawn_body("p_feint", (690, 2265), (780, 2250), (760, 1270), (850, 850), {
        "head": Part((850, 830), (850, 600), [(660, 510), (960, 510), (950, 770), (900, 840), (800, 850), (680, 770)]),
        "coat": Part((600, 1330), (150, 1700), [(80, 1560), (280, 1370), (560, 1310), (520, 1470), (330, 1600), (170, 1840), (80, 1810)], "root"),
        "arm_l": Part((900, 1000), (980, 1220), [(870, 1040), (980, 1050), (1080, 1140), (1600, 1330), (1600, 1540), (1440, 1520), (1040, 1350), (880, 1330)]),
        "arm_r": Part((560, 950), (450, 1150), [(320, 870), (500, 870), (540, 1000), (700, 920), (1270, 540), (1420, 540), (1420, 700), (1000, 970), (630, 1200), (560, 1290), (330, 1310), (290, 1000)]),
    }, still=BONES, bend=BEND),
    "thrust": drawn_body("p_thrust", (500, 1810), (780, 2250), (660, 1350), (740, 1130), {
        "head": Part((740, 1130), (740, 1000), [(610, 940), (850, 940), (850, 1100), (760, 1150), (630, 1110)], soft=30),
        "coat": Part((530, 1360), (170, 1480), [(130, 1310), (360, 1280), (540, 1330), (510, 1420), (340, 1470), (170, 1580), (130, 1510)], "root", 30),
        "coat2": Part((640, 1440), (640, 1660), [(520, 1470), (720, 1480), (700, 1590), (610, 1710), (540, 1610)], "root", 30),
        "arm_f": Part((830, 1170), (1060, 1180), [(810, 1080), (1000, 1080), (1600, 1080), (1600, 1260), (1080, 1270), (980, 1240), (810, 1250)], soft=30),
        "arm_b": Part((590, 1160), (350, 1230), [(-60, 880), (110, 900), (350, 1130), (520, 1100), (600, 1200), (400, 1280), (300, 1320), (-60, 1060)], soft=30),
    }, scale=1.65, still=BONES, bend=BEND),
    "hop": drawn_body("p_hop", (330, 2265), (390, 2250), (700, 1210), (750, 760), {
        "head": Part((750, 740), (780, 540), [(600, 470), (930, 470), (930, 760), (800, 810), (700, 760), (610, 700)]),
        "coat_b": Part((430, 1290), (240, 1700), [(140, 1500), (300, 1350), (470, 1260), (480, 1400), (330, 1600), (240, 1850), (150, 1700)], "root"),
        "coat_f": Part((860, 1320), (1150, 1650), [(890, 1330), (1070, 1440), (1210, 1660), (1170, 1730), (1040, 1560), (960, 1500)], "root"),
        "arms": Part((620, 960), (1000, 1150), [(690, 1010), (900, 970), (1010, 990), (1360, 560), (1560, 560), (1560, 760), (1220, 1180), (1600, 1740), (1600, 1860), (1390, 1830), (1040, 1380), (900, 1280), (760, 1120)]),
    }, still=BONES, bend=BEND),
}

BODIES |= {
    "spin1": drawn_body("p_spin1", (740, 1960), (780, 2250), (760, 1240), (760, 980), {
        "head": Part((760, 960), (770, 820), [(650, 750), (870, 750), (870, 950), (780, 960), (670, 940)], soft=30),
        "coat_l": Part((610, 1330), (340, 1520), [(260, 1390), (500, 1300), (640, 1330), (560, 1570), (360, 1640), (260, 1500)], "root", 40),
        "coat_r": Part((900, 1350), (1180, 1500), [(920, 1320), (1070, 1350), (1250, 1550), (1060, 1570), (900, 1660), (880, 1450)], "root", 40),
        "arm_l": Part((620, 1030), (380, 1120), [(-80, 900), (100, 910), (390, 1060), (600, 990), (650, 1080), (430, 1230), (-80, 1110)], soft=30),
        "arm_r": Part((860, 1040), (1110, 1150), [(840, 1000), (1060, 1080), (1500, 900), (1620, 900), (1620, 1090), (1180, 1250), (1000, 1220), (820, 1100)], soft=30),
    }, scale=1.45, still=BONES, bend=BEND),
    "spin2": drawn_body("p_spin2", (780, 2100), (780, 2250), (770, 1190), (760, 850), {
        "head": Part((760, 840), (770, 700), [(640, 630), (890, 630), (890, 840), (670, 845)], soft=30),
        "coat_l": Part((610, 1330), (260, 1450), [(180, 1510), (230, 1330), (600, 1280), (560, 1480), (450, 1590), (220, 1580)], "root", 40),
        "coat_r": Part((960, 1330), (1270, 1430), [(980, 1280), (1200, 1310), (1330, 1460), (1100, 1530), (990, 1420)], "root", 40),
        "arm_l": Part((600, 970), (380, 1150), [(-90, 1240), (300, 1060), (560, 920), (650, 1010), (440, 1210), (-90, 1500)], soft=30),
        "arm_r": Part((940, 970), (1180, 1170), [(870, 930), (1180, 1060), (1620, 1240), (1620, 1500), (1120, 1270), (890, 1050)], soft=30),
    }, scale=1.22, still=BONES, bend=BEND),
    "spin3": drawn_body("p_spin3", (660, 2265), (760, 2250), (690, 1340), (750, 980), {
        "head": Part((760, 960), (780, 760), [(630, 680), (940, 680), (940, 900), (860, 975), (700, 960), (630, 880)]),
        "coat_l": Part((480, 1420), (100, 1750), [(40, 1560), (210, 1370), (480, 1390), (400, 1560), (150, 1900), (50, 1820)], "root"),
        "coat_r": Part((870, 1450), (1150, 1620), [(900, 1390), (1110, 1470), (1220, 1690), (1040, 1570)], "root"),
        "arm_r": Part((830, 1180), (930, 1330), [(760, 1140), (880, 1160), (990, 1240), (1590, 1390), (1590, 1570), (960, 1440), (810, 1380)]),
        "arm_l": Part((480, 1010), (580, 1180), [(310, 950), (520, 960), (560, 1070), (700, 1060), (1340, 790), (1500, 800), (1500, 960), (740, 1270), (560, 1330), (430, 1290), (300, 1100)]),
    }, still=BONES, bend=BEND),
    "cut_high": drawn_body("p_cut_high", (330, 2270), (290, 2250), (820, 1260), (850, 900), {
        "cloak": Part((640, 900), (120, 950), [(20, 1070), (40, 880), (250, 760), (640, 790), (660, 1200), (240, 1210)]),
        "coat": Part((640, 1340), (200, 1700), [(140, 1660), (240, 1310), (560, 1260), (650, 1400), (240, 1850), (150, 1820)], "root"),
        "arms": Part((820, 860), (880, 520), [(500, 660), (620, 370), (1060, 390), (1640, 940), (1600, 1110), (1290, 1110), (1010, 720), (740, 570), (650, 750), (550, 770)]),
        "head": Part((850, 880), (860, 680), [(715, 640), (900, 610), (1000, 760), (940, 880), (800, 895), (715, 790)], soft=30),
    }, still=BONES, bend=BEND),
    "cut_low": drawn_body("p_cut_low", (780, 2140), (780, 2250), (760, 1480), (860, 1170), {
        "head": Part((860, 1150), (850, 930), [(680, 810), (1020, 810), (1010, 1080), (900, 1170), (760, 1120), (690, 1000)]),
        "coat": Part((480, 1580), (120, 1800), [(40, 1700), (140, 1400), (420, 1450), (360, 1600), (330, 1720), (120, 1990), (40, 1930)], "root"),
        "arm_u": Part((1000, 1000), (1180, 850), [(960, 990), (1070, 920), (540, 600), (520, 460), (690, 450), (1180, 750), (1330, 890), (1260, 1010), (1060, 1080)]),
        "arm_d": Part((490, 1500), (560, 1680), [(330, 1570), (560, 1570), (640, 1600), (1600, 1690), (1600, 1870), (620, 1820), (340, 1760)]),
    }, still=BONES, bend=BEND),
    "cut_back": drawn_body("p_cut_back", (250, 2270), (170, 2250), (820, 1270), (980, 920), {
        "coat": Part((640, 1380), (240, 1700), [(80, 1420), (210, 1250), (560, 1280), (610, 1440), (290, 1870), (160, 1720)], "root"),
        "arm_b": Part((720, 960), (450, 1130), [(-90, 1170), (360, 1050), (560, 950), (740, 930), (700, 1050), (520, 1200), (-90, 1390)]),
        "arm_f": Part((1000, 1050), (1370, 1130), [(1050, 1060), (1010, 890), (1130, 860), (1490, 1020), (1510, 1220), (1260, 1240), (990, 1150)]),
        "head": Part((980, 910), (980, 720), [(820, 620), (1120, 620), (1120, 850), (1010, 920), (850, 880)]),
    }, still=BONES, bend=BEND),
    "sheath": drawn_body("p_sheath", (780, 2270), (790, 2250), (780, 1190), (780, 760), {
        "head": Part((780, 740), (770, 560), [(620, 460), (910, 460), (910, 700), (800, 755), (650, 710)]),
        "coat": Part((640, 1400), (480, 1800), [(380, 1560), (640, 1370), (570, 1890), (410, 1790)], "root"),
        "coat_r": Part((960, 1400), (1020, 1780), [(920, 1340), (1000, 1390), (1090, 1860), (930, 1730)], "root"),
        "arm_l": Part((950, 1050), (1050, 1220), [(930, 1080), (1020, 1120), (1160, 1140), (1150, 1320), (960, 1330), (940, 1230)], soft=30),
        "arm_r": Part((560, 1060), (730, 1220), [(470, 1060), (620, 1080), (640, 1150), (800, 1160), (810, 1250), (760, 1350), (600, 1340), (480, 1160)], soft=30),
    }, still=BONES, bend=BEND),
}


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
    """Выпад, 1.4 с. Сжался — низкий разбег с саблями за спиной (игра ведёт его к цели 0.08–0.33) — тормозит и
    отвлекает верхней саблей — укол всем телом на 0.50, замер — отскок назад (0.79–1.12) — встал."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["attack"])
    if body == "dash":
        k = K((2 / 24, 0), (8 / 24, 1, "lin"))
        step = math.sin(math.pi * k)
        pose("root", rot=-3 + 5 * k, move=(0, 34 * step))
        pose("chest", rot=-4 * step)
        pose("head", rot=5 * step)
        pose("arms", rot=-4 + 7 * k)
        pose("coat", rot=8 - 20 * k + 5 * wave(t, 7))
        pose("coat2", rot=6 - 16 * k + 5 * wave(t, 7, 0.2))
        pose("leg_f", rot=-16 + 26 * k)
        return {"stretch": (1 + 0.07 * step, 1 - 0.035 * step, -8)}
    if body == "feint":
        k = K((8 / 24, 0), (11 / 24, 1, "out"))
        pose("root", rot=3 * (1 - k), move=(-26 * k, 0))
        pose("chest", rot=-8 + 6 * k)
        pose("head", rot=-4 + 6 * k)
        pose("arm_r", rot=-7 + 12 * k)
        pose("arm_l", rot=10 - 16 * k)
        pose("coat", rot=-16 + 26 * k)
        return {"stretch": (1 - 0.03 * k, 1 + 0.01 * k, 0)}
    if body == "thrust":
        hit = K((11 / 24, 0), (0.50, 1, "in"))
        fast = K((11 / 24, 1), (0.50, 1), (0.60, 0, "out"))
        rest = K((0.62, 0), (19 / 24, 1))
        pose("root", rot=2 * (1 - hit), move=(-120 * (1 - hit), 0))
        pose("chest", rot=5 * (1 - hit) + spring(t, 0.52, -2.2, 6, 9))
        pose("arm_f", rot=9 * (1 - hit) + spring(t, 0.52, 3.2, 9, 10) - 3 * rest)
        pose("arm_b", rot=-16 * (1 - hit) + spring(t, 0.52, 8, 3, 6))
        pose("head", rot=-3 * (1 - hit))
        pose("coat", rot=-14 * (1 - hit) + spring(t, 0.50, 15, 2.4, 4) + 5 * rest)
        pose("coat2", rot=-10 * (1 - hit) + spring(t, 0.50, 11, 2.4, 4) + 4 * rest)
        return {"stretch": (1 + 0.09 * fast, 1 - 0.04 * fast, 0)}
    if body == "hop":
        k = K((19 / 24, 0), (27 / 24, 1, "lin"))
        pose("root", rot=4 - 7 * k, move=(0, -20 + 130 * math.sin(math.pi * k)))
        pose("head", rot=-3 + 5 * k)
        pose("arms", rot=9 - 13 * k)
        pose("coat_b", rot=12 - 26 * k)
        pose("coat_f", rot=-8 + 20 * k)
        return {}
    if t < 0.2:
        k = K((0, 0), (2 / 24, 1, "out"))
        pose("root", move=(-40 * k, -4 - 90 * k))
        pose("spine", rot=-5 * k)
        pose("chest", rot=-7 * k)
        pose("head", rot=8 * k)
        pose("shoulder_r", rot=-22 * k)
        pose("shoulder_l", rot=-30 * k)
        sway(t, pose, -6 * k)
        return {"show": ["grit"]}
    land = K((27 / 24, 1), (1.36, 0))
    pose("root", move=(0, -4 - 95 * land))
    pose("spine", rot=-4 * land)
    pose("chest", rot=-5 * land)
    pose("head", rot=6 * land)
    pose("shoulder_r", rot=-14 * land)
    pose("shoulder_l", rot=16 * land)
    sway(t, pose, spring(t, 27 / 24, 14, 2.4, 5), 1.0, 1 / 1.4, 16 * land)
    return {}


def body_of(t, plan):
    name = "stand"
    for start, body in plan:
        if t >= start - 1e-3:
            name = body
    return name


PLAN = {
    "skill": [(0, "stand"), (2 / 24, "dash"), *[((SPIN_FROM + i) / 24, SPIN[i % 5][0]) for i in range(SPIN_FRAMES)],
              ((SPIN_FROM + SPIN_FRAMES) / 24, "spin3"), (25 / 24, "hop"), (32 / 24, "stand")],
    "ult": [(0, "stand"), (8 / 24, "cut_high"), (14 / 24, "cut_low"), (20 / 24, "cut_back"), (26 / 24, "thrust"),
            (32 / 24, "sheath"), (51 / 24, "stand")],
    "attack": [(0, "stand"), (2 / 24, "dash"), (8 / 24, "feint"), (11 / 24, "thrust"), (19 / 24, "hop"), (27 / 24, "stand")],
}


def whirl(t, pose):
    """Два оборота: руки и плащ отстают от корпуса, к концу вращение замедляется."""
    i = round(t * 24) - SPIN_FROM
    k = i / SPIN_FRAMES
    pose("root", rot=2 * math.sin(2 * math.pi * k * 2), move=(0, 26 * math.sin(math.pi * k)))
    pose("arm_l", rot=4 - 8 * k)
    pose("arm_r", rot=4 - 8 * k)
    pose("coat_l", rot=-9 * math.sin(math.pi * k))
    pose("coat_r", rot=9 * math.sin(math.pi * k))
    return {"turn": SPIN[i % 5][1]}


def skill(t, pose):
    """Круговой удар, 1.6 с. Короткий разбег — два оборота с саблями в стороны, плащ колоколом — вышел в
    широкую стойку, клинки замерли — отскок."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["skill"])
    if body == "dash":
        k = K((2 / 24, 0), (7 / 24, 1, "lin"))
        pose("root", rot=-3 + 5 * k, move=(0, 26 * math.sin(math.pi * k)))
        pose("arms", rot=-4 + 7 * k)
        pose("coat", rot=8 - 18 * k)
        pose("coat2", rot=6 - 14 * k)
        pose("leg_f", rot=-14 + 22 * k)
        return {}
    if SPIN_FROM / 24 - 1e-3 <= t < (SPIN_FROM + SPIN_FRAMES) / 24 - 1e-3:
        return whirl(t, pose)
    if body == "spin3":
        out = K((17 / 24, 1), (0.84, 0, "out"))
        rest = K((0.86, 0), (1.04, 1))
        pose("chest", rot=-6 * out + spring(t, 0.74, 3, 2.6, 6))
        pose("head", rot=5 * out + 2 * rest)
        pose("arm_l", rot=14 * out + spring(t, 0.76, -5, 3, 6) - 3 * rest)
        pose("arm_r", rot=12 * out + spring(t, 0.76, -5, 3, 6))
        pose("coat_l", rot=20 * out + spring(t, 0.74, 14, 2.2, 3.5))
        pose("coat_r", rot=22 * out + spring(t, 0.74, 14, 2.2, 3.5))
        return {"stretch": (1 + 0.06 * out, 1 - 0.04 * out, 0)}
    if body == "hop":
        k = K((25 / 24, 0), (32 / 24, 1, "lin"))
        pose("root", rot=4 - 7 * k, move=(0, -20 + 120 * math.sin(math.pi * k)))
        pose("arms", rot=9 - 13 * k)
        pose("coat_b", rot=12 - 26 * k)
        pose("coat_f", rot=-8 + 20 * k)
        return {}
    k = K((0, 0), (2 / 24, 1, "out")) if t < 0.2 else K((32 / 24, 1), (1.56, 0))
    pose("root", move=(0, -4 - 90 * k))
    pose("spine", rot=-4 * k)
    pose("chest", rot=-6 * k)
    pose("head", rot=7 * k)
    pose("shoulder_r", rot=-18 * k)
    pose("shoulder_l", rot=(-24 if t < 0.2 else 14) * k)
    sway(t, pose, 0 if t < 0.2 else spring(t, 32 / 24, 14, 2.4, 5), 1.0, 1 / 1.6, 14 * k)
    return {"show": ["grit"] if t < 0.2 else []}


def cut(t, start, long=6 / 24):
    """Ход одного удара вальса: 0 — замах, 1 — клинок прошёл; дальше лёгкая отдача."""
    return keys(t, (start, 0), (start + 0.45 * long, 1, "in"), (start + long, 1.12, "out"))


def ult(t, pose):
    """Грозовой вальс, 2.4 с. Присел, сабли накрест (игра уносит его к врагам) — четыре разных удара по 0.25 с:
    сверху в прыжке, скользя с колена, уходя за спину, укол — дома вкладывает сабли в ножны, щелчок на 1.90."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["ult"])
    if body == "cut_high":
        k = cut(t, 8 / 24)
        pose("root", rot=5 - 9 * k, move=(0, 170 * (1 - min(k, 1))))
        pose("arms", rot=16 - 24 * k)
        pose("head", rot=6 - 9 * k)
        pose("cloak", rot=-14 + 22 * k)
        pose("coat", rot=-12 + 18 * k)
        return {"stretch": (1 - 0.03 * (1 - min(k, 1)), 1 + 0.05 * (1 - min(k, 1)), 0)}
    if body == "cut_low":
        k = cut(t, 14 / 24)
        pose("arm_d", rot=-5 + 6 * k)
        pose("arm_u", rot=8 - 12 * k)
        pose("chest", rot=5 - 6 * k)
        pose("coat", rot=14 - 20 * k)
        return {"slide": -150 * (1 - min(k, 1)) + 40 * max(0, k - 1), "stretch": (1.05 - 0.05 * min(k, 1), 0.97 + 0.03 * min(k, 1), 0)}
    if body == "cut_back":
        k = cut(t, 20 / 24)
        pose("root", rot=-4 + 6 * k, move=(0, 40 * math.sin(math.pi * min(k, 1))))
        pose("arm_b", rot=16 - 20 * k)
        pose("arm_f", rot=-9 + 11 * k)
        pose("head", rot=5 - 6 * k)
        pose("coat", rot=14 - 22 * k)
        return {"slide": -130 * (1 - min(k, 1))}
    if body == "thrust":
        k = cut(t, 26 / 24)
        pose("root", move=(-120 * (1 - min(k, 1)), 0))
        pose("arm_f", rot=9 * (1 - k))
        pose("arm_b", rot=-14 * (1 - k))
        pose("coat", rot=-14 * (1 - k))
        pose("coat2", rot=-10 * (1 - k))
        return {"stretch": (1.08 - 0.07 * min(k, 1), 0.97 + 0.03 * min(k, 1), 0)}
    if body == "sheath":
        push = K((1.42, 1), (1.84, 0.35), (1.90, 0, "in"))         # медленно вкладывает, в конце щелчок
        click = spring(t, 1.90, 4, 5, 9)
        calm = K((1.34, 1), (1.62, 0, "out"))
        pose("root", move=(0, -26 * calm))
        pose("chest", rot=-3 * calm + 0.5 * click)
        pose("head", rot=-5 * calm - 2 * K((1.90, 0), (2.1, 1)) + 0.6 * click)
        pose("arm_r", rot=-5 * push, move=(34 * push, 26 * push))
        pose("arm_l", rot=4 * push, move=(24 * push, 14 * push))
        pose("coat", rot=-12 * calm + spring(t, 1.36, -9, 1.6, 2.6))
        pose("coat_r", rot=-9 * calm + spring(t, 1.36, -8, 1.6, 2.6))
        return {}
    if t < 0.5:
        k = K((0, 0), (0.24, 1, "out"))
        pose("root", move=(-20 * k, -4 - 120 * k))
        pose("spine", rot=-6 * k)
        pose("chest", rot=-9 * k)
        pose("head", rot=8 * k)
        pose("shoulder_r", rot=46 * k)
        pose("fore_r", rot=62 * k)
        pose("hand_r", rot=60 * k)
        pose("shoulder_l", rot=-18 * k)
        pose("fore_l", rot=-58 * k)
        pose("hand_l", rot=-34 * k)
        sway(t, pose, -6 * k, 1.8, 1, 10 * k)
        return {"show": ["blink"] if t > 0.06 else [], "foot_l": (90 * k, 0, 0), "foot_r": (-70 * k, 0, 0)}
    back = K((2.12, 1), (2.36, 0))
    pose("root", move=(0, -4 - 20 * back))
    pose("shoulder_r", rot=24 * back)
    pose("fore_r", rot=30 * back)
    pose("shoulder_l", rot=-8 * back)
    pose("fore_l", rot=-26 * back)
    sway(t, pose, 0, 1, 1 / 2.4)
    return {}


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


SMEAR = {"skill": (SPIN_FROM, SPIN_FROM + SPIN_FRAMES)}  # кадры со смазом вращения (tools/sprites/smear.py)
CLIPS = {"idle": (3.0, 2, idle), "attack": (1.4, 1, attack, PLAN["attack"]), "skill": (1.6, 1, skill, PLAN["skill"]), "ult": (2.4, 1, ult, PLAN["ult"]),
         "hit": (0.9, 1, hit), "death": (1.8, 2, death), "victory": (2.0, 2, victory)}
