"""Кая-дуэлянтка. Корпус в разворотах: stand — стойка, shoot — прицел в профиль, spin — со спины
(пируэт), kneel — раненая на колене.
В стойке ближний пистоль поднят у плеча, дальний опущен (концепт A)."""
import math
from types import SimpleNamespace

import numpy as np

from moves import drag, keys, spring, wave

VIEW = (-900, -300, 2400, 2620)
HEEL = (640, 2400)
AXIS = (700, 2400)
BEND = (1, 1)

GRIP_R, MUZZLE_R = (470, 1452), (430, 1856)
GRIP_L, MUZZLE_L = (1035, 1436), (1236, 1788)
GUN = ((265, 1420), (1409, 1237))
ARM_BONES = {
    "shoulder_r": ((606, 904), (524, 1150), "chest"),
    "fore_r": ((524, 1150), (472, 1385), "shoulder_r"),
    "hand_r": ((472, 1385), (470, 1490), "fore_r"),
    "gun_r": (GRIP_R, MUZZLE_R, "hand_r"),
    "shoulder_l": ((864, 904), (923, 1150), "chest"),
    "fore_l": ((923, 1150), (1021, 1374), "shoulder_l"),
    "hand_l": ((1021, 1374), (1045, 1470), "fore_l"),
    "gun_l": (GRIP_L, MUZZLE_L, "hand_l"),
}
COAT_BONES = {
    "coat_r1": ((690, 1240), (560, 1600), "root"),
    "coat_r2": ((560, 1600), (390, 2030), "coat_r1"),
    "coat_m": ((790, 1240), (760, 1820), "root"),
    "coat_l1": ((890, 1240), (980, 1600), "root"),
    "coat_l2": ((980, 1600), (1070, 2000), "coat_l1"),
}
BONES = {
    "root": ((777, 1340), (777, 1230), None),
    "spine": ((777, 1230), (775, 1050), "root"),
    "chest": ((775, 1050), (775, 850), "spine"),
    "head": ((763, 815), (775, 500), "chest"),
    "feather1": ((690, 512), (590, 446), "head"),
    "feather2": ((590, 446), (475, 575), "feather1"),
    "hair_l1": ((700, 680), (640, 900), "head"),
    "hair_l2": ((640, 900), (590, 1110), "hair_l1"),
    "hair_m1": ((770, 680), (760, 930), "head"),
    "hair_m2": ((760, 930), (735, 1320), "hair_m1"),
    "hair_r1": ((835, 680), (870, 900), "head"),
    "hair_r2": ((870, 900), (890, 1110), "hair_r1"),
    **ARM_BONES, **COAT_BONES,
    "thigh_r": ((707, 1409), (613, 1832), None),
    "shin_r": ((613, 1832), (507, 2207), None),
    "foot_r": ((507, 2207), (495, 2372), None),
    "thigh_l": ((871, 1409), (864, 1832), None),
    "shin_l": ((864, 1832), (855, 2207), None),
    "foot_l": ((855, 2207), (977, 2313), None),
}
HAIR = ["hair_l1", "hair_l2", "hair_m1", "hair_m2", "hair_r1", "hair_r2"]
COAT = list(COAT_BONES)
FACES = [(n, 0.25, ["head"]) for n in ("blink", "roar", "grit", "smirk")]
PIECES = [
    ("coat", 0.0, COAT),
    ("hair", 0.03, HAIR + ["head"], {"from": ((754, 376), (742, 1620)), "to": ((772, 540), (735, 1340))}),
    ("gun_l", 0.05, ["gun_l"], {"image": "pistol", "from": GUN, "to": (GRIP_L, MUZZLE_L)}),
    ("arm_l", 0.1, ["shoulder_l", "fore_l", "hand_l"]),
    ("hips", 0.11, ["root"]),
    ("leg_l", 0.12, ["thigh_l", "shin_l", "foot_l"]),
    ("leg_r", 0.14, ["thigh_r", "shin_r", "foot_r"]),
    ("torso", 0.2, ["root", "spine", "chest", "head", "feather1", "feather2"]),
    *FACES,
    ("gun_r", 0.6, ["gun_r"], {"image": "pistol", "from": GUN, "to": (GRIP_R, MUZZLE_R)}),
    ("sleeve_r", 0.7, ["shoulder_r", "fore_r"]),
    ("open_r", 0.69, ["hand_r"], {"image": "hand_open", "from": ((285, 1365), (535, 1310)), "to": ((472, 1385), (470, 1500))}),
    ("arm_r", 0.7, ["shoulder_r", "fore_r", "hand_r"]),
]
DEFAULT = ("coat", "hair", "gun_l", "arm_l", "hips", "leg_l", "leg_r", "torso", "gun_r", "arm_r")
TRAILS = {}
TRACK = {"muzzle_r": ("gun_r", MUZZLE_R), "muzzle_l": ("gun_l", MUZZLE_L)}
SHOTS = {"attack": [(0.46, "muzzle_r")]}


def soft_head(pts, out):
    """Шляпа и лицо жёсткие, перо гнётся."""
    x, y = pts[:, 0], pts[:, 1]
    plume = np.clip((700 - x) / 40, 0, 1) * (y < 0.42 * (x - 470) + 500 + 60) * (y < 600) * (x < 700)
    tip = np.clip((600 - x) / 70, 0, 1)
    out["feather2"] = plume * tip
    out["feather1"] = plume * (1 - tip)
    out["head"] = np.clip((835 - y) / 30, 0, 1) * (1 - plume)


def tune(pts, bones):
    out = {}
    if "torso" not in bones and "spine" in bones:
        soft_head(pts, out)
        out["root"] = np.clip((pts[:, 1] - 1200) / 60, 0, 1)
    if "hair_m1" in bones:
        out["head"] = np.clip((690 - pts[:, 1]) / 90, 0, 1)
    return out


def tune_shoot(pts, bones):
    x, y = pts[:, 0], pts[:, 1]
    out = {}
    if "spine" in bones:
        soft_head(pts, out)
        # Волосы отброшены назад: всё левее плеча — пряди.
        lock = np.clip((585 - x) / 40, 0, 1) * (y > 690) * (y < 1170) * np.where(y > 900, x < 575, 1)
        far = np.clip((500 - x) / 80 + (y - 900) / 300, 0, 1)
        out["hair2"], out["hair1"] = 0.95 * lock * far, 0.95 * lock * (1 - far)
        for k in ("head", "feather1", "feather2"):
            out[k] = out[k] * (1 - lock)
        out["root"] = np.clip((y - 1200) / 60, 0, 1)
    return out


GUN_R_FIT = next(p for p in PIECES if p[0] == "gun_r")[3]


def grip(name, side):
    """Кисть с листа рук на место кулака (запястье → пальцы)."""
    wrist, tip = {"trigger": ((285, 520), (535, 495)), "open": ((285, 1365), (535, 1310)), "pinch": ((315, 2290), (560, 2200))}[name]
    a, b = ((472, 1385), (470, 1500)) if side == "r" else ((1021, 1374), (1064, 1478))
    return {"image": "hand_" + name, "from": (wrist, tip), "to": (a, b)}


FLY = {
    "fly_a1": ((700, 1300), (250, 1420), "root"), "fly_a2": ((250, 1420), (-240, 1532), "fly_a1"),
    "fly_b1": ((740, 1330), (480, 1750), "root"), "fly_b2": ((480, 1750), (174, 2130), "fly_b1"),
    "fly_c": ((800, 1300), (560, 2150), "root"),
}
FLY_PIECE = ("coat_fly", 0.01, list(FLY), {"from": ((1234, 917), (1234, 1890)), "to": ((790, 1250), (790, 2126))})

SHOOT = SimpleNamespace(
    HEEL=(780, 2400), AXIS=AXIS, BEND=BEND, tune=tune_shoot, TRAILS=TRAILS, TRACK=TRACK,
    BONES={
        "root": ((790, 1370), (790, 1240), None),
        "spine": ((790, 1240), (785, 1060), "root"),
        "chest": ((785, 1060), (775, 860), "spine"),
        "head": ((772, 825), (785, 500), "chest"),
        "feather1": BONES["feather1"], "feather2": BONES["feather2"],
        "hair1": ((615, 775), (460, 890), "head"),
        "hair2": ((460, 890), (430, 1090), "hair1"),
        **ARM_BONES, **COAT_BONES, **FLY,
        "thigh_r": ((733, 1385), (521, 1820), None),
        "shin_r": ((521, 1820), (357, 2195), None),
        "foot_r": ((357, 2195), (298, 2372), None),
        "thigh_l": ((897, 1385), (1061, 1796), None),
        "shin_l": ((1061, 1796), (1085, 2195), None),
        "foot_l": ((1085, 2195), (1237, 2313), None),
    },
    PIECES=[
        ("coat", 0.0, COAT),
        FLY_PIECE,
        ("gun_l", 0.05, ["gun_l"], PIECES[2][3]),
        ("sleeve_l", 0.1, ["shoulder_l", "fore_l"]),
        ("hand_l", 0.09, ["hand_l"], grip("trigger", "l")),
        ("shoot_hips", 0.11, ["root"]),
        ("shoot_leg_l", 0.12, ["thigh_l", "shin_l", "foot_l"]),
        ("shoot_leg_r", 0.14, ["thigh_r", "shin_r", "foot_r"]),
        ("shoot_torso", 0.2, ["root", "spine", "chest", "head", "feather1", "feather2", "hair1", "hair2"]),
        ("gun_r", 0.6, ["gun_r"], GUN_R_FIT),
        ("hand_r", 0.69, ["hand_r"], grip("trigger", "r")),
        ("sleeve_r", 0.7, ["shoulder_r", "fore_r"]),
    ],
    DEFAULT=("coat", "gun_l", "hand_l", "sleeve_l", "shoot_hips", "shoot_leg_l", "shoot_leg_r", "shoot_torso", "gun_r", "hand_r", "sleeve_r"),
)


def moved(bones, right, left):
    """Кости рук на других плечах: сдвиг правой и левой руки."""
    out = {}
    for name, (a, b, parent) in bones.items():
        dx, dy = right if name.endswith("_r") else left
        out[name] = ((a[0] + dx, a[1] + dy), (b[0] + dx, b[1] + dy), parent)
    return out


def shifted(piece, d):
    """Та же часть, сдвинутая вместе со своими костями."""
    name, z, bones, *fit = piece
    fit = dict(fit[0]) if fit else {"image": name, "from": ((0, 0), (0, 100)), "to": ((0, 0), (0, 100))}
    fit["to"] = tuple((x + d[0], y + d[1]) for x, y in fit["to"])
    return (name, z, bones, fit)


STUB = {f"{n}_{s}": ((x, y), (x, y + 200), None) for s, x in (("r", 600), ("l", 950)) for n, y in (("thigh", 1400), ("shin", 1700), ("foot", 2000))}
GUN_L, ARM_L, GUN_R, ARM_R = (next(p for p in PIECES if p[0] == n) for n in ("gun_l", "arm_l", "gun_r", "arm_r"))


def turn_body(name, foot, hair, skirts, floor=2390, waist=1180, muzzles=None):
    """Фаза пируэта — цельный рисунок: волосы и полы гнутся, опорная ступня стоит на оси."""
    d = 725 - foot
    near, far = hair                              # от шеи к концам волос
    left, right = skirts                          # края раскрученного плаща
    back = 1 if far > near else -1

    def tune(pts, bones):
        x, y = pts[:, 0] - d, pts[:, 1] + floor - 2390
        lock = np.clip((x - near) * back / 60, 0, 1) * (y > 660) * (y < 1110)
        cloth = (y > 1290) * (y < 1930)
        l, r = np.clip((left[0] - x) / 130, 0, 1) * cloth, np.clip((x - right[0]) / 130, 0, 1) * cloth
        out = {"hair": lock, "skirt_l": l, "skirt_r": r}
        out["chest"] = np.clip((waist - y) / 120, 0, 1) * (1 - lock)
        return out

    bones = {
        "root": ((725, 1400), (725, 1230), None), "chest": ((725, 1200), (725, 840), "root"),
        "hair": ((near + d, 800), (far + d, 880), "chest"),
        "skirt_l": ((left[0] + d, 1380), (left[1] + d, 1600), "root"), "skirt_r": ((right[0] + d, 1380), (right[1] + d, 1600), "root"),
        **ARM_BONES_STILL, **STUB,
    }
    return SimpleNamespace(
        HEEL=(725, 2390), AXIS=(725, 2390), BEND=BEND, tune=tune, TRAILS=TRAILS, BONES=bones, DEFAULT=(name,),
        TRACK={n: ("chest", (x + d, y + 2390 - floor)) for n, (x, y) in muzzles.items()} if muzzles else TRACK,
        PIECES=[(name, 0.2, ["root", "chest", "hair", "skirt_l", "skirt_r"], {"from": ((foot, floor), (foot, floor - 1000)), "to": ((725, 2390), (725, 1390))})])


ARM_BONES_STILL = {n: (a, b, None if p == "chest" else p) for n, (a, b, p) in ARM_BONES.items()}  # руки уже в рисунке
TURNS = {
    "turn1": turn_body("turn1", 806, (900, 1170), ((420, 130), (1010, 1380))),
    "turn2": turn_body("turn2", 794, (900, 1260), ((480, 150), (1010, 1370))),
    "turn3": turn_body("turn3", 706, (880, 1220), ((420, 100), (1040, 1420))),
    "turn4": turn_body("turn4", 743, (640, 350), ((480, 150), (1010, 1330))),
}

# «Картечь»: выхватывает картечницу, целится и бьёт, отдача — цельные рисунки.
TURNS["gun1"] = turn_body("gun1", 850, (570, 350), ((560, 140), (1120, 1310)), 2392, 1440)
TURNS["gun2"] = turn_body("gun2", 790, (640, 390), ((500, 100), (1480, 1500)), 2396, 1440, {"muzzle_r": (1411, 934)})
TURNS["gun3"] = turn_body("gun3", 867, (400, 170), ((460, 130), (1235, 1390)), 2409, 1330)

Z = 1512 / 1449  # точки победных поз сняты с уменьшенного рисунка


def win_body(name, foot, floor, arm, arm_area, edges, kick=None, held=None):
    """Победная поза — цельный рисунок: голова с волосами, перо, рука, полы и поднятый сапог гнутся отдельно."""
    dx, dy = 725 - foot * Z, 2390 - floor * Z
    at = lambda q: (q[0] * Z + dx, q[1] * Z + dy)
    ramp = lambda v, w: np.clip(v / w + 0.5, 0, 1)

    def tune(pts, bones):
        x, y = (pts[:, 0] - dx) / Z, (pts[:, 1] - dy) / Z
        ax0, ax1, ay0, ay1 = arm_area
        hand = ramp(ax1 - x, 40) * ramp(x - ax0, 40) * ramp(y - ay0, 40) * ramp(ay1 - y, 50)
        head = ramp(800 - y, 90) * (1 - hand)
        if held:  # рука держит поля шляпы: кисть идёт за головой, локоть — за телом
            head = np.maximum(head, ramp(held - y, 120) * (x > 860))
        plume = ramp(575 - 0.53 * (x - 490) - y, 24) * ramp(640 - x, 40)
        (lx0, lx1), (rx0, rx1) = edges
        low = ramp(y - 1330, 120)
        k = np.clip((y - 1300) / 500, 0, 1.3)
        out = {"arm": hand, "head": head, "plume": plume,
               "skirt_l": low * ramp(lx0 + (lx1 - lx0) * k - x, 50), "skirt_r": low * ramp(x - rx0 - (rx1 - rx0) * k, 50)}
        if kick:
            out["kick"] = ramp(620 - x, 80) * ramp(x - 392, 20) * ramp(y - 1575, 30) * ramp(1832 - y, 20) * (1 - out["skirt_l"])
        out["chest"] = ramp(1180 - y, 160) * (1 - hand) * (1 - head) * (1 - plume)
        out["root"] = ramp(y - 1260, 60) * (1 - out["skirt_l"]) * (1 - out["skirt_r"]) * (1 - out.get("kick", 0))
        return out

    bones = {
        "root": (at((foot, 1400)), at((foot, 1230)), None), "chest": (at((720, 1200)), at((720, 830)), "root"),
        "head": (at((735, 790)), at((735, 500)), "chest"), "plume": (at((655, 520)), at((480, 470)), "head"),
        "arm": (at(arm[0]), at(arm[1]), "chest"),
        "skirt_l": (at((edges[0][0] - 60, 1330)), at((edges[0][1] - 80, 1850)), "root"),
        "skirt_r": (at((edges[1][0] + 30, 1330)), at((edges[1][1] + 30, 1850)), "root"),
        **ARM_BONES_STILL, **STUB,
    }
    if kick:
        bones["kick"] = (at(kick[0]), at(kick[1]), "root")
    parts = [b for b in ("root", "chest", "head", "plume", "arm", "skirt_l", "skirt_r", "kick") if b in bones]
    return SimpleNamespace(HEEL=(725, 2390), AXIS=(725, 2390), BEND=BEND, tune=tune, TRAILS=TRAILS, TRACK=TRACK, BONES=bones, DEFAULT=(name,),
                           PIECES=[(name, 0.2, parts, {"from": ((0, 0), (0, 1000)), "to": ((dx, dy), (dx, dy + 1000))})])


TURNS["win1"] = win_body("win1", 700, 2300, ((470, 1110), (410, 760)), (300, 497, 670, 1130), ((605, 420), (890, 1015)))
TURNS["win2"] = win_body("win2", 780, 2275, ((570, 900), (230, 1310)), (150, 505, 930, 1385), ((670, 285), (910, 1015)),
                         ((760, 1700), (430, 1720)), 800)

KNEE = lambda x, y: (760 + (x - 800) * 0.77, 2390 + (y - 2330) * 0.77)  # рисунок крупнее остальных


def tune_kneel(pts, bones):
    x, y = pts[:, 0], pts[:, 1]
    out = {}
    if "spine" in bones:
        plume = np.clip((812 - x) / 30, 0, 1) * (y < 1160) * (y < 0.42 * (x - 560) + 1165)
        tip = np.clip((680 - x) / 60, 0, 1)
        lock = np.clip((615 - x) / 30, 0, 1) * (y > 1330) * (y < 1660)
        lock_r = np.clip((x - 945) / 25, 0, 1) * (y > 1345) * (y < 1580)
        out["feather2"], out["feather1"] = plume * tip, plume * (1 - tip)
        out["hair1"], out["hair2"] = 0.9 * lock, 0.9 * lock_r
        rest = (1 - plume) * (1 - 0.9 * lock) * (1 - 0.9 * lock_r)
        out["head"] = np.clip((1400 - y) / 30, 0, 1) * (x > 640) * rest
        out["ground"] = np.clip((y - 1770) / 60, 0, 1) * rest
    return out


KR, KL = (KNEE(618, 1050)[0] - 606, KNEE(618, 1050)[1] - 904), (KNEE(978, 1060)[0] - 864, KNEE(978, 1060)[1] - 904)
KNEEL = SimpleNamespace(
    HEEL=(760, 2390), AXIS=(760, 2390), BEND=BEND, tune=tune_kneel, TRAILS=TRAILS, TRACK=TRACK,
    BONES={
        "ground": (KNEE(780, 2300), KNEE(780, 1700), None),
        "root": (KNEE(780, 1700), KNEE(790, 1520), None), "spine": (KNEE(790, 1520), KNEE(830, 1300), "root"),
        "chest": (KNEE(830, 1300), KNEE(870, 1070), "spine"), "head": (KNEE(878, 1035), KNEE(1000, 650), "chest"),
        "feather1": (KNEE(890, 690), KNEE(740, 520), "head"), "feather2": (KNEE(740, 520), KNEE(600, 660), "feather1"),
        "hair1": (KNEE(640, 940), KNEE(520, 1300), "head"), "hair2": (KNEE(1010, 1000), KNEE(1020, 1250), "head"),
        **moved(ARM_BONES, KR, KL), **STUB,
    },
    PIECES=[
        ("kneel", 0.2, ["ground", "root", "spine", "chest", "head", "feather1", "feather2", "hair1", "hair2"],
         {"from": ((800, 2330), (800, 650)), "to": (KNEE(800, 2330), KNEE(800, 650))}),
        ("coat", 0.0, ["root"], {"from": ((790, 1240), (790, 2040)), "to": ((752, 1745), (735, 2350))}),
        shifted(("gun_l", 0.45, *GUN_L[2:]), KL), shifted(("arm_l", 0.15, *ARM_L[2:]), KL),
        shifted(("fore_l", 0.5, *ARM_L[2:]), KL), shifted(("fore_sleeve_l", 0.5, ["shoulder_l", "fore_l"]), KL),
        shifted(("sleeve_l", 0.15, ["shoulder_l", "fore_l"]), KL), shifted(("open_l", 0.49, ["hand_l"], grip("open", "l")), KL),
        shifted(GUN_R, KR), shifted(ARM_R, KR),
        shifted(("sleeve_r", 0.7, ["shoulder_r", "fore_r"]), KR), shifted(("open_r", 0.69, ["hand_r"], grip("open", "r")), KR),
    ],
    DEFAULT=("kneel", "coat", "gun_l", "arm_l", "fore_l", "gun_r", "arm_r"),
)
BODIES = {"shoot": SHOOT, "kneel": KNEEL, **TURNS}

REST = (-4, -146, -10)      # ближняя рука: пистоль стволом вверх у плеча
AIM = (105, 3, 4)        # вытянута к цели, ствол по линии взгляда


def near_arm(pose, rest=0.0, aim=0.0, add=(0, 0, 0), move=(0, 0), gun=0.0):
    for bone, r, a, plus in zip(("shoulder_r", "fore_r", "hand_r"), REST, AIM, add):
        pose(bone, rot=rest * r + aim * a + plus, move=move if bone == "shoulder_r" else (0, 0))
    pose("gun_r", rot=gun)


def loose(t, pose, side=0.0, up=0.0, breeze=1.0, body="stand", secs=3.0):
    """Всё, что висит: `side` — тело ушло вправо (полы, волосы и перо остаются слева), `up` — подбросило вверх."""
    w = lambda cycles, lag: breeze * wave(t / secs, cycles, lag)
    side = 24 * math.tanh(side / 24)  # полы летят, но не выворачиваются
    pose("coat_r1", rot=-side - up + 1.4 * w(1, 0.10))
    pose("coat_r2", rot=-0.8 * side - 0.9 * up + 3.2 * w(1, 0.28) + 1.0 * w(3, 0.1))
    pose("coat_m", rot=-0.8 * side + 1.4 * w(1, 0.18))
    pose("coat_l1", rot=-0.7 * side + up + 1.3 * w(1, 0.16))
    pose("coat_l2", rot=-0.8 * side + 0.8 * up + 3.0 * w(1, 0.36) + 0.9 * w(3, 0.3))
    pose("feather1", rot=0.25 * side + 1.8 * w(2, 0.0))
    pose("feather2", rot=0.5 * side + 4.5 * w(2, 0.16))
    if body == "stand":
        for k, (name, lag) in enumerate((("hair_l", 0.12), ("hair_m", 0.2), ("hair_r", 0.3))):
            pose(name + "1", rot=-0.5 * side + (1 - k) * -0.5 * up + 1.5 * w(1, lag))
            pose(name + "2", rot=-0.8 * side + (1 - k) * -0.8 * up + 3.4 * w(1, lag + 0.18) + 1.2 * w(3, lag))
    else:
        pose("hair1", rot=-0.5 * side + 2.5 * w(2, 0.1))
        pose("hair2", rot=-0.9 * side + 5.0 * w(2, 0.3))


def idle(t, pose):
    """Стойка, 4 с по кругу: перенос веса, дыхание грудью, ленивое покачивание пистолем, взгляд, моргание."""
    s = t / 4.0
    breath = 0.5 - 0.5 * math.cos(4 * math.pi * s)
    late = 0.5 - 0.5 * math.cos(4 * math.pi * (s - 0.06))
    shift = wave(s, 1, 0.1)
    pose("root", rot=0.8 * shift, move=(13 * shift, -9 + 5 * breath))
    pose("spine", rot=-0.9 * shift)
    pose("chest", rot=-0.8 * wave(s, 1, 0.02), move=(0, 7 * breath), scale=(1 + 0.016 * breath, 1 + 0.012 * breath))
    pose("head", rot=1.8 * wave(s, 1, 0.22) + 0.8 * late, move=(0, 2 * late))
    near_arm(pose, 1, 0, (-1.8 * late, 2.2 * wave(s, 2, 0.2), 3.4 * wave(s, 2, 0.34)), (0, 5 * breath))
    pose("shoulder_l", rot=2.0 * late, move=(0, 5 * breath))
    pose("fore_l", rot=1.8 * wave(s, 1, 0.3))
    pose("hand_l", rot=2.4 * wave(s, 1, 0.42))
    loose(t, pose, 1.5 * shift, 0, 1.0, "stand", 4.0)
    return {"show": ["blink"] if 0.44 < s < 0.472 or 0.49 < s < 0.51 else []}


AIM_L = (79, 0, 5)          # дальняя рука к цели


def far_arm(pose, aim=0.0, add=(0, 0, 0), move=(0, 0), gun=0.0):
    for bone, a, plus in zip(("shoulder_l", "fore_l", "hand_l"), AIM_L, add):
        pose(bone, rot=aim * a + plus, move=move if bone == "shoulder_l" else (0, 0))
    pose("gun_l", rot=gun)


def fly(t, pose, side=0.0, hz=5.0):
    """Летящий плащ: полотнище хлопает волной к концам."""
    f = lambda lag: math.sin(2 * math.pi * (hz * t - lag))
    pose("fly_a1", rot=-0.6 * side + 4 * f(0.0))
    pose("fly_a2", rot=-0.6 * side + 10 * f(0.22))
    pose("fly_b1", rot=-0.7 * side + 3 * f(0.12))
    pose("fly_b2", rot=-0.7 * side + 9 * f(0.36))
    pose("fly_c", rot=-0.5 * side + 3 * f(0.2))


def swap_feet(t, out, back):
    """Ступни стойки перед разворотом в `out` расходятся к выпаду, после `back` — сходятся."""
    if t < out:
        k = keys(t, (out - 0.09, 0), (out, 1, "in"))
        return {"foot_l": (120 * k, 50 * k, 0), "foot_r": (-40 * k, 0, 0)}
    step = keys(t, (back, 1), (back + 0.20, 0))
    drag_r = keys(t, (back + 0.06, 1), (back + 0.28, 0))
    return {"foot_l": (150 * step, 40 * math.sin(math.pi * step), 0), "foot_r": (-100 * drag_r, 28 * math.sin(math.pi * drag_r), 0)}


def attack(t, pose):
    """Мушкет, 1.65 с: два выстрела подряд. Сжалась — рывком развернулась боком (0.20) — ближний ствол в прицел —
    выстрел 0.50, рука взлетела — тем временем поднялся дальний — выстрел 0.70 — вторая отдача сносит всем телом,
    сапоги едут назад — провернула оба пистоля, вернулась."""
    K = lambda *p: keys(t, *p)
    side = lambda u: keys(u, (0, 0), (0.15, -78, "out"), (0.19, -80), (0.24, 96, "in"), (0.32, 84, "out"), (0.55, 80), (0.60, 26, "out"),
                          (0.69, 52), (0.76, 50), (0.81, -140, "out"), (0.98, -112), (1.24, -44), (1.58, 0))
    shooting = 0.20 <= t < 1.22
    dip = K((0, 0), (0.15, 1.25, "out"), (0.19, 1.3), (0.23, 0.2, "in"), (0.34, 0.7), (0.55, 0.62), (0.61, 1.0, "out"), (0.70, 0.7),
            (0.76, 0.7), (0.83, 1.6, "out"), (1.02, 0.8), (1.22, 0.6), (1.58, 0))
    near = K((0.19, 0), (0.29, 1.09, "in"), (0.36, 0.98), (0.42, 1), (1.06, 1), (1.36, 0))
    far = K((0.42, 0), (0.58, 0.55), (0.64, 1.07, "out"), (0.69, 1), (1.06, 1), (1.34, 0))
    r = K((0.54, 0), (0.585, 1, "out"), (0.66, 0.8), (0.98, 0))      # отдача каждой руки — после стоп-кадра
    l = K((0.75, 0), (0.795, 1, "out"), (0.88, 0.9), (1.10, 0))
    first = K((0.55, 0), (0.62, 1, "out"), (0.72, 0.15))
    snap = K((0.76, 0), (0.84, 1, "out"), (1.12, 0))
    first *= 1 - snap
    coil = K((0, 0), (0.15, 1, "out"), (0.19, 1), (0.25, 0, "in"))
    pose("root", rot=2 * coil - 2 * near + 2 * first + 6 * snap, move=(side(t), -4 - 74 * dip))
    pose("spine", rot=8 * coil - 3 * near + 4 * first + 10 * snap)
    pose("chest", rot=10 * coil - 5 * near + 7 * first - 4 * K((0.60, 0), (0.69, 1), (0.76, 0)) + 14 * snap)
    pose("head", rot=-13 * coil + 6 * near - 6 * first - 18 * K((0.77, 0), (0.87, 1, "out"), (1.14, 0)) + spring(t, 0.87, 5))
    spin = -360 * K((1.10, 0), (1.38, 1))
    near_arm(pose, 1 - min(near, 1), near, (-20 * coil + 11 * r + 6 * snap, -14 * coil + 26 * r, 20 * coil + 15 * r),
             (34 * near - 58 * r, 8 * r), gun=spin)
    # Дальняя рука сперва отведена назад для равновесия, потом выходит к цели.
    away = K((0.19, 0), (0.30, 1), (0.42, 1), (0.60, 0))
    far_arm(pose, far, (-30 * away + 16 * coil + 11 * l, -36 * away + 14 * coil + 27 * l, -8 * away + 15 * l), (-52 * l, 0), gun=-spin)
    lag = drag(side, t, 0.10)
    loose(t, pose, 0.22 * lag + spring(t, 0.60, -6, 2.6, 5) + spring(t, 0.81, -12, 2.4, 3.4), 6 * snap + 4 * near, 1.2,
          "shoot" if shooting else "stand", 1.65)
    if not shooting:
        return {"show": ["smirk"] if t > 1.22 else [], **swap_feet(t, 0.20, 1.22)}
    fly(t, pose, 0.12 * lag)
    burst = 0.20 <= t < 0.40 or 0.80 <= t < 0.96
    return {"show": ["coat_fly"] if burst else [], "hide": ["coat"] if burst else [],
            "foot_r": (K((0.20, 60), (0.27, 0, "out"), (0.75, 0), (0.87, -100, "out"), (1.22, -80)), 0, 0),
            "foot_l": (K((0.20, -120), (0.27, 0, "in"), (0.75, 0), (0.89, -70, "out"), (1.22, -110)), K((0.20, 50), (0.27, 0, "in")), 0),
            "stretch": (1 + 0.10 * K((0.20, 1), (0.31, 0)) - 0.03 * snap, 1 - 0.06 * K((0.20, 1), (0.31, 0)) + 0.02 * snap, 0)}


def whirl(t, pose, start, step, rise=26):
    """Пируэт: четыре фазы по `step` секунд; между ними плащ и волосы догоняют тело, на носке — чуть выше."""
    k = min(1.0, max(0.0, (t - start) / (4 * step)))
    phase = ((t - start) / step) % 1.0
    pose("root", move=(0, rise * math.sin(math.pi * k)))
    pose("chest", rot=2.5 * (0.5 - phase))
    pose("hair", rot=9 * (0.5 - phase))
    pose("skirt_l", rot=7 * (phase - 0.5) - 3)
    pose("skirt_r", rot=7 * (phase - 0.5) + 3)


def turning(start, step):
    """Фазы пируэта для плана клипа."""
    return [(round(start + i * step, 4), f"turn{i + 1}") for i in range(4)]


STEP = 2 / 24  # каждая фаза — два кадра


def skill(t, pose):
    """Картечь, 1.85 с. Присед — пируэт, плащ колоколом — на выходе выхватывает из-под плаща картечницу — упёрла,
    выстрел 0.70 — отдача сносит на каблуках — убрала ружьё с доворотом, пистоли снова в руках."""
    K = lambda *p: keys(t, *p)
    side = lambda u: keys(u, (0, 0), (0.16, -50, "out"), (0.50, 30), (0.68, 60), (0.74, 40), (0.86, -190, "out"), (1.06, -270, "out"), (1.33, -262), (1.80, 0))
    body = body_of(t, PLAN["skill"])
    if body == "gun1":  # выхватывает и убирает: ружьё идёт вместе с корпусом
        out = t < 1
        k = K((10 / 24, 0), (13 / 24, 1)) if out else K((29 / 24, 1), (32 / 24, 0))
        pose("root", move=(0, 14 * (1 - k)))
        pose("chest", rot=-7 + 9 * k)
        for part, amp in (("hair", 9), ("skirt_l", 8), ("skirt_r", 8)):
            pose(part, rot=amp * (0.5 - k) * (1 if out else -1))
        return {"slide": side(t)}
    if body in ("gun2", "gun3"):
        lag = drag(side, t, 0.08)
        if body == "gun2":
            drop = K((0.54, 50), (0.60, -26, "in"), (0.66, 0))            # припечатала сапоги
            sweep = K((0.54, -9), (0.62, 3, "out"), (0.69, 1), (0.75, 1))
            jolt = K((0.70, 0), (0.72, 1, "out"), (0.76, 0.6))
            pose("root", move=(-26 * jolt, drop))
            pose("chest", rot=sweep + 5 * jolt)
            pose("hair", rot=-0.5 * lag + spring(t, 0.55, 14, 3, 5))
            pose("skirt_l", rot=-0.4 * lag + spring(t, 0.54, 16, 2.6, 5))
            pose("skirt_r", rot=-0.4 * lag + spring(t, 0.54, 12, 2.6, 5))
            low = K((0.56, 0), (0.60, 1), (0.68, 0))
            return {"slide": side(t), "stretch": (1 + 0.04 * low, 1 - 0.05 * low, 0)}
        settle = K((0.75, 0), (0.92, 1, "out"), (1.25, 0.6))
        pose("root", move=(0, -18 * settle))
        pose("chest", rot=K((0.75, -7), (0.84, 7, "out"), (1.04, 2), (1.25, -4)))
        pose("hair", rot=-0.35 * lag + spring(t, 0.78, -16, 2.4, 3.4))
        pose("skirt_l", rot=-0.25 * lag + spring(t, 0.78, -14, 2.2, 3.2))
        pose("skirt_r", rot=-0.25 * lag + spring(t, 0.78, -18, 2.2, 3.2))
        return {"slide": side(t), "stretch": (1 + 0.05 * K((0.75, 1), (0.88, 0)), 1 - 0.03 * K((0.75, 1), (0.88, 0)), 0)}
    if body.startswith("turn"):
        whirl(t, pose, 4 / 24, STEP)
        return {"slide": side(t)}
    coil = K((0, 0), (0.16, 1, "out")) if t < 0.3 else 0.0
    up = K((1.33, 1), (1.70, 0)) if t > 1 else 0.0
    pose("root", move=(side(t) if t < 0.3 else 0, -4 - 90 * coil - 120 * up))
    pose("spine", rot=6 * coil + 3 * up)
    pose("chest", rot=8 * coil + 4 * up)
    pose("head", rot=-8 * coil - 4 * up)
    near_arm(pose, 1 - 0.55 * up, 0, (-16 * coil + 30 * up, 40 * up, 0), gun=-360 * K((1.33, 0), (1.62, 1)))
    far_arm(pose, 0, (10 * coil + 60 * up, 30 * up, 0), gun=360 * K((1.33, 0), (1.62, 1)))
    loose(t, pose, 0.24 * drag(side, t, 0.10) - 8 * coil, 26 * K((0.10, 0), (0.24, 1), (0.5, 0)), 1.3, "stand", 1.75)
    x = {"show": ["smirk"] if t > 1.3 else ["roar"] if 0.1 < t < 0.3 else [], **swap_feet(t, 0.20, 1.33)}
    if t > 1:
        x["slide"] = side(t)
    return x


RAIN = (18 / 24, 42 / 24)     # этот кусок игра крутит, пока летят пули: всё в нём повторяется ровно раз в секунду
FINALE = 48 / 24              # двойной выстрел последней волны
ULT = [(RAIN[0] + i / 8, "rl"[i % 2]) for i in range(8)] + [(FINALE, "r"), (FINALE, "l")]


def ult(t, pose):
    """Свинцовый ливень, 3.0 с. Крутит пистоли с ухмылкой — впечатала сапоги в широкую стойку — шквал с двух рук:
    стволы частят по очереди и ходят веером, плащ бьётся за спиной — вскинула оба и двойной выстрел — сдувает дым."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["ult"])
    a, b = RAIN

    def shot(hand):
        return max([keys(t, (s, 0), (s + 0.035, 1, "out"), (s + 0.15, 0)) for s, h in ULT[:-2] if h == hand] + [0.0])

    r, l = shot("r"), shot("l")
    rain = K((a - 0.02, 0), (a, 1), (b, 1), (b + 0.06, 0))
    fan = rain * math.sin(2 * math.pi * (t - a))                       # один взмах веера за круг
    lift = K((b, 0), (b + 0.13, 1, "out"), (FINALE - 0.07, 0.95), (FINALE, 0, "in"))
    big = K((FINALE, 0), (FINALE + 0.06, 1, "out"), (FINALE + 0.36, 0))
    side = lambda u: keys(u, (0, 0), (0.50, -80, "out"), (0.64, 90, "in"), (0.72, 60), (b, 60), (FINALE, 100), (FINALE + 0.09, -130, "out"), (2.42, -90), (2.78, 0))
    dip = K((0, 0), (0.40, 0.3), (0.54, 1.2, "out"), (0.66, 1.25), (0.74, 1.0), (b, 1.0), (FINALE - 0.04, 0.45), (FINALE + 0.09, 1.8, "out"), (2.40, 0.7), (2.72, 0))
    aim = K((0.54, 0), (0.67, 1.06, "in"), (0.74, 1), (2.36, 1), (2.58, 0))
    up = 13 * K((0.60, 0), (0.72, 1), (2.30, 1), (2.52, 0))            # враги выше по экрану
    twirl = K((0.06, 0), (0.54, 3, "lin"))
    pose("root", rot=-3 * aim + 4 * big + 1.2 * fan, move=(side(t) - 20 * (r + l) + 14 * fan, -4 - 74 * dip + 7 * (r + l)))
    pose("spine", rot=-4 * aim + 3 * (r + l) + 8 * big + 6 * lift)
    pose("chest", rot=-5 * aim + 8 * r - 5 * l + 12 * big + 8 * lift + 2 * fan)
    lag = drag(side, t, 0.10)
    blow = K((2.52, 0), (2.68, 1), (2.86, 1), (3.0, 0))              # ствол к губам
    near_arm(pose, 1 - min(aim, 1), aim, (up + 11 * fan + 12 * r + 30 * lift + 26 * big + 18 * blow, 20 * r + 26 * lift + 24 * big - 8 * blow, 13 * r + 16 * big - 22 * blow),
             (34 * aim - 48 * r - 60 * big, 0), gun=-360 * twirl)
    spread = K((0.05, 0), (0.2, 1), (0.5, 0))
    far_arm(pose, aim, (30 * spread + up - 12 * fan + 11 * l + 34 * lift + 30 * big, 40 * spread + 20 * l + 28 * lift + 26 * big, 14 * l + 16 * big),
            (-44 * l - 56 * big, 0), gun=360 * twirl)
    if body == "stand":
        loose(t, pose, 0.22 * lag, 0, 1.3, "stand", 3.0)
        pose("head", rot=8 * aim + 7 * blow)
        x = {"show": ["smirk"] if t < 0.5 else ["blink"] if 2.62 < t < 2.9 else []}
        return x | swap_feet(t, 0.60, 2.42)
    pose("head", rot=8 * aim - 4 * (r + l) - 12 * big - 8 * lift)
    after = spring(t, FINALE + 0.04, -12, 2.2, 3) if t > FINALE else 0.0
    loose(t, pose, 0.22 * lag + after + 3 * wave(t, 4), 5 * aim, 1.6, "shoot", 1.0)
    fly(t, pose, 0.1 * lag + 0.5 * after, 5)
    return {"show": ["coat_fly"], "hide": ["coat"],
            "foot_r": (K((0.60, 60), (0.68, 0, "out"), (FINALE, 0), (FINALE + 0.12, -100, "out")) - 30 * K((0.64, 0), (0.70, 1)), 0, 0),
            "foot_l": (K((0.60, -110), (0.68, 0, "in"), (FINALE, 0), (FINALE + 0.12, -75, "out")) + 40 * K((0.64, 0), (0.70, 1)), 0, 0),
            "stretch": (1 + 0.08 * K((0.60, 1), (0.70, 0)) + 0.04 * big, 1 - 0.07 * K((0.60, 1), (0.70, 0)) - 0.03 * big, 0)}


def hit(t, pose):
    """Попадание, 0.95 с: согнуло, шляпа и волосы хлестнули вперёд, пистоль мотнуло, шаг назад, злой взгляд."""
    K = lambda *p: keys(t, *p)
    k = K((0, 0), (0.06, 1, "out"), (0.20, 0.9), (0.46, 0.4), (0.86, 0))
    lag = K((0.02, 0), (0.12, 1, "out"), (0.30, -0.45), (0.48, 0.24), (0.66, 0))
    side = lambda u: keys(u, (0, 0), (0.08, -130, "out"), (0.26, -200, "out"), (0.46, -180), (0.88, 0))
    pose("root", rot=6 * k, move=(side(t), -4 - 90 * K((0.04, 0), (0.24, 1, "in"), (0.44, 0.6), (0.86, 0))))
    pose("spine", rot=12 * k)
    pose("chest", rot=K((0, 0), (0.08, 17, "out"), (0.28, -9), (0.48, -8), (0.86, 0)))
    pose("head", rot=K((0, 0), (0.07, -26, "out"), (0.22, 15), (0.42, 4), (0.8, 0)), move=(14 * lag, -8 * k))
    near_arm(pose, 1, 0, (28 * lag, 46 * k + 20 * lag, -22 * lag))
    pose("shoulder_l", rot=52 * lag + 16 * k)
    pose("fore_l", rot=34 * lag + 20 * k)
    pose("hand_l", rot=26 * lag)
    loose(t, pose, 0.24 * drag(side, t, 0.10) - 16 * lag, 10 * lag, 1.2, "stand", 0.95)
    return {"show": ["grit"] if t < 0.74 else [],
            "stretch": (1 - 0.05 * K((0, 0), (0.05, 1), (0.16, 0)), 1 + 0.03 * K((0, 0), (0.05, 1), (0.16, 0)), 12),
            "foot_r": (K((0.05, 0), (0.22, -240, "out"), (0.60, -240), (0.88, 0)), K((0.05, 0), (0.13, 50), (0.22, 0, "in"), (0.60, 0), (0.74, 40), (0.88, 0)), 0)}


def wounded(t, pose):
    """Раненая стойка, 3 с по кругу: на колене, опирается на пистоль, тяжело и неровно дышит, плечи ходят."""
    s = t / 3.0
    b = 0.5 - 0.5 * math.cos(4 * math.pi * s)
    heavy = b ** 0.7 * (1 + 0.25 * wave(s, 1))
    pose("root", move=(3 * wave(s, 1), -2 + 4 * heavy))
    pose("spine", rot=1.6 * heavy - 1.2, scale=(1, 1 + 0.012 * heavy))
    pose("chest", rot=2.4 * heavy - 2, scale=(1 + 0.022 * heavy, 1 + 0.014 * heavy))
    pose("head", rot=-2.6 * heavy + 1.6 + 1.2 * wave(s, 1, 0.2))
    near_arm(pose, 0, 0, (-7 + 1.6 * heavy, 5 - 1.6 * heavy, 2))
    far_arm(pose, 0, (13 - 2 * heavy, 3 + 2 * heavy, 14 + 2 * wave(s, 2, 0.3)))
    for name, amp, lagg in (("hair1", 3.0, 0.2), ("hair2", 3.0, 0.32), ("feather1", 1.6, 0.1), ("feather2", 4.0, 0.26)):
        pose(name, rot=amp * wave(s, 2, lagg))
    return {}


def death(t, pose):
    """Поражение, 2.1 с. Удар — шатается, пистоль выпадает — рушится на колено, полы и волосы догоняют —
    второй пистоль выскальзывает, голова падает, шляпа закрывает глаза."""
    K = lambda *p: keys(t, *p)
    if body_of(t, PLAN["death"]) == "stand":
        hurt = K((0, 0), (0.12, 1, "out"), (0.46, 0.75), (0.66, 0.5))
        sink = K((0.40, 0), (0.66, 1, "in"))
        side = lambda u: keys(u, (0, 0), (0.12, -150, "out"), (0.36, -60), (0.50, -110), (0.66, -40))
        pose("root", rot=4 * hurt, move=(side(t), -4 - 420 * sink))
        pose("spine", rot=11 * hurt - 16 * sink)
        pose("chest", rot=13 * hurt - 18 * sink)
        pose("head", rot=-18 * hurt - 10 * sink)
        # Ближняя рука падает по своей стороне, не через корпус; к колену обе уже там, где их ждёт следующий рисунок.
        jerk = K((0, 0), (0.10, 1, "out"), (0.36, 0))
        down = K((0.10, 1), (0.42, 0, "in"))
        near_arm(pose, down, 0, (-16 * jerk + 16 * sink, -14 * jerk + 10 * sink, 0))
        far_arm(pose, 0, (34 * jerk - 14 * K((0.30, 0), (0.44, 1), (0.60, 0)) + 26 * sink, 26 * jerk + 6 * sink, 8 * jerk))
        loose(t, pose, 0.26 * drag(side, t), 26 * sink, 1.2, "stand", 2.1)
        k = keys(t, (0.30, 0), (0.62, 1, "in"), (0.68, 0.96, "out"))
        x = {"show": ["grit"], "foot_r": (-210 * sink, -40 * sink, -44 * sink), "foot_l": (150 * sink, 0, 0)}
        if t >= 0.30:
            x["loose"] = {"gun_l": (GRIP_L, (1420, 2350), 58, k)}
        return x
    thud = K((0.66, 1), (0.80, -0.3, "out"), (0.96, 0.12), (1.10, 0))
    slump = K((0.70, 0), (1.30, 0.8, "out"), (1.9, 1))
    pose("root", move=(0, -34 * thud - 8 * slump))
    pose("spine", rot=-6 * thud - 5 * slump)
    pose("chest", rot=-8 * thud - 7 * slump)
    pose("head", rot=-10 * thud - 5 * slump + spring(t, 0.70, -6, 2.4, 4), move=(4 * slump, -8 * slump))
    near_arm(pose, 0, 0, (2 + 6 * slump + 5 * thud, 6 * slump + 5 * thud, 4 * slump))
    far_arm(pose, 0, (13 - 14 * slump, 3 - 2 * slump, 4 * slump))
    for name, amp in (("hair1", 16), ("hair2", 14), ("feather1", 10), ("feather2", 18)):
        pose(name, rot=spring(t, 0.66, amp, 1.9, 3.2) + (6 * slump if name.startswith("hair") else 0))
    drop = keys(t, (1.02, 0), (1.26, 1, "in"), (1.32, 0.94, "out"), (1.38, 1, "in"))
    where = {"gun_l": (moved(ARM_BONES, KR, KL)["gun_l"][0], (1420, 2350), 58, 1.0)}
    if t >= 1.02:
        where["gun_r"] = (moved(ARM_BONES, KR, KL)["gun_r"][0], (420, 2385), -100, drop)
    x = {"loose": where, "stretch": (1 + 0.06 * max(thud, 0), 1 - 0.07 * max(thud, 0), 0),
         "hide": ["arm_l", "fore_l"], "show": ["sleeve_l", "fore_sleeve_l", "open_l"]}
    if t >= 1.06:
        x["hide"], x["show"] = ["arm_l", "fore_l", "arm_r"], ["sleeve_l", "fore_sleeve_l", "open_l", "sleeve_r", "open_r"]
    return x


def victory(t, pose):
    """Победа, 3 с по кругу: машет V-знаком и покачивает головой — подскок — на одной ножке, подмигивает,
    придерживая шляпу, каблучок болтается — подскок обратно."""
    K = lambda *p: keys(t, *p)
    beat = lambda lag=0.0: math.sin(2 * math.pi * (t / 0.75 - lag))
    second = body_of(t, PLAN["victory"]) == "win2"
    # Смена рисунка — в верхней точке прыжка.
    hop = K((0, 90), (0.14, 0, "in"), (1.36, 0), (1.50, 90, "out"), (1.64, 0, "in"), (2.86, 0), (3.0, 90, "out"))
    low = K((0.12, 0), (0.20, 1, "out"), (0.40, 0), (1.18, 0), (1.32, 0.9), (1.40, 0), (1.62, 0), (1.70, 1, "out"), (1.92, 0), (2.68, 0), (2.82, 0.9), (2.90, 0))
    since = t - 1.62 if second else t - 0.12
    land = lambda size, hz=2.4: spring(since, 0, size, hz, 4.0)
    calm = K((0, 0), (0.4, 1), (1.2, 1), (1.4, 0)) if not second else K((1.5, 0), (1.95, 1), (2.7, 1), (2.9, 0))
    lift = hop / 90
    pose("root", move=(0, hop))
    pose("plume", rot=7 * calm * beat(0.35) + land(-16) - 8 * lift)
    pose("skirt_l", rot=2.5 * calm * beat(0.3) + land(-9) - 7 * lift)
    pose("skirt_r", rot=2.5 * calm * beat(0.3) + land(9) + 7 * lift)
    if second:
        pose("chest", rot=1.2 * calm * beat(0.1) + land(2.5))
        pose("head", rot=2.4 * calm * beat(0.2) + land(-3))
        pose("arm", rot=5 * calm * beat(0.25) + land(9) - 8 * lift)
        pose("kick", rot=6 * calm * beat(0.0) + land(-8))
    else:
        pose("chest", rot=1.4 * calm * beat(0.0) + land(2))
        pose("head", rot=3.0 * calm * beat(0.15) + land(-3))
        pose("arm", rot=7 * calm * math.sin(2 * math.pi * (t / 0.375)) + land(-6))
    breath = 0.012 * calm * beat(0.05)
    return {"stretch": (1 + 0.045 * low - 0.02 * lift - 0.5 * breath, 1 - 0.06 * low + 0.03 * lift + breath, 0)}


def entry(t, pose):
    """Выход в бой, 1.6 с: спрыгнула с рея, плащ и волосы куполом, приземлилась в присед, встала, прокрутила пистоль."""
    K = lambda *p: keys(t, *p)
    high = K((0, 640), (0.10, 620), (0.42, 0, "in"))  # остальную высоту добавляет игра
    land = K((0.42, 0), (0.47, 1, "out"), (0.66, 0.85), (1.02, 0))
    air = K((0, 1), (0.40, 1), (0.46, 0))
    side = lambda u: keys(u, (0, -260), (0.42, 0, "lin"), (0.52, 30, "out"), (0.9, 0))
    pose("root", move=(side(t), -4 + high - 330 * land))
    pose("spine", rot=-8 * land + 5 * air)
    pose("chest", rot=-12 * land + 6 * air)
    pose("head", rot=9 * land - 8 * air + spring(t, 0.47, -6))
    near_arm(pose, K((0.7, 0.2), (1.1, 1)), 0, (-40 * air - 26 * land, -30 * air - 10 * land, 0), gun=-360 * K((0.86, 0), (1.40, 2)))
    far_arm(pose, 0, (62 * air + 30 * land, 24 * air + 14 * land, 0))
    loose(t, pose, 0.12 * drag(side, t) + spring(t, 0.46, 10, 2, 3), 44 * air + spring(t, 0.44, 22, 1.8, 3.4), 1.3, "stand", 1.6)
    tuck = high
    return {"show": ["roar"] if t < 0.44 else ["smirk"] if t > 1.05 else [],
            "foot_l": (20 * air + 130 * land, tuck + 90 * air, 0), "foot_r": (-20 * air - 110 * land, tuck + 20 * air, -14 * air),
            "stretch": (1 - 0.06 * air + 0.07 * K((0.42, 0), (0.47, 1), (0.60, 0)), 1 + 0.07 * air - 0.08 * K((0.42, 0), (0.47, 1), (0.60, 0)), 0)}


def guard(t, pose):
    """Блок, 0.75 с: стволы накрест перед лицом, удар проскальзывает, её двигает назад на каблуках."""
    K = lambda *p: keys(t, *p)
    up = K((0, 0), (0.09, 1, "out"), (0.42, 1), (0.72, 0))
    push = K((0.10, 0), (0.17, 1, "out"), (0.36, 0.8), (0.72, 0))
    pose("root", move=(-90 * push, -4 - 80 * up))
    pose("spine", rot=5 * push - 3 * up)
    pose("chest", rot=6 * push - 5 * up)
    pose("head", rot=-6 * push - 4 * up)
    near_arm(pose, 1 - up, 0, (52 * up, 78 * up - 6 * push, 18 * up))
    far_arm(pose, 0, (-22 * up, 150 * up + 6 * push, 6 * up))
    loose(t, pose, -12 * push + spring(t, 0.2, 8), 4 * up, 1.1, "stand", 0.75)
    return {"show": ["grit"] if 0.04 < t < 0.5 else [], "z": {"gun_l": 0.62, "arm_l": 0.64},
            "foot_r": (-90 * push - 40 * up, 0, 0), "foot_l": (-90 * push + 50 * up, 0, 5 * push)}


def dodge(t, pose):
    """Уклонение, 0.9 с: пропустила удар пируэтом назад — плащ веером, шляпа на месте, ухмылка."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["dodge"])
    side = lambda u: keys(u, (0, 0), (0.07, 30, "out"), (0.40, -330, "out"), (0.56, -320), (0.90, 0))
    dip = K((0, 0), (0.07, 1, "out"), (0.24, -0.3), (0.42, 1.1), (0.58, 0.6), (0.88, 0))
    pose("root", move=(side(t), -4 - 70 * dip))
    if body.startswith("turn"):
        whirl(t, pose, 2 / 24, STEP, 44)
        return {"slide": side(t)}
    pose("spine", rot=6 * dip)
    pose("chest", rot=6 * dip)
    pose("head", rot=-8 * dip)
    near_arm(pose, 1, 0, (-16 * dip, 0, 0))
    far_arm(pose, 0, (30 * dip, 16 * dip, 0))
    loose(t, pose, 0.22 * drag(side, t, 0.10), 16 * K((0.30, 0), (0.40, 1), (0.62, 0)), 1.2, "stand", 0.9)
    fwd = side(t)
    lift = K((0.58, 0), (0.70, 1), (0.88, 0))
    return {"show": ["smirk"] if t > 0.4 else [],
            "foot_r": (fwd, 30 * lift, 0), "foot_l": (fwd, 46 * K((0.62, 0), (0.76, 1), (0.88, 0)), 0)}


def gesture(t, pose):
    """Жест в стойке, 2.6 с: подбросила ближний пистоль, поймала, прокрутила, сдула невидимую пыль со ствола."""
    K = lambda *p: keys(t, *p)
    s = t / 2.6
    toss = K((0.34, 0), (0.92, 1, "lin"))
    air = 0.34 <= t < 0.92
    dip = K((0.10, 0), (0.28, 1), (0.40, -0.4), (0.60, 0), (0.92, 0.7, "in"), (1.1, 0))
    blow = K((1.45, 0), (1.72, 1), (2.10, 1), (2.45, 0))
    pose("root", move=(8 * wave(s, 1), -6 - 34 * dip))
    pose("chest", rot=1.5 * dip, move=(0, 4 * dip))
    pose("head", rot=10 * K((0.3, 0), (0.55, 1), (0.8, 0.6), (1.0, 0)) + 7 * blow)
    near_arm(pose, 1, 0, (-10 * dip + 18 * blow, -10 * dip - 8 * blow, -22 * blow), gun=-360 * K((1.0, 0), (1.42, 2)))
    far_arm(pose, 0, (3 * wave(s, 1), 3 * wave(s, 1, 0.1), 3 * wave(s, 1, 0.2)))
    loose(t, pose, 2 * wave(s, 1), 2 * dip, 1.2, "stand", 2.6)
    x = {"show": ["blink"] if 1.80 < t < 2.08 else ["smirk"] if 0.95 < t < 1.4 else []}
    if air:
        x["loose"] = {"gun_r": (GRIP_R, (430, 930 - 520 * 4 * toss * (1 - toss)), -159 - 720 * toss, 1.0)}
        x["hide"], x["show"] = ["arm_r"], x["show"] + ["sleeve_r", "open_r"]
    return x


def body_of(t, plan):
    name = "stand"
    for start, body in plan:
        if t >= start - 1e-3:
            name = body
    return name


PLAN = {
    "attack": [(0, "stand"), (0.20, "shoot"), (1.22, "stand")],
    "skill": [(0, "stand"), *turning(4 / 24, STEP)[:3], (10 / 24, "gun1"), (13 / 24, "gun2"), (18 / 24, "gun3"), (29 / 24, "gun1"), (32 / 24, "stand")],
    "ult": [(0, "stand"), (0.60, "shoot"), (2.42, "stand")],
    "death": [(0, "stand"), (0.66, "kneel")],
    "dodge": [(0, "stand"), *turning(2 / 24, STEP), (10 / 24, "stand")],
    "wounded": [(0, "kneel")],
    "victory": [(0, "win1"), (1.5, "win2")],
}
SHOTS = {"attack": [(0.50, "muzzle_r"), (0.70, "muzzle_l")], "skill": [(0.70, "muzzle_r")], "ult": [(s, "muzzle_" + h) for s, h in ULT]}
CLIPS = {"idle": (4.0, 2, idle), "attack": (1.65, 1, attack, PLAN["attack"]), "skill": (1.85, 1, skill, PLAN["skill"]),
         "ult": (3.0, 1, ult, PLAN["ult"]), "hit": (0.95, 1, hit), "death": (2.1, 1, death, PLAN["death"]), "victory": (3.0, 2, victory, PLAN["victory"]),
         "entry": (1.6, 1, entry), "wounded": (3.0, 2, wounded, PLAN["wounded"]), "guard": (0.75, 1, guard),
         "dodge": (0.9, 1, dodge, PLAN["dodge"]), "gesture": (2.6, 1, gesture)}
