"""Мэй в боевом варианте костюма. Стойка — кукла из частей (mei.py), сильные действия — цельные рисунки поз
с костями (drawn.py): замах, бросок, бинт, колба, вихрь, блок, пируэт, колено, победа. Лицом влево."""
import math

from drawn import Part, drawn_body
from heroes import mei as M
from moves import drag, keys, spring, wave

VIEW = (-760, -600, 2270, 2700)
HEEL, AXIS, BEND = M.HEEL, M.AXIS, M.BEND
BONES, PIECES, DEFAULT, TRAILS, tune = M.BONES, M.PIECES, M.DEFAULT, M.TRAILS, M.tune
raised, sway = M.raised, M.sway
TRACK = M.TRACK

BODIES = {
    "throw1": drawn_body("throw1", (920, 2630), (900, 2600), (720, 1140), (800, 560), {
        "head": Part((800, 545), (780, 200), [(540, 80), (1080, 80), (1080, 500), (900, 520), (760, 520), (600, 550), (540, 420)]),
        "cape": Part((960, 660), (1290, 1000), [(930, 800), (1180, 745), (1390, 900), (1330, 1070), (1050, 1080), (900, 1000)]),
        "bag": Part((1090, 1110), (1190, 1400), [(960, 1150), (1200, 1080), (1420, 1250), (1420, 1430), (1080, 1570), (965, 1480)], "root"),
        "arm_f": Part((530, 840), (100, 1100), [(20, 1010), (250, 900), (480, 780), (560, 860), (400, 1070), (330, 1130), (150, 1220), (20, 1200)]),
        "arm_b": Part((960, 650), (1270, 700), [(1050, 560), (1170, 500), (1170, 60), (1450, 60), (1450, 560), (1330, 780), (1080, 770)], soft=70),
        "fore_b": Part((1270, 690), (1290, 300), [(1170, 580), (1170, 60), (1450, 60), (1450, 600), (1240, 620)], "arm_b", 70),
        "knee": Part((560, 1430), (420, 1720), [(310, 1500), (720, 1530), (540, 1760), (780, 2100), (780, 2350), (520, 2460), (500, 2300), (310, 1800)], "root", 70),
    }, track={"flask": ("fore_b", (1290, 280))}, still=M.BONES),
    "throw2": drawn_body("throw2", (870, 2500), (800, 2600), (770, 1330), (740, 830), {
        "head": Part((740, 790), (700, 460), [(490, 420), (950, 420), (950, 750), (840, 760), (720, 800), (510, 840)]),
        "cape": Part((900, 790), (1390, 900), [(980, 740), (1250, 730), (1420, 840), (1420, 1020), (1130, 880), (980, 840)], soft=70),
        "bag": Part((1110, 1220), (1250, 1500), [(1030, 1290), (1200, 1180), (1420, 1370), (1340, 1570), (1120, 1630), (1035, 1500)], "root"),
        "arm_f": Part((570, 910), (60, 1040), [(0, 940), (200, 900), (540, 870), (600, 980), (320, 1080), (120, 1180), (0, 1180)]),
        "arm_b": Part((940, 900), (1400, 1160), [(960, 860), (1120, 880), (1330, 1010), (1510, 1080), (1510, 1220), (1320, 1260), (1100, 1090), (940, 980)]),
    }, track={"flask": ("arm_f", (90, 1050))}, still=M.BONES),
    "band1": drawn_body("band1", (740, 2620), (760, 2600), (760, 1170), (780, 580), {
        "head": Part((770, 555), (700, 200), [(490, 110), (1000, 110), (1000, 520), (880, 540), (780, 505), (700, 600), (510, 620)]),
        "cape": Part((1010, 620), (1290, 1000), [(1040, 640), (1130, 680), (1340, 940), (1310, 1080), (1180, 1070), (1090, 1000), (1090, 760)]),
        "bag": Part((1100, 1140), (1200, 1400), [(1000, 1180), (1200, 1110), (1430, 1290), (1430, 1440), (1100, 1580), (1005, 1490)], "root"),
        "arm_b": Part((1010, 960), (660, 800), [(600, 750), (700, 750), (880, 830), (1070, 900), (1060, 1040), (860, 1020), (650, 990)]),
        "arm_f": Part((570, 970), (340, 740), [(240, 630), (400, 630), (430, 780), (500, 850), (570, 890), (630, 960), (560, 1070), (400, 1020), (250, 870)]),
    }, track={"flask": ("arm_f", (340, 740))}, still=M.BONES),
    "band2": drawn_body("band2", (780, 2590), (760, 2600), (760, 1140), (800, 560), {
        "head": Part((800, 545), (800, 180), [(560, 90), (1070, 90), (1070, 510), (900, 525), (800, 500), (680, 580), (580, 530)]),
        "cape": Part((1020, 620), (1350, 980), [(1080, 640), (1190, 670), (1420, 870), (1390, 1050), (1130, 1060), (1120, 800)]),
        "bag": Part((1090, 1130), (1200, 1400), [(980, 1180), (1200, 1100), (1420, 1270), (1420, 1430), (1070, 1570), (1003, 1490)], "root", 24),
        "arm_b": Part((1080, 900), (830, 1150), [(680, 1030), (900, 1000), (1030, 930), (1140, 960), (1050, 1140), (960, 1290), (690, 1190)], soft=60),
        "arm_f": Part((550, 900), (100, 690), [(30, 600), (230, 600), (400, 730), (560, 830), (600, 930), (500, 1020), (350, 940), (240, 860), (30, 770)]),
    }, track={"flask": ("arm_f", (120, 690))}, still=M.BONES),
    "ult1": drawn_body("ult1", (720, 2620), (770, 2600), (700, 1290), (880, 780), {
        "head": Part((880, 770), (880, 480), [(725, 430), (1080, 430), (1080, 830), (960, 800), (880, 775), (765, 770), (720, 640)]),
        "cape": Part((970, 810), (1150, 1230), [(1000, 830), (1090, 950), (1230, 1180), (1160, 1310), (900, 1270), (900, 1060)]),
        "bag": Part((970, 1310), (1060, 1550), [(870, 1350), (1080, 1280), (1260, 1440), (1260, 1570), (960, 1690), (860, 1630)], "root"),
        "arms": Part((760, 900), (470, 330), [(270, 20), (630, 20), (650, 480), (700, 630), (800, 750), (840, 900), (640, 860), (480, 810), (370, 600), (280, 440)], soft=70),
    }, scale=1.15, track={"flask": ("arms", (470, 330))}, still=M.BONES),
    "ult2": drawn_body("ult2", (680, 2615), (760, 2600), (740, 1140), (800, 550), {
        "cape_l": Part((610, 640), (360, 960), [(500, 640), (540, 720), (550, 1050), (450, 1040), (280, 1050), (280, 850)], soft=30),
        "cape_r": Part((1010, 670), (1370, 900), [(1060, 710), (1180, 600), (1430, 730), (1450, 990), (1200, 1030), (1000, 1010)]),
        "head": Part((800, 535), (800, 160), [(550, 80), (1150, 80), (1150, 440), (920, 520), (800, 495), (640, 565), (560, 490)]),
        "bag": Part((1090, 1130), (1200, 1400), [(980, 1180), (1200, 1100), (1420, 1270), (1420, 1430), (1070, 1570), (1003, 1490)], "root", 24),
        "arm_l": Part((610, 640), (130, 280), [(30, 170), (240, 190), (350, 360), (560, 510), (630, 620), (560, 690), (350, 610), (180, 480), (30, 390)]),
        "arm_r": Part((980, 640), (1370, 250), [(1010, 560), (1150, 450), (1180, 290), (1250, 130), (1511, 130), (1511, 330), (1330, 450), (1150, 650), (1010, 730)]),
    }, track={"flask": ("chest", (800, 100))}, still=M.BONES),
    "guard": drawn_body("guard", (760, 2570), (800, 2600), (820, 1210), (790, 660), {
        "head": Part((790, 640), (770, 260), [(550, 200), (1040, 200), (1040, 600), (930, 600), (860, 610), (750, 650), (570, 660)]),
        "cape": Part((1000, 680), (1290, 1080), [(1030, 700), (1130, 740), (1350, 950), (1330, 1130), (1200, 1090), (1010, 1060), (1040, 880)]),
        "bag_up": Part((640, 900), (330, 720), [(130, 490), (600, 490), (640, 700), (650, 880), (580, 960), (440, 1030), (130, 900)], soft=60),
    }, still=M.BONES),
    "turn1": drawn_body("turn1", (740, 2590), (760, 2600), (800, 1100), (800, 560), {
        "head": Part((800, 545), (780, 180), [(560, 90), (1090, 90), (1090, 480), (920, 520), (840, 530), (760, 540), (580, 550)]),
        "cape_r": Part((960, 640), (1290, 830), [(1010, 580), (1150, 640), (1340, 740), (1340, 930), (1190, 900), (1060, 960), (980, 900)]),
        "cape_l": Part((620, 860), (310, 980), [(280, 860), (430, 820), (600, 900), (600, 1050), (460, 1060), (270, 1060)]),
        "bag": Part((1150, 1060), (1300, 1300), [(1050, 1130), (1250, 1040), (1500, 1100), (1500, 1330), (1160, 1430), (1050, 1300)], "root"),
        "leg": Part((560, 1450), (900, 2150), [(340, 1560), (600, 1520), (700, 1700), (1000, 1960), (1040, 2120), (900, 2350), (780, 2220), (740, 2050), (360, 1800)], "root", 70),
    }, still=M.BONES),
    "kneel": drawn_body("kneel", (700, 2375), (760, 2600), (850, 1560), (720, 960), {
        "head": Part((700, 930), (560, 520), [(250, 430), (850, 430), (850, 800), (760, 860), (680, 930), (560, 960), (460, 1020), (300, 1000)]),
        "cape_r": Part((1080, 960), (1330, 1420), [(1120, 1180), (1230, 1080), (1390, 1330), (1360, 1500), (1240, 1470), (1160, 1290)]),
        "cape_l": Part((500, 1000), (350, 1560), [(420, 1100), (480, 1080), (420, 1500), (380, 1600), (300, 1560)], soft=30),
    }, scale=0.82, still=M.BONES, extra=(("flask", 0.17, ["flask"], M.FLASK_FIT),)),
    "win1": drawn_body("win1", (830, 2625), (800, 2600), (780, 1140), (800, 560), {
        "head": Part((800, 545), (800, 180), [(580, 90), (1060, 90), (1060, 510), (920, 530), (800, 500), (690, 580), (590, 530)]),
        "cape_r": Part((1010, 640), (1230, 1040), [(1060, 640), (1130, 720), (1290, 980), (1270, 1100), (1130, 1060), (1115, 800)], soft=35),
        "arm_f": Part((470, 920), (470, 480), [(350, 390), (600, 390), (600, 540), (560, 680), (500, 780), (560, 930), (450, 980), (390, 880), (390, 640)]),
    }, still=M.BONES),
    "win2": drawn_body("win2", (900, 2625), (870, 2600), (780, 1140), (800, 560), {
        "head": Part((800, 545), (800, 180), [(580, 90), (1070, 90), (1070, 510), (920, 530), (800, 500), (700, 560), (640, 500), (590, 420)]),
        "cape_r": Part((1010, 640), (1230, 1040), [(1060, 640), (1130, 720), (1310, 980), (1290, 1080), (1130, 1070), (1115, 800)], soft=35),
        "hands": Part((660, 960), (570, 640), [(420, 430), (660, 430), (680, 660), (780, 740), (900, 800), (860, 960), (640, 900), (560, 860), (420, 800)], soft=60),
        "bag": Part((1090, 1130), (1200, 1400), [(980, 1180), (1200, 1100), (1420, 1270), (1420, 1430), (1070, 1570), (1003, 1490)], "root", 24),
        "kick": Part((1060, 1960), (1140, 2150), [(1075, 1860), (1240, 1860), (1240, 2220), (1075, 2220)], "root", 20),
    }, still=M.BONES),
}


def attack(t, pose):
    """Едкая склянка, 1.35 с. Присела — развернулась в замах, рука со склянкой за головой — рывком в выпад,
    бросок на 0.50 — руки и накидка пружинят — отступила, достала новую склянку."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["attack"])
    side = lambda u: keys(u, (0, 0), (0.12, 40, "out"), (0.36, 95, "out"), (0.43, 80), (0.50, -190, "in"), (0.58, -235, "out"), (0.90, -200), (1.22, 0))
    lag = drag(side, t, 0.08)
    if body == "throw1":
        k = K((3 / 24, 0), (0.34, 1, "out"))
        snap = K((0.38, 0), (0.46, 1, "in"))
        pose("root", rot=-3 * k + 6 * snap)
        pose("chest", rot=-5 + 1 * k - 6 * k + 16 * snap)
        pose("head", rot=5 * k - 8 * snap)
        pose("arm_b", rot=14 - 22 * k + 26 * snap)
        pose("fore_b", rot=10 - 24 * k + 30 * snap)
        pose("arm_f", rot=16 - 20 * k + 22 * snap)
        pose("cape", rot=-0.10 * lag - 10 * (1 - k) + spring(t, 0.13, 8, 2.4, 4))
        pose("bag", rot=-0.07 * lag + spring(t, 0.13, 7, 2.2, 4))
        pose("knee", rot=-7 * k + 14 * snap)
        return {"slide": side(t), "stretch": (1 - 0.02 * k + 0.05 * snap, 1 + 0.025 * k - 0.03 * snap, 0)}
    if body == "throw2":
        a = 11 / 24
        out = K((a, 1), (0.52, 0, "out"))
        settle = K((0.60, 0), (0.94, 1))
        pose("root", rot=-3 * out, move=(0, -16 * K((a, 0), (0.56, 1, "out"), (0.94, 0.2))))
        pose("chest", rot=-10 * out + spring(t, 0.50, 7, 2.2, 5) - 4 * settle)
        pose("head", rot=6 * out + spring(t, 0.50, -5, 2.4, 5) + 3 * settle)
        pose("arm_f", rot=-52 * out + spring(t, 0.50, 15, 2.4, 5) + 12 * settle)
        pose("arm_b", rot=-18 * out + spring(t, 0.50, -12, 2.2, 4) - 8 * settle)
        pose("cape", rot=-12 * out + spring(t, 0.48, 18, 2.2, 3) - 16 * settle + 3 * wave(t, 5))
        pose("bag", rot=spring(t, 0.48, 14, 2.0, 3))
        fast = K((a, 1), (0.60, 0))
        return {"slide": side(t), "stretch": (1 + 0.09 * fast, 1 - 0.05 * fast, 0)}
    if t < 0.3:
        k = K((0, 0), (0.12, 1, "out"))
        pose("root", move=(side(t), -4 - 70 * k))
        pose("spine", rot=-4 * k)
        pose("chest", rot=-7 * k)
        pose("head", rot=8 * k)
        raised(pose, 1, (18 * k, -14 * k, 0))
        pose("shoulder_l", rot=-14 * k)
        pose("fore_l", rot=-10 * k)
        sway(t, pose, -8 * k, 1.2)
        return {"show": ["flask"]}
    back = K((23 / 24, 1), (1.24, 0))
    dig = K((23 / 24, 1), (1.06, 1), (1.24, 0))
    pose("root", move=(0, -4 - 46 * back))
    pose("spine", rot=5 * back)
    pose("chest", rot=8 * back)
    pose("head", rot=-6 * back)
    raised(pose, 1 - 0.6 * back, (-26 * back, 20 * back, 0))
    pose("shoulder_l", rot=12 * back - 6 * dig)
    pose("fore_l", rot=-12 * dig)
    sway(t, pose, 14 * back + spring(t, 23 / 24, -8), 1.2)
    return {"show": ["flask"] if t > 1.08 else [], "slide": side(t)}


def skill(t, pose):
    """Перевязка, 1.5 с. Достала бинт, дважды туго растянула ленту — шагнула и мягко послала его ладонью (0.50) —
    рука провожает бинт — вернулась."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["skill"])
    side = lambda u: keys(u, (0, 0), (0.12, 30, "out"), (0.42, 46), (0.50, -30, "in"), (0.62, -95, "out"), (1.05, -80), (1.40, 0))
    lag = drag(side, t, 0.09)
    if body == "band1":
        # Рывок лентой: руки расходятся и сходятся; второй рывок сильнее.
        tug = K((0.13, 0), (0.20, 0.7, "out"), (0.27, 0.1), (0.35, 1, "out"), (0.42, 0.8), (0.50, -0.6, "in"))
        dip = K((0.12, 1), (0.24, 0), (0.42, 0.3), (0.50, 1, "in"))
        pose("root", move=(0, -26 * dip))
        pose("chest", rot=-3 + 3 * tug - 4 * dip)
        pose("head", rot=-2 + 3 * tug)
        pose("arm_f", rot=-2 - 9 * tug, move=(-26 * tug, 6 * tug))
        pose("arm_b", rot=2 + 7 * tug, move=(16 * tug, 0))
        pose("cape", rot=-0.10 * lag + spring(t, 0.14, 10, 2.4, 4) + 4 * tug)
        pose("bag", rot=spring(t, 0.13, 8, 2.2, 4))
        return {"slide": side(t), "stretch": (1 + 0.015 * dip, 1 - 0.02 * dip, 0)}
    if body == "band2":
        out = K((0.50, 1), (0.62, 0, "out"))
        after = K((0.66, 0), (1.10, 1))
        pose("root", move=(0, -20 * out + 8 * math.sin(math.pi * after)))
        pose("chest", rot=-7 * out + spring(t, 0.60, 3, 1.8, 4) - 1.5 * after)
        pose("head", rot=8 * out + 2 * math.sin(math.pi * after) + spring(t, 0.60, -3, 2, 4))
        # Ладонь идёт снизу дугой и чуть приподнимается вслед бинту.
        pose("arm_f", rot=34 * out + spring(t, 0.60, -9, 1.8, 4) - 9 * math.sin(math.pi * after) + 12 * K((0.95, 0), (1.12, 1)))
        pose("arm_b", rot=-14 * out + 4 * after)
        pose("cape", rot=-10 * out + spring(t, 0.54, 16, 2.0, 3) + 2.5 * wave(t, 2))
        pose("bag", rot=spring(t, 0.54, 11, 2.0, 3))
        fast = K((0.50, 1), (0.64, 0))
        return {"slide": side(t), "stretch": (1 + 0.05 * fast, 1 - 0.03 * fast, 0)}
    if t < 0.3:
        k = K((0, 0), (0.12, 1, "out"))
        pose("root", move=(side(t), -4 - 50 * k))
        pose("chest", rot=5 * k)
        pose("head", rot=6 * k)
        raised(pose, 1 - 0.25 * k, (12 * k, 0, 0))
        pose("shoulder_l", rot=-16 * k)
        pose("fore_l", rot=-34 * k)
        sway(t, pose, -6 * k, 1.2)
        return {"show": ["flask"] if t < 0.07 else []}
    back = K((27 / 24, 1), (1.42, 0))
    pose("root", move=(0, -4 - 30 * back))
    pose("chest", rot=4 * back)
    pose("head", rot=5 * back)
    raised(pose, 1 - 0.75 * back, (-34 * back, 10 * back, 0))
    pose("shoulder_l", rot=-10 * back)
    pose("fore_l", rot=-22 * back)
    sway(t, pose, 10 * back + spring(t, 27 / 24, -7), 1.2)
    return {"show": (["flask"] if t > 1.30 else []) + (["blink"] if 1.16 < t < 1.28 else []), "slide": side(t)}


BURST = 19 / 24  # колба лопается над головой, дальше ветер


def ult(t, pose):
    """Целебный бриз, 2.6 с. Присела к саквояжу — вынесла над головой большую колбу, тянется на носках — колба
    лопнула (0.79) — раскинула руки, ветер снизу рвёт накидку и приподнимает её — мягко опустилась."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["ult"])
    if body == "ult1":
        up = K((5 / 24, 0), (0.42, 1, "out"))
        shake = K((0.50, 0), (0.60, 1), (BURST, 1)) * math.sin(2 * math.pi * 9 * t)   # колба дрожит перед взрывом
        squeeze = K((0.62, 0), (0.70, 1), (BURST, 0, "in"))
        pose("root", move=(0, 0))
        pose("chest", rot=6 * (1 - up) + 1 * up - 3 * squeeze)
        pose("head", rot=5 * (1 - up) - 3 * up + 0.6 * shake)
        pose("arms", rot=17 * (1 - up) - 6 * up + 1.3 * shake + 5 * squeeze + spring(t, 0.42, 5, 2.4, 5))
        pose("cape", rot=-16 * (1 - up) + spring(t, 0.36, 12, 2.2, 3.5) + 3 * K((0.55, 0), (BURST, 1)))
        pose("bag", rot=spring(t, 0.25, 11, 2.0, 3.2))
        return {"stretch": (1 + 0.05 * (1 - up) - 0.015 * up + 0.025 * squeeze, 1 - 0.13 * (1 - up) + 0.025 * up - 0.045 * squeeze, 0)}
    if body == "ult2":
        open_ = K((BURST, 0), (0.94, 1.08, "out"), (1.06, 1))
        calm = K((1.70, 0), (50 / 24, 1))
        gust = (1 - 0.75 * calm)
        f = lambda hz, lag: math.sin(2 * math.pi * (hz * t - lag))
        lift = 90 * K((BURST, 0), (1.05, 1, "out"), (1.60, 0.85), (50 / 24, 0)) + 8 * f(0.9, 0)
        pose("root", rot=1.2 * f(0.8, 0.1), move=(0, lift))
        pose("chest", rot=-3 * (1 - open_) + 1.5 * f(0.8, 0.2), scale=(1 + 0.02 * open_, 1 + 0.015 * open_))
        pose("head", rot=8 * (1 - open_) - 3 + 2.5 * f(0.8, 0.35) + 6 * calm)
        pose("arm_l", rot=-24 * (1 - open_) + 4 * f(0.9, 0.1) + 15 * calm)
        pose("arm_r", rot=20 * (1 - open_) - 4 * f(0.9, 0.2) - 12 * calm)
        pose("cape_l", rot=14 * (1 - open_) - 9 * gust + (6 * f(3.2, 0) + 3 * f(5.1, 0.3)) * gust + 6 * calm)
        pose("cape_r", rot=-14 * (1 - open_) + 9 * gust + (6 * f(3.2, 0.25) + 3 * f(5.1, 0.1)) * gust - 6 * calm)
        pose("bag", rot=(4 * f(1.3, 0.2) + 3) * gust)
        pop = K((BURST, 1), (0.92, 0))
        return {"stretch": (1 - 0.04 * pop, 1 + 0.06 * pop, 0)}
    if t < 0.4:
        k = K((0, 0), (0.19, 1, "out"))
        pose("root", move=(20 * k, -4 - 85 * k))
        pose("spine", rot=-4 * k)
        pose("chest", rot=-8 * k)
        pose("head", rot=-6 * k)
        raised(pose, 1 - 0.5 * k, (26 * k, 30 * k, 0))
        pose("shoulder_l", rot=10 * k)
        pose("fore_l", rot=-10 * k)
        sway(t, pose, -6 * k, 1.3)
        return {"show": ["flask"] if t < 0.08 else ["blink"]}
    back = K((50 / 24, 1), (2.48, 0))
    land = K((50 / 24, 0), (2.17, 1, "out"), (2.40, 0))
    pose("root", move=(0, -4 - 60 * land))
    pose("chest", rot=-3 * land)
    pose("head", rot=5 * back)
    raised(pose, 1 - back, (-40 * back, -12 * back, 0))
    pose("shoulder_l", rot=42 * back)
    pose("fore_l", rot=10 * back)
    sway(t, pose, 4 * back, 1 + 1.2 * back, 1.2, 20 * back)
    return {"show": (["flask"] if t > 2.36 else []) + (["blink"] if t < 2.26 else [])}


def guard(t, pose):
    """Блок, 0.75 с: вскинула саквояж перед собой, удар пришёлся в него, её двигает назад на каблуках."""
    K = lambda *p: keys(t, *p)
    push = K((0.10, 0), (0.17, 1, "out"), (0.36, 0.8), (0.72, 0))
    if body_of(t, PLAN["guard"]) == "guard":
        up = K((0.04, 0), (0.12, 1, "out"))
        jolt = K((0.10, 0), (0.15, 1, "out"), (0.32, 0.25), (0.54, 0))
        pose("chest", rot=-4 * (1 - up) - 6 * jolt)
        pose("head", rot=-4 * jolt)
        pose("bag_up", rot=16 * (1 - up) - 5 * jolt + 10 * K((0.44, 0), (0.54, 1)), move=(34 * jolt, 0))
        pose("cape", rot=-10 * (1 - up) + spring(t, 0.13, 16, 2.4, 4))
        return {"slide": 100 * push, "stretch": (1 - 0.04 * jolt, 1 - 0.02 * jolt, 0)}
    back = K((0.54, 1), (0.74, 0)) if t > 0.3 else 0.0
    pose("root", move=(0, -4 - 60 * back))
    pose("chest", rot=-3 * back)
    raised(pose, 1, (-22 * back, 12 * back, 0))
    pose("shoulder_l", rot=-26 * back)
    pose("fore_l", rot=-40 * back)
    sway(t, pose, -8 * back, 1.2)
    return {"show": ["flask", "grit"] if t < 0.62 else ["flask"], "slide": 100 * push}


def dodge(t, pose):
    """Уклонение, 0.9 с: лёгкий пируэт назад на носке — накидка колоколом, саквояж на отлёте — и обратно."""
    K = lambda *p: keys(t, *p)
    side = lambda u: keys(u, (0, 0), (0.07, -24, "out"), (0.38, 300, "out"), (0.56, 290), (0.90, 0))
    if body_of(t, PLAN["dodge"]) == "turn1":
        k = K((2 / 24, 0), (9 / 24, 1, "lin"))
        pose("root", rot=5 - 10 * k, move=(0, 70 * math.sin(math.pi * k)))
        pose("chest", rot=4 - 8 * k)
        pose("head", rot=5 - 9 * k)
        pose("cape_r", rot=-12 + 22 * k)
        pose("cape_l", rot=10 - 20 * k)
        pose("bag", rot=-10 + 24 * k)
        pose("leg", rot=8 - 14 * k)
        return {"slide": side(t), "stretch": (0.86 + 0.28 * math.sin(math.pi * k) ** 0.7, 1 + 0.02 * math.sin(math.pi * k), 0)}
    if t < 0.1:
        k = K((0, 0), (0.07, 1, "out"))
        pose("root", move=(side(t), -4 - 60 * k))
        pose("chest", rot=-5 * k)
        raised(pose, 1)
        sway(t, pose, -6 * k)
        return {"show": ["flask"]}
    land = K((9 / 24, 1), (0.64, 0))
    lift = K((0.56, 0), (0.72, 1), (0.88, 0))
    pose("root", move=(0, -4 - 70 * land + 14 * lift))
    pose("spine", rot=-4 * land)
    pose("chest", rot=-6 * land)
    pose("head", rot=8 * land)
    raised(pose, 1, (-14 * land, 0, 0))
    pose("shoulder_l", rot=20 * land)
    sway(t, pose, -10 * land + spring(t, 0.38, 12, 2.4, 4), 1.3, 1.1, 14 * land)
    return {"show": ["flask"], "slide": side(t)}


def wounded(t, pose):
    """Раненая стойка, 3 с по кругу: на колене, опирается на саквояж, держится за бок, тяжело дышит."""
    s = t / 3.0
    b = (0.5 - 0.5 * math.cos(4 * math.pi * s)) ** 0.8
    pose("root", move=(3 * wave(s, 1), 0))
    pose("chest", rot=1.6 - 2.6 * b, move=(0, 5 * b), scale=(1 + 0.018 * b, 1 + 0.014 * b))
    pose("head", rot=-2 + 3.4 * b + 1.2 * wave(s, 1, 0.2), move=(0, 3 * b))
    pose("cape_r", rot=2.4 * wave(s, 2, 0.25))
    pose("cape_l", rot=1.6 * wave(s, 2, 0.4))
    return {}


def death(t, pose):
    """Поражение, 2.0 с: отшатнулась, склянка выпала из руки — рухнула на колено, оперлась на саквояж —
    голова опускается всё ниже."""
    K = lambda *p: keys(t, *p)
    drop = K((0.24, 0), (0.60, 1, "in"), (0.68, 0.94, "out"), (0.76, 1, "in"))
    lying = {"flask": ((400, 1330), (-40, 2520), 82, drop)}
    if body_of(t, PLAN["death"]) == "stand":
        hurt = K((0, 0), (0.12, 1, "out"), (0.42, 0.7))
        sink = K((0.30, 0), (0.50, 1, "in"))
        pose("root", move=(120 * hurt - 40 * sink, -4 - 330 * sink))
        pose("spine", rot=-9 * hurt + 10 * sink)
        pose("chest", rot=-11 * hurt + 14 * sink)
        pose("head", rot=14 * hurt + 6 * sink)
        raised(pose, K((0.10, 1), (0.46, 0.1, "in")), (-20 * hurt, 0, 0))
        pose("shoulder_l", rot=-26 * hurt)
        pose("fore_l", rot=-34 * hurt)
        sway(t, pose, 14 * hurt, 1, 0.8, 12 * sink)
        x = {"show": ["flask", "grit"], "foot_l": (180 * sink, 0, 30 * sink), "foot_r": (-90 * sink, 0, 0)}
        return x | ({"loose": lying} if t >= 0.24 else {})
    thud = K((0.50, 1), (0.64, -0.25, "out"), (0.80, 0.1), (0.94, 0))
    slump = K((0.60, 0), (1.20, 0.8, "out"), (1.8, 1))
    pose("root", move=(0, 0))
    pose("chest", rot=4 * thud + 7 * slump, move=(0, -10 * slump))
    pose("head", rot=8 * thud + 15 * slump, move=(-6 * slump, -16 * slump))
    pose("cape_r", rot=spring(t, 0.52, 18, 1.8, 3.2))
    pose("cape_l", rot=spring(t, 0.52, -10, 1.8, 3.2))
    return {"show": ["flask"], "loose": lying, "stretch": (1 + 0.05 * max(thud, 0), 1 - 0.07 * max(thud, 0) - 0.02 * slump, 0)}


def victory(t, pose):
    """Победа, 3 с по кругу: обняла саквояж и машет ладошкой — подскок — на одной ножке, склянка у груди,
    подмигивает — подскок обратно."""
    K = lambda *p: keys(t, *p)
    beat = lambda lag=0.0: math.sin(2 * math.pi * (t / 0.75 - lag))
    second = body_of(t, PLAN["victory"]) == "win2"
    hop = K((0, 85), (0.14, 0, "in"), (1.36, 0), (1.50, 85, "out"), (1.64, 0, "in"), (2.86, 0), (3.0, 85, "out"))
    low = K((0.12, 0), (0.20, 1, "out"), (0.40, 0), (1.18, 0), (1.32, 0.9), (1.40, 0), (1.62, 0), (1.70, 1, "out"), (1.92, 0), (2.68, 0), (2.82, 0.9), (2.90, 0))
    since = t - (1.62 if second else 0.12)
    land = lambda size, hz=2.4: spring(since, 0, size, hz, 4.0)
    calm = K((1.5, 0), (1.95, 1), (2.7, 1), (2.9, 0)) if second else K((0, 0), (0.4, 1), (1.2, 1), (1.4, 0))
    lift = hop / 85
    pose("root", move=(0, hop))
    pose("cape_r", rot=2.5 * calm * beat(0.3) + land(10) + 7 * lift)
    if second:
        pose("chest", rot=1.2 * calm * beat(0.1) + land(2.5))
        pose("head", rot=-3 * calm + 2.2 * calm * beat(0.2) + land(-3))
        pose("hands", rot=2.5 * calm * beat(0.25) + land(4))
        pose("bag", rot=3 * calm * beat(0.3) + land(8) - 4 * lift)
        pose("kick", rot=9 * calm * beat(0.0) + land(-8))
    else:
        pose("chest", rot=1.3 * calm * beat(0.0) + land(2))
        pose("head", rot=3 * calm + 2.6 * calm * beat(0.15) + land(-3))
        pose("arm_f", rot=9 * calm * math.sin(2 * math.pi * t / 0.375) + land(-6))
    breath = 0.012 * calm * beat(0.05)
    return {"stretch": (1 + 0.045 * low - 0.02 * lift - 0.5 * breath, 1 - 0.06 * low + 0.03 * lift + breath, 0)}


def entry(t, pose):
    """Выход в бой, 1.6 с: спускается на порыве ветра — руки раскинуты, накидка парашютом — мягко приседает,
    встаёт и достаёт склянку."""
    K = lambda *p: keys(t, *p)
    if body_of(t, PLAN["entry"]) == "ult2":
        f = lambda hz, lag: math.sin(2 * math.pi * (hz * t - lag))
        pose("root", rot=-3 + 3 * K((0, 0), (0.42, 1)), move=(0, K((0, 420), (0.42, 0, "in"))))
        pose("head", rot=8)
        pose("arm_l", rot=8 + 4 * f(3, 0))
        pose("arm_r", rot=-8 - 4 * f(3, 0.2))
        pose("cape_l", rot=-14 + 7 * f(5, 0))
        pose("cape_r", rot=14 + 7 * f(5, 0.3))
        pose("bag", rot=6)
        return {"slide": K((0, 160), (0.42, 0, "lin")), "stretch": (0.97, 1.05, 0)}
    land = K((0.42, 0.8), (0.50, 1, "out"), (0.66, 0.85), (1.02, 0))
    pose("root", move=(0, -4 - 105 * land))
    pose("spine", rot=5 * land)
    pose("chest", rot=8 * land)
    pose("head", rot=-6 * land)
    raised(pose, K((0.80, 0), (1.20, 1)), (-34 * land, -14 * land, 0))
    pose("shoulder_l", rot=40 * land)
    pose("fore_l", rot=8 * land)
    sway(t, pose, spring(t, 0.44, 8), 1.4, 0.7, 40 * K((0.42, 1), (0.80, 0)) + spring(t, 0.7, 6))
    return {"show": (["flask"] if t > 1.02 else []) + (["blink"] if 0.44 < t < 0.60 or 1.3 < t < 1.38 else []),
            "foot_l": (-30 * land, 0, 0), "foot_r": (40 * land, 0, 0),
            "stretch": (1 + 0.05 * K((0.42, 1), (0.60, 0)), 1 - 0.06 * K((0.42, 1), (0.60, 0)), 0)}


def gesture(t, pose):
    """Жест в стойке, 2.6 с: взболтала склянку, посмотрела на свет, довольно кивнула."""
    K = lambda *p: keys(t, *p)
    s = t / 2.6
    shake = K((0.15, 0), (0.30, 1), (0.85, 1), (1.02, 0)) * math.sin(2 * math.pi * 4 * t)
    look = K((0.95, 0), (1.25, 1, "out"), (1.95, 1), (2.35, 0))
    nod = K((1.55, 0), (1.70, 1), (1.88, 0))
    pose("root", move=(10 * wave(s, 1), -8 + 5 * look))
    pose("spine", rot=-2 * look)
    pose("chest", rot=-2 * look + 0.6 * shake)
    pose("head", rot=5 * look - 7 * nod)
    raised(pose, 1, (-26 * look + 2 * shake, -8 * look + 7 * shake, 6 * shake))
    pose("flask", rot=112 + 20 + 34 * look - 15 * shake + 14 * shake)
    pose("shoulder_l", rot=3 * wave(s, 1))
    pose("fore_l", rot=-10 * look)
    sway(t, pose, 2 * wave(s, 1), 1.2, 1 / 1.3)
    return {"show": ["flask"] + (["blink"] if 1.55 < t < 1.90 else [])}


def body_of(t, plan):
    name = "stand"
    for start, body in plan:
        if t >= start - 1e-3:
            name = body
    return name


PLAN = {
    "attack": [(0, "stand"), (3 / 24, "throw1"), (11 / 24, "throw2"), (23 / 24, "stand")],
    "skill": [(0, "stand"), (3 / 24, "band1"), (12 / 24, "band2"), (27 / 24, "stand")],
    "ult": [(0, "stand"), (5 / 24, "ult1"), (BURST, "ult2"), (50 / 24, "stand")],
    "guard": [(0, "stand"), (1 / 24, "guard"), (13 / 24, "stand")],
    "dodge": [(0, "stand"), (2 / 24, "turn1"), (9 / 24, "stand")],
    "wounded": [(0, "kneel")],
    "death": [(0, "stand"), (12 / 24, "kneel")],
    "victory": [(0, "win1"), (1.5, "win2")],
    "entry": [(0, "ult2"), (10 / 24, "stand")],
}
SHOTS = {"attack": [(0.50, "flask")], "skill": [(0.625, "flask")], "ult": [(18 / 24, "flask")]}
CLIPS = {"attack": (1.35, 1, attack, PLAN["attack"]), "skill": (1.5, 1, skill, PLAN["skill"]), "ult": (2.6, 1, ult, PLAN["ult"]),
         "idle": M.CLIPS["idle"], "hit": M.CLIPS["hit"], "victory": (3.0, 2, victory, PLAN["victory"]),
         "guard": (0.75, 1, guard, PLAN["guard"]), "dodge": (0.9, 1, dodge, PLAN["dodge"]), "wounded": (3.0, 2, wounded, PLAN["wounded"]),
         "death": (2.0, 1, death, PLAN["death"]), "entry": (1.6, 1, entry, PLAN["entry"]), "gesture": (2.6, 1, gesture)}
