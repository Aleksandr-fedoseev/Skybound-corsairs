"""Тарас — грозовой кузнец. Все позы — цельные рисунки с костями (drawn.py), рукоять нарисована в руке, а цепь и
шар с грозовым ядром висят на её кольце и качаются сами (Chain, swing). Лицом вправо, движения тяжёлые."""
import math

from drawn import Part, drawn_body
from moves import drag, keys, spring, wave

VIEW = (-900, -560, 2700, 2640)
FLOOR = 2300
AT = (860, 2290)
BALL_RING, BALL_MID = (400, 1900), (400, 2205)     # ушко и середина шара в покое
BALL_SIZE = (2.25, 3.05)
LEN = 320                                           # цепь от кольца рукояти до ушка, px
CHAIN = (("arm_r", (345, 1405)), ("ball", (400, 1890)), LEN + 30, 1.15, 0.62)
SPARK = (0.30, 0.68, 1.0, 0.95)
TRAIL = (58, 1 / 270)                               # след шара: положений назад и шаг, с — без граней
STRANDS = ((0.0, 0.0), (0.12, 0.35), (0.22, 0.10), (0.36, 0.55), (0.46, 0.22), (0.60, 0.95), (0.70, 0.40), (0.82, 0.75), (0.90, 0.25), (1.0, 0.0))
STUB = {f"{n}_{s}": ((x, y), (x, y + 200), None) for s, x in (("r", 600), ("l", 1100)) for n, y in (("thigh", 1500), ("shin", 1800), ("foot", 2090))}
STUB["ball"] = (BALL_RING, BALL_MID, None)
BALL_FIT = ("ball", 0.65, ["ball"], {"from": ((756, 690), (756, 1415)), "to": (BALL_RING, BALL_MID)})


def smith(name, foot, at, waist, neck, ring, parts, bone="arm_r", scale=1.0):
    """Поза с кистенём: `ring` — кольцо рукояти на рисунке, `bone` — рука, которая её держит."""
    body = drawn_body(name, foot, at, waist, neck, parts, scale=scale, still=STUB, bend=(1, 1), extra=(BALL_FIT,))
    spot = (at[0] + (ring[0] - foot[0]) * scale, at[1] + (ring[1] - foot[1]) * scale)
    body.DEFAULT = (name, "ball")
    body.HANDLE = (bone, spot)
    body.BALL, body.BALL_SIZE = ("ball", bone, spot, BALL_RING, FLOOR), BALL_SIZE
    body.TRAILS = {"ball": ("ball", (400, 2000), (400, 2420), SPARK)}
    body.TRACK = {"ball": ("ball", BALL_MID)}
    return body


REST, SLACK = -90, 430  # в стойке шар висит перед ним на цепи такой длины
STAND = smith("stand3", (860, 2290), AT, (900, 1250), (930, 800), (1370, 940), {
    "cape": Part((480, 960), (80, 1300), [(10, 1240), (90, 1060), (330, 980), (490, 890), (440, 1060), (450, 1200), (520, 1300), (500, 1500), (380, 1450), (200, 1420), (50, 1460)]),
    "arm_l": Part((1130, 930), (1370, 1260), [(1090, 1030), (1200, 1010), (1310, 1150), (1480, 1150), (1480, 1370), (1300, 1370), (1180, 1250), (1070, 1190)]),
    "head": Part((930, 760), (940, 540), [(690, 460), (1090, 460), (1090, 760), (960, 795), (850, 745), (700, 740)]),
    "arm_r": Part((620, 900), (650, 1290), [(470, 960), (640, 890), (700, 1060), (640, 1170), (780, 1180), (1310, 860), (1320, 800), (1470, 800), (1470, 1030), (1340, 1020), (770, 1390), (560, 1470), (470, 1430), (550, 1290), (430, 1170), (390, 1080)]),
})
BODIES = {
    "swing": smith("swing", (735, 2285), AT, (810, 1290), (850, 860), (745, 430), {
        "cape": Part((500, 1030), (90, 1380), [(20, 1360), (110, 1110), (380, 1050), (530, 970), (540, 1200), (480, 1450), (220, 1480), (50, 1520)]),
        "arm_l": Part((1060, 960), (1400, 1290), [(1020, 1060), (1150, 1010), (1300, 1160), (1520, 1250), (1510, 1440), (1280, 1420), (1080, 1270)]),
        "head": Part((850, 830), (880, 600), [(610, 620), (780, 530), (1020, 530), (1020, 820), (900, 865), (780, 805), (630, 750)]),
        "arm_r": Part((560, 830), (430, 560), [(240, 500), (400, 420), (700, 350), (820, 360), (820, 500), (550, 590), (510, 700), (565, 820), (520, 970), (290, 930), (280, 700), (220, 630)]),
    }),
    "slam": smith("slam", (740, 2245), AT, (830, 1340), (930, 940), (1435, 1550), {
        "cape": Part((780, 850), (100, 750), [(20, 860), (50, 690), (300, 530), (490, 580), (770, 730), (700, 880), (640, 1000), (420, 1150), (190, 1100), (170, 880)]),
        "arm_l": Part((1130, 850), (1400, 920), [(1130, 730), (1300, 760), (1480, 870), (1410, 1030), (1280, 960), (1140, 970)]),
        "head": Part((960, 900), (1000, 680), [(730, 690), (880, 580), (1140, 580), (1140, 900), (1000, 945), (860, 865), (730, 800)]),
        "arm_r": Part((770, 1000), (1250, 1430), [(780, 1200), (960, 1120), (1180, 1290), (1350, 1410), (1540, 1480), (1540, 1660), (1370, 1620), (1180, 1550), (920, 1370), (790, 1300)]),
    }),
    "run": smith("run", (280, 2265), (240, 2290), (920, 1290), (1000, 880), (135, 1430), {
        "cape": Part((620, 830), (100, 920), [(10, 1040), (30, 870), (170, 740), (560, 780), (640, 900), (460, 1000), (490, 1370), (420, 1410), (150, 1130)]),
        "leg_f": Part((1080, 1560), (1200, 1680), [(1080, 1520), (1260, 1530), (1320, 1660), (1200, 1810), (1070, 1910), (1060, 2150), (870, 2100), (800, 1920), (880, 1830), (1000, 1700)], "root", 60),
        "arm_l": Part((1220, 1000), (1400, 1350), [(1200, 1060), (1320, 1030), (1430, 1190), (1511, 1290), (1500, 1450), (1340, 1430), (1220, 1260)]),
        "head": Part((1010, 850), (1040, 620), [(770, 630), (960, 530), (1200, 530), (1200, 850), (1060, 895), (940, 835), (790, 750)]),
        "arm_r": Part((680, 870), (330, 1250), [(400, 870), (560, 860), (700, 960), (620, 1080), (510, 1170), (440, 1370), (250, 1430), (180, 1520), (50, 1500), (50, 1350), (250, 1270), (300, 1080)]),
    }),
    "back": smith("back", (345, 2285), (340, 2290), (890, 1250), (900, 800), (430, 722), {
        "cape": Part((470, 1000), (90, 1400), [(40, 1420), (90, 1150), (330, 1040), (480, 910), (475, 1100), (480, 1240), (560, 1290), (530, 1520), (300, 1520), (50, 1570)]),
        "leg_f": Part((1120, 1500), (1180, 1950), [(1060, 1480), (1300, 1470), (1370, 1620), (1240, 1800), (1290, 2160), (1090, 2170), (950, 2000), (1040, 1820), (1080, 1700)], "root", 60),
        "arms": Part((850, 960), (520, 760), [(370, 640), (530, 690), (740, 860), (880, 940), (1000, 1050), (1200, 1020), (1330, 990), (1320, 1180), (1140, 1270), (900, 1180), (700, 1140), (480, 1250), (430, 1080), (560, 1050), (680, 1000), (620, 890), (440, 800), (360, 760)]),
        "head": Part((880, 770), (900, 560), [(580, 580), (770, 470), (1050, 470), (1050, 760), (920, 805), (800, 745), (610, 735)]),
    }, "arms"),
    "guard": smith("guard2", (790, 2305), AT, (850, 1290), (880, 850), (1165, 440), {
        "cape": Part((510, 1000), (110, 1450), [(40, 1400), (100, 1190), (360, 1060), (490, 900), (480, 1100), (540, 1180), (540, 1480), (300, 1500), (50, 1600)]),
        "head": Part((870, 820), (890, 600), [(630, 620), (770, 490), (1000, 490), (1000, 690), (900, 835), (780, 765)]),
        "arms": Part((820, 980), (1000, 700), [(540, 960), (780, 890), (930, 760), (1040, 560), (1060, 370), (1250, 370), (1250, 510), (1090, 820), (1290, 1000), (1270, 1180), (1110, 1160), (940, 1090), (830, 1220), (730, 1170), (760, 1090), (560, 1180), (450, 1100)]),
    }, "arms"),
    "kneel": smith("kneel", (750, 2110), AT, (860, 1420), (960, 1000), (840, 1840), {
        "head": Part((960, 980), (1040, 760), [(770, 700), (930, 630), (1240, 630), (1240, 960), (1080, 1025), (940, 965), (810, 835)]),
        "arm_r": Part((520, 1000), (560, 1650), [(360, 1150), (620, 1150), (630, 1560), (700, 1690), (920, 1780), (900, 1930), (750, 1880), (550, 1750), (300, 1640), (310, 1510), (400, 1480)]),
    }),
    "win": smith("win2", (900, 2270), AT, (830, 1230), (870, 780), (1185, 490), {
        "cape": Part((560, 1030), (110, 1300), [(50, 1380), (70, 1140), (250, 1040), (390, 1020), (430, 1200), (560, 1200), (645, 1060), (570, 1480), (470, 1480), (290, 1370)]),
        "head": Part((880, 760), (870, 560), [(640, 640), (750, 450), (1000, 450), (985, 640), (940, 745), (880, 785), (770, 745), (650, 710)], soft=30),
        "arm_l": Part((1080, 990), (1040, 660), [(990, 630), (1100, 600), (1210, 750), (1360, 890), (1360, 1050), (1220, 1110), (1080, 1000), (1120, 860), (1020, 740)]),
    }, "chest"),
    "pull": smith("pull", (920, 2285), (820, 2290), (830, 1290), (690, 850), (1390, 1150), {
        "cape": Part((470, 1000), (110, 1600), [(50, 1500), (230, 1250), (420, 1010), (505, 1060), (505, 1570), (300, 1640), (180, 1620), (140, 1750), (70, 1710)]),
        "head": Part((660, 800), (650, 600), [(420, 720), (530, 530), (790, 530), (790, 790), (700, 845), (600, 815), (460, 810)]),
        "arms": Part((820, 1050), (1200, 1190), [(620, 1140), (800, 1080), (1000, 1000), (1160, 990), (1270, 1070), (1470, 1060), (1470, 1230), (1280, 1290), (1060, 1350), (840, 1340), (630, 1250)], soft=60),
    }, "arms"),
    "lift": smith("lift", (840, 2275), AT, (930, 1250), (800, 840), (893, 428), {
        "cape": Part((560, 980), (100, 1400), [(30, 1400), (80, 1150), (330, 1030), (560, 890), (630, 1060), (560, 1500), (280, 1500), (50, 1530)]),
        "head": Part((800, 800), (780, 600), [(510, 700), (670, 510), (900, 500), (915, 690), (860, 805), (720, 765), (550, 790)]),
        "arms": Part((800, 880), (1100, 560), [(830, 830), (900, 730), (1040, 600), (940, 530), (840, 490), (810, 360), (970, 360), (1180, 500), (1340, 550), (1410, 700), (1320, 760), (1320, 990), (1140, 1000), (1000, 900), (870, 970)]),
    }, "arms"),
    "quake": smith("quake", (800, 2095), AT, (870, 1450), (960, 980), (1040, 2155), {
        "cape": Part((520, 1150), (100, 1700), [(50, 1620), (100, 1410), (380, 1200), (525, 1060), (525, 1300), (480, 1710), (240, 1750), (170, 1880), (70, 1830)]),
        "head": Part((960, 960), (1000, 760), [(710, 780), (850, 670), (1150, 670), (1150, 1000), (1020, 1035), (880, 935), (730, 890)]),
        "arms": Part((830, 1250), (1000, 2000), [(560, 1300), (760, 1320), (900, 1470), (1100, 1350), (1190, 1400), (1020, 1640), (1130, 2230), (950, 2250), (850, 1800), (710, 1730)]),
    }, "arms"),
}
HEEL, AXIS, BEND, tune = STAND.HEEL, STAND.AXIS, STAND.BEND, STAND.tune
BONES, PIECES, DEFAULT, TRAILS, TRACK, BALL, HANDLE = STAND.BONES, STAND.PIECES, STAND.DEFAULT, STAND.TRAILS, STAND.TRACK, STAND.BALL, STAND.HANDLE


def orbit(phi, radius, flat=0.28, lift=270):
    """Шар кругом над головой: угол на круге → (угол, длина) цепи от кольца. Круг сплющен и поднят, шар всегда на виду."""
    x, y = radius * math.cos(math.radians(phi)), radius * flat * math.sin(math.radians(phi)) + lift
    return math.degrees(math.atan2(y, x)), math.hypot(x, y)


def idle(t, pose):
    """Стойка, 3 с по кругу: тяжёлое дыхание плечами, шар качается на цепи, кулак поигрывает."""
    s = t / 3.0
    breath = 0.5 - 0.5 * math.cos(2 * math.pi * s)
    late = 0.5 - 0.5 * math.cos(2 * math.pi * (s - 0.1))
    pose("root", rot=0.5 * wave(s, 1, 0.2))
    pose("chest", rot=-0.9 * wave(s, 1, 0.1), move=(0, 7 * breath), scale=(1 + 0.014 * breath, 1 + 0.010 * breath))
    pose("head", rot=1.6 * wave(s, 1, 0.3), move=(0, 2 * late))
    pose("arm_r", rot=1.4 * wave(s, 1, 0.35), move=(0, 4 * breath))
    pose("arm_l", rot=-2.6 * late + 1.2 * wave(s, 2, 0.2), move=(0, 5 * breath))
    pose("cape", rot=3.0 * wave(s, 1, 0.25) + 1.2 * wave(s, 2, 0.1))
    return {"swing": (REST + 3.5 * wave(s, 1, 0.45), SLACK)}


HIT = 1.0  # шар падает на врага


def dragged(t, start, end):
    """Шар в разбеге: из стойки уходит под ним назад и волочится сзади."""
    return (keys(t, (0, REST), (start, -150, "in")), SLACK) if t < start else (keys(t, (start, 238), (end, 202, "out")), LEN * 1.05)


def whirling(t, pose, start, end, phi, radius):
    """Раскрутка над головой: рука и корпус описывают малый круг вслед за шаром."""
    k = keys(t, (start, 0), (end, 1, "lin"))
    turn = math.radians(phi)
    pose("root", rot=1.6 * math.cos(turn), move=(-16 * math.cos(turn), 0))
    pose("chest", rot=2.4 * math.cos(turn) + 2 * k)
    pose("head", rot=-1.8 * math.cos(turn))
    pose("arm_r", rot=4 * math.cos(turn), move=(12 * math.cos(turn), 7 * math.sin(turn)))
    pose("arm_l", rot=5 - 9 * k)
    pose("cape", rot=-8 + 12 * k + 4 * math.sin(turn))
    return {"swing": orbit(phi, radius)}


def attack(t, pose):
    """Цепной кистень, 2.2 с. Рванул с места, шар волочится сзади (игра ведёт его к цели 0.125–0.42) — раскрутил
    над головой, два с лишним оборота — обрушил на 1.00, палуба вздрогнула — отошёл спиной вперёд."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["attack"])
    x = {"trail": {"ball": K((0.54, 0), (0.62, 0.9), (22 / 24, 1), (HIT, 1), (HIT + 0.12, 0))}}
    if body == "run":
        return x | running(t, pose, 3 / 24, 10 / 24) | {"swing": dragged(t, 3 / 24, 10 / 24)}
    if body == "swing":
        phi = K((10 / 24, 180), (14 / 24, 40, "in"), (22 / 24, -640, "lin"))
        return x | whirling(t, pose, 10 / 24, 22 / 24, phi, K((10 / 24, 330), (18 / 24, 450)))
    if body == "slam":
        drop = K((22 / 24, 0), (HIT, 1, "in"))
        thud = spring(t, HIT, 1, 5, 8)
        heave = K((1.24, 0), (33 / 24, 1))
        pose("root", rot=5 * (1 - drop) + 1.5 * heave, move=(-90 * (1 - drop), -14 * thud))
        pose("chest", rot=9 * (1 - drop) - 2.5 * thud + 3 * heave)
        pose("head", rot=-5 * (1 - drop) + 3 * thud - 2 * heave)
        pose("arm_r", rot=7 * (1 - drop) - 2 * thud + 4 * heave)
        pose("arm_l", rot=-14 * (1 - drop) + 5 * thud)
        pose("cape", rot=-22 * (1 - drop) + spring(t, HIT, 16, 1.9, 3) + 8 * heave)
        fast = K((22 / 24, 1), (HIT + 0.09, 0))
        return x | {"swing": (K((22 / 24, 82), (HIT, -28, "in"), (1.3, -34)), LEN * K((22 / 24, 1.3), (HIT, 1.12, "in"))),
                    "stretch": (1 + 0.05 * fast, 1 - 0.05 * fast, 0)}
    if body == "back":
        return x | stepping(t, pose, 33 / 24, 42 / 24)
    if t > 1:
        return x | settling(t, pose, 42 / 24)
    k = K((0, 0), (3 / 24, 1, "out"))
    pose("chest", rot=3 * k)
    pose("head", rot=-3 * k)
    pose("arm_l", rot=8 * k)
    return x | {"swing": dragged(t, 3 / 24, 10 / 24), "stretch": (1 + 0.02 * k, 1 - 0.04 * k, 0)}


TUGS = (0.85, 1.05, 1.22)  # рывки цепи; те же секунды — в data/drain.json


def skill(t, pose):
    """Вытянуть силы, 2.15 с. Разбег — оборот над головой — метнул шар, цепь обвила врага (0.71) — упёрся
    каблуками и трижды рвёт на себя, сила течёт по цепи (рисует игра) — отступил."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["skill"])
    tug = max(keys(t, (a - 0.07, 0), (a, 1, "out"), (a + 0.15, 0.15), (a + 0.3, 0)) for a in TUGS)
    x = {"trail": {"ball": K((0.46, 0), (0.52, 0.9), (17 / 24, 0.9), (0.80, 0))}}
    if body == "run":
        return x | running(t, pose, 3 / 24, 9 / 24) | {"swing": dragged(t, 3 / 24, 9 / 24)}
    if body == "swing":
        return x | whirling(t, pose, 9 / 24, 15 / 24, K((9 / 24, 180), (15 / 24, -280, "lin")), 400)
    if body == "slam":
        k = K((15 / 24, 0), (17 / 24, 1, "in"))
        pose("root", rot=5 * (1 - k), move=(-60 * (1 - k), 0))
        pose("chest", rot=8 * (1 - k) + 3)
        pose("arm_r", rot=5 * (1 - k) + 9)
        pose("arm_l", rot=-10 * (1 - k))
        pose("head", rot=-3)
        pose("cape", rot=-18 * (1 - k))
        return x | {"swing": (K((15 / 24, 82), (17 / 24, 4, "in")), LEN * 1.15)}
    if body == "pull":
        pose("root", rot=2.5 * tug, move=(-46 * tug, 0))
        pose("chest", rot=3 * tug)
        pose("head", rot=-3 * tug)
        pose("arms", rot=2 * tug, move=(-30 * tug, 6 * tug))
        pose("cape", rot=7 * tug + spring(t, 0.75, -10, 1.8, 3))
        return x | {"swing": (2 - 2 * tug, LEN * (1.08 + 0.10 * tug)), "stretch": (1 + 0.02 * tug, 1 - 0.02 * tug, 0)}
    if body == "back":
        return x | stepping(t, pose, 32 / 24, 41 / 24)
    if t > 1:
        return x | settling(t, pose, 41 / 24)
    k = K((0, 0), (3 / 24, 1, "out"))
    pose("chest", rot=3 * k)
    pose("head", rot=-3 * k)
    return x | {"swing": dragged(t, 3 / 24, 9 / 24), "stretch": (1 + 0.02 * k, 1 - 0.04 * k, 0)}


SMASH = 28 / 24  # шар бьёт в палубу


def ult(t, pose):
    """Грозовые оковы, 2.7 с. Вскинул рукоять двумя руками, шар раскручивает над ним грозу всё быстрее — рухнул
    на колено, шар проломил доски (1.12), молнии-цепи бегут к врагам — держит, тяжело поднялся."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["ult"])
    x = {"trail": {"ball": K((0.20, 0), (0.34, 0.8), (1.0, 1), (SMASH, 0.8), (SMASH + 0.12, 0))}}
    if body == "lift":
        k = K((4 / 24, 0), (1.0, 1))
        phi = K((4 / 24, 200), (12 / 24, 20, "in"), (27 / 24, -1020, "lin"))
        turn = math.radians(phi)
        pose("root", rot=1.5 * math.cos(turn) * k)
        pose("chest", rot=-3 + 5 * k + 1.5 * math.cos(turn) * k)
        pose("head", rot=3 - 6 * k)
        pose("arms", rot=-5 + 7 * k + 2 * math.cos(turn) * k, move=(8 * math.cos(turn) * k, 8 * math.sin(turn) * k))
        pose("cape", rot=-6 * k - 5 * k * math.sin(2 * math.pi * 3 * t))
        return x | {"swing": orbit(phi, 320 + 190 * k), "stretch": (1 - 0.015 * k, 1 + 0.03 * k, 0)}
    if body == "quake":
        thud = K((SMASH - 0.05, 1), (SMASH, 1), (1.30, -0.25, "out"), (1.46, 0.1), (1.6, 0))
        hold = K((1.3, 0), (1.7, 1), (2.0, 1), (2.17, 0.5))
        pose("chest", rot=-4 * thud - 1.5 * hold)
        pose("head", rot=-5 * thud + 6 * hold)
        pose("arms", rot=1.5 * thud)
        pose("cape", rot=spring(t, SMASH, -20, 1.7, 2.6))
        return x | {"swing": (K((27 / 24, 60), (SMASH, 14, "in")), LEN * 0.9), "stretch": (1 + 0.06 * max(thud, 0), 1 - 0.08 * max(thud, 0), 0)}
    if t < 0.3:
        k = K((0, 0), (4 / 24, 1, "out"))
        pose("chest", rot=-3 * k)
        pose("head", rot=3 * k)
        pose("arm_r", rot=10 * k)
        pose("arm_l", rot=-8 * k)
        return x | {"swing": (REST - 30 * k, SLACK), "stretch": (1 + 0.02 * k, 1 - 0.05 * k, 0)}
    return x | settling(t, pose, 53 / 24)


def hit(t, pose):
    """Попадание, 0.9 с: тяжёлого только качнуло — плечо назад, шар мотнулся на цепи, набычился."""
    K = lambda *p: keys(t, *p)
    k = K((0, 0), (0.07, 1, "out"), (0.22, 0.7), (0.80, 0))
    lag = K((0.02, 0), (0.13, 1, "out"), (0.32, -0.4), (0.50, 0.2), (0.68, 0))
    pose("root", rot=2.5 * k)
    pose("chest", rot=6 * lag + 2 * k)
    pose("head", rot=-9 * lag)
    pose("arm_l", rot=14 * lag)
    pose("arm_r", rot=-7 * lag)
    pose("cape", rot=-14 * lag)
    return {"slide": -95 * k, "swing": (REST - 24 * lag + spring(t, 0.2, 12, 1.6, 3), SLACK), "stretch": (1 - 0.02 * k, 1 - 0.02 * k, 0)}


def guard(t, pose):
    """Блок, 0.75 с: наручи накрест перед лицом, шар качнуло, его чуть протащило назад."""
    K = lambda *p: keys(t, *p)
    push = K((0.10, 0), (0.18, 1, "out"), (0.4, 0.8), (0.72, 0))
    x = {"slide": -60 * push, "swing": (REST - 12 * push + spring(t, 0.16, 10, 1.8, 3), LEN * 0.8), "z": {"ball": -0.2}, "chain_z": -0.15}
    if body_of(t, PLAN["guard"]) == "guard":
        jolt = K((0.10, 0), (0.15, 1, "out"), (0.34, 0.2), (0.54, 0))
        up = K((0.04, 0), (0.12, 1, "out"))
        pose("chest", rot=-3 * (1 - up) + 4 * jolt)
        pose("arms", rot=-6 * (1 - up) + 4 * jolt)
        pose("head", rot=-3 * jolt)
        pose("cape", rot=spring(t, 0.13, -12, 2.0, 3.5))
        return x
    return x | settling(t, pose, 13 / 24)


def wounded(t, pose):
    """Раненая стойка, 3 с по кругу: на колене, шар лежит рядом, плечи ходят."""
    s = t / 3.0
    b = (0.5 - 0.5 * math.cos(4 * math.pi * s)) ** 0.8
    pose("chest", rot=1.4 - 2.4 * b, move=(0, 6 * b), scale=(1 + 0.016 * b, 1 + 0.012 * b))
    pose("head", rot=-1.6 + 3 * b + 1.2 * wave(s, 1, 0.2), move=(0, 3 * b))
    pose("arm_r", rot=0.8 * b)
    return {"swing": (-6, LEN * 0.8)}


def death(t, pose):
    """Поражение, 2.0 с: пошатнулся, шар рухнул, следом сам на колено — голова опускается."""
    K = lambda *p: keys(t, *p)
    if body_of(t, PLAN["death"]) == "stand":
        hurt = K((0, 0), (0.14, 1, "out"), (0.40, 0.6), (0.54, 0.9))
        sink = K((0.30, 0), (0.54, 1, "in"))
        pose("root", rot=4 * hurt)
        pose("chest", rot=8 * hurt - 16 * sink)
        pose("head", rot=-9 * hurt - 8 * sink)
        pose("arm_l", rot=16 * hurt)
        pose("arm_r", rot=-10 * hurt)
        pose("cape", rot=-12 * hurt + 10 * sink)
        return {"slide": -90 * hurt, "swing": (REST - 20 * hurt, SLACK), "stretch": (1 + 0.06 * sink, 1 - 0.16 * sink, 0)}
    thud = K((0.54, 1), (0.70, -0.25, "out"), (0.86, 0.1), (1.0, 0))
    slump = K((0.66, 0), (1.30, 0.8, "out"), (1.9, 1))
    pose("chest", rot=-5 * thud - 6 * slump, move=(0, -8 * slump))
    pose("head", rot=-7 * thud - 13 * slump, move=(5 * slump, -14 * slump))
    pose("arm_r", rot=-2 * slump)
    return {"slide": -90 * K((0.54, 1), (0.9, 0)), "swing": (K((0.54, -50), (0.70, -6, "in")), LEN * 0.8),
            "stretch": (1 + 0.05 * max(thud, 0), 1 - 0.07 * max(thud, 0) - 0.02 * slump, 0)}


def victory(t, pose):
    """Победа, 3 с по кругу: рукоять на плече, шар покачивается за спиной, довольно подкручивает ус."""
    s = t / 3.0
    b = 0.5 - 0.5 * math.cos(4 * math.pi * s)
    twirl = math.sin(2 * math.pi * 3 * s) * (0.5 + 0.5 * math.sin(2 * math.pi * s))
    pose("root", rot=0.7 * wave(s, 1))
    pose("chest", rot=-1.2 * wave(s, 1, 0.1), move=(0, 7 * b), scale=(1 + 0.012 * b, 1 + 0.008 * b))
    pose("head", rot=2 + 1.6 * wave(s, 1, 0.25))
    pose("arm_l", rot=1.5 * twirl, move=(4 * twirl, 6 * twirl))
    pose("cape", rot=4 * wave(s, 1, 0.25) + 1.5 * wave(s, 2))
    return {"swing": (-90 + 7 * wave(s, 1, 0.4), LEN * 0.6), "z": {"ball": -0.15}, "chain_z": -0.1}


def entry(t, pose):
    """Выход, 1.6 с: рухнул с рея на колено, шар врезался рядом, доски охнули — поднялся."""
    K = lambda *p: keys(t, *p)
    if body_of(t, PLAN["entry"]) == "lift":
        pose("root", move=(0, K((0, 520), (0.42, 0, "in"))))
        pose("cape", rot=-26 + 6 * wave(t, 5))
        pose("chest", rot=-3)
        return {"swing": (K((0, 215), (0.42, 170)), LEN * 0.8), "stretch": (0.97, 1.04, 0)}
    if body_of(t, PLAN["entry"]) == "quake":
        thud = K((0.42, 1), (0.62, -0.2, "out"), (0.78, 0))
        pose("chest", rot=-5 * thud)
        pose("head", rot=-6 * thud + 8 * K((0.7, 0), (0.95, 1)))
        pose("cape", rot=spring(t, 0.42, -24, 1.7, 2.8))
        return {"swing": (14, LEN * 0.9), "stretch": (1 + 0.06 * max(thud, 0), 1 - 0.09 * max(thud, 0), 0)}
    return settling(t, pose, 1.0)


def running(t, pose, start, end):
    """Тяжёлый разбег: два шага, корпус вперёд, плащ сзади."""
    k = keys(t, (start, 0), (end, 1, "lin"))
    step = abs(math.sin(2 * math.pi * k))
    pose("root", rot=-2 + 4 * k, move=(0, 40 * step))
    pose("chest", rot=-3 * step)
    pose("head", rot=4 * step)
    pose("arm_r", rot=-5 + 9 * k)
    pose("arm_l", rot=10 - 20 * k)
    pose("cape", rot=8 - 14 * k + 4 * wave(t, 6))
    pose("leg_f", rot=-12 + 20 * k)
    return {"stretch": (1 + 0.04 * step, 1 - 0.03 * step, -6)}


def stepping(t, pose, start, end):
    """Тяжёлый отход: два шага спиной вперёд, игра ведёт его домой."""
    k = keys(t, (start, 0), (end, 1, "lin"))
    step = abs(math.sin(2 * math.pi * k))
    pose("root", rot=2 - 3 * k, move=(0, 34 * step))
    pose("chest", rot=2 * step)
    pose("arms", rot=2 - 4 * k)
    pose("leg_f", rot=10 - 20 * k)
    pose("cape", rot=10 - 6 * k)
    # Рукоять на плече: шар висит за спиной.
    return {"swing": (258 + 14 * k + 8 * math.sin(4 * math.pi * k), LEN * 0.9), "z": {"ball": -0.15}, "chain_z": -0.1}


def settling(t, pose, start):
    """Вернулся в стойку: осел и выпрямился."""
    k = keys(t, (start, 1), (start + 0.30, 0))
    pose("chest", rot=-3 * k)
    pose("head", rot=4 * k)
    pose("arm_r", rot=-6 * k)
    pose("arm_l", rot=8 * k)
    pose("cape", rot=spring(t, start, 12, 1.6, 2.4))
    return {"swing": (REST + spring(t, start, 22, 1.3, 2.2), SLACK), "z": {}, "stretch": (1 + 0.02 * k, 1 - 0.04 * k, 0)}


def body_of(t, plan):
    name = "stand"
    for start, body in plan:
        if t >= start - 1e-3:
            name = body
    return name


PLAN = {
"skill": [(0, "stand"), (3 / 24, "run"), (9 / 24, "swing"), (15 / 24, "slam"), (18 / 24, "pull"), (32 / 24, "back"), (41 / 24, "stand")],
    "ult": [(0, "stand"), (4 / 24, "lift"), (27 / 24, "quake"), (53 / 24, "stand")],
    "guard": [(0, "stand"), (1 / 24, "guard"), (13 / 24, "stand")],
    "wounded": [(0, "kneel")],
    "victory": [(0, "win")],
    "death": [(0, "stand"), (13 / 24, "kneel")],
    "entry": [(0, "lift"), (10 / 24, "quake"), (1.0, "stand")],
    "attack": [(0, "stand"), (3 / 24, "run"), (10 / 24, "swing"), (22 / 24, "slam"), (33 / 24, "back"), (42 / 24, "stand")],
}
CLIPS = {"skill": (2.15, 1, skill, PLAN["skill"]), "ult": (2.75, 1, ult, PLAN["ult"]), "hit": (0.9, 1, hit), "guard": (0.75, 1, guard, PLAN["guard"]),
         "wounded": (3.0, 2, wounded, PLAN["wounded"]), "death": (2.0, 1, death, PLAN["death"]), "victory": (3.0, 2, victory, PLAN["victory"]),
         "entry": (1.6, 1, entry, PLAN["entry"]), "idle": (3.0, 2, idle), "attack": (2.2, 1, attack, PLAN["attack"])}
