"""Дрейк — эфирный рыцарь. Позы — цельные рисунки с костями (drawn.py): меч, щит, голова и полы плаща гнутся отдельно.
Лицом вправо; тяжёлый, но не медленный: ведёт щитом, бьёт мечом."""
import json
import math
import os

from drawn import Part, drawn_body
from moves import keys, spring, wave
from knight_poses import AT, POSES, STILL, VIEW  # разметка рисунков

BODIES = {}
STEEL = (0.62, 0.86, 1.0, 0.9)
TRAIL = (26, 1 / 300)
STRANDS = ((0.0, 0.0), (0.25, 0.25), (0.40, 0.12), (0.62, 0.7), (0.74, 0.3), (0.88, 0.95), (0.96, 0.6), (1.0, 0.0))


def knight(name, foot, waist, neck, parts, at=AT, scale=1.0, blade=None):
    """`blade` — основание и остриё клинка на рисунке: по ним тянется след."""
    body = drawn_body(name, foot, at, waist, neck, {k: Part(*v) for k, v in parts.items()}, scale=scale, still=STILL, bend=(1, 1))
    if blade:
        move = lambda p: (at[0] + (p[0] - foot[0]) * scale, at[1] + (p[1] - foot[1]) * scale)
        body.TRAILS = {"blade": ("arm_r", move(blade[0]), move(blade[1]), STEEL)}
    return body


AREAS = json.load(open(os.path.join(os.path.dirname(__file__), "../../../art/2d/knight/puppet/areas.json")))  # puppet_parts.py
for key, spec in POSES.items():
    spec = spec | {"parts": {k: (v[0], v[1], AREAS[f"{key}/{k}"], *v[3:]) for k, v in spec["parts"].items()}}
    BODIES[key] = knight(**spec)
STAND = BODIES.pop("stand")
for body in BODIES.values():
    body.TRAILS = body.TRAILS or STAND.TRAILS
HEEL, AXIS, BEND, tune = STAND.HEEL, STAND.AXIS, STAND.BEND, STAND.tune
BONES, PIECES, DEFAULT, TRAILS, TRACK = STAND.BONES, STAND.PIECES, STAND.DEFAULT, STAND.TRAILS, STAND.TRACK
F = 1 / 24


def body_of(t, plan):
    name = "stand"
    for start, body in plan:
        if t >= start - 1e-3:
            name = body
    return name


def coat(pose, rot, late=0.0):
    pose("cape", rot=rot)
    pose("cape_f", rot=0.6 * rot + late)


def idle(t, pose):
    """Стойка, 3 с по кругу: ровное дыхание, щит чуть ходит, меч покачивается, ветер в полах."""
    s = t / 3.0
    b = 0.5 - 0.5 * math.cos(2 * math.pi * s)
    pose("root", rot=0.35 * wave(s, 1, 0.2))
    pose("chest", rot=-0.7 * wave(s, 1, 0.1), move=(0, 7 * b), scale=(1 + 0.012 * b, 1 + 0.009 * b))
    pose("head", rot=1.3 * wave(s, 1, 0.3), move=(0, 2 * b))
    pose("arm_r", rot=1.8 * wave(s, 1, 0.38), move=(0, 4 * b))
    pose("shield", rot=-0.9 * wave(s, 1, 0.25), move=(0, 5 * b))
    coat(pose, 2.6 * wave(s, 1, 0.25) + 1.1 * wave(s, 2, 0.1), 0.8 * wave(s, 2, 0.4))
    return {}


HIT = 15 * F  # меч достаёт врага


def attack(t, pose):
    """Удар мечом, 1.55 с. Нырнул за щит и побежал (игра ведёт к цели 0.08–0.38) — щитом отвёл оружие, меч
    взлетел — рубанул наискось (0.625), задержал клинок — отошёл за щитом."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["attack"])
    x = {"trail": {"blade": K((12 * F, 0), (13 * F, 1), (HIT + 0.04, 1), (HIT + 0.16, 0))}}
    if body == "run":
        return x | running(t, pose, 2 * F, 9 * F)
    if body == "wind":
        k = K((9 * F, 0), (12 * F, 1, "out"), (13 * F, 1.05))
        drop = K((12.6 * F, 0), (15 * F, 1, "in"))  # клинок рушится вперёд ещё на замахе: здесь он на чистом фоне
        shove = K((9 * F, 1), (12 * F, 0))
        pose("root", rot=3 * k - 5 * shove - 7 * drop, move=(-34 * k + 60 * shove + 90 * drop, -20 * drop))
        pose("chest", rot=4 * k - 6 * shove - 10 * drop)
        pose("head", rot=-3 * k)
        pose("arm_r", rot=-14 * (1 - min(k, 1)) + 13 * k - 78 * drop)
        pose("shield", rot=-3 * shove, move=(16 * shove, 4 * shove))
        coat(pose, -7 * shove + 5 * k)
        return x | {"stretch": (1 - 0.02 * k, 1 + 0.025 * k, 8)}
    if body == "cut":
        thud = K((HIT, 1), (HIT + 0.12, -0.3, "out"), (HIT + 0.26, 0.1), (HIT + 0.36, 0))
        lift = K((HIT + 0.24, 0), (26 * F, 1))
        pose("root", rot=-1.5 * thud + 2 * lift, move=(26 * thud, -12 * thud))
        pose("chest", rot=-3.5 * thud + 3 * lift)
        pose("head", rot=2 * thud - 2 * lift)
        pose("shield", rot=3 * thud)
        coat(pose, spring(t, HIT, 15, 2.0, 3) + 5 * lift)
        return x | {"stretch": (1 + 0.05 * max(thud, 0), 1 - 0.05 * max(thud, 0), 0)}
    if body == "back":
        return x | stepping(t, pose, 26 * F, 33 * F)
    if t > 1:
        return x | settling(t, pose, 33 * F)
    k = K((0, 0), (2 * F, 1, "out"))
    pose("chest", rot=-3 * k)
    pose("shield", rot=-3 * k, move=(20 * k, 0))
    return x | {"stretch": (1 + 0.03 * k, 1 - 0.05 * k, 0)}


BANGS = (5 * F, 11 * F)  # меч бьёт по щиту


def skill(t, pose):
    """Вызов, 1.7 с. Дважды гремит мечом о щит — выпрямился: «Ну, кто смелый?» — рёв, эфир вспыхивает (0.71)."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["skill"])
    if body == "bang":
        ring = sum(spring(t, b, 1, 7, 9) for b in BANGS)
        near = max(K((b, 1), (b + 0.10, 0, "out")) if t >= b - 1e-3 else 0 for b in BANGS)
        pose("root", rot=-1.6 * near, move=(26 * near, -8 * near))
        pose("chest", rot=-2.6 * near - 1.4 * ring)
        pose("head", rot=1.6 * near + 2 * ring)
        coat(pose, 8 * near + 5 * ring)
        return {"stretch": (1 + 0.03 * near + 0.012 * ring, 1 - 0.035 * near - 0.016 * ring, 0)}
    if t > 1.4:
        return settling(t, pose, 35 * F)
    if body == "roar" and t > 0.55:
        burst = K((14 * F, 0), (17 * F, 1, "out"), (1.20, 0.8), (1.42, 0))
        shake = 0.7 * math.sin(2 * math.pi * 11 * t) * K((16 * F, 0), (18 * F, 1), (1.0, 1), (1.15, 0))
        pose("root", rot=2.4 * burst, move=(-10 * burst, 16 * burst))
        pose("chest", rot=3 * burst + shake, move=(0, 18 * burst), scale=(1 + 0.045 * burst, 1 + 0.02 * burst))
        pose("head", rot=5 * burst - shake, move=(0, 8 * burst))
        pose("arm_r", rot=5.5 * burst - 0.6 * shake)
        pose("shield", rot=1.6 * burst + 0.4 * shake)
        coat(pose, -11 * burst + 3 * wave(t, 5) * burst)
        return {"stretch": (1 + 0.02 * burst, 1 + 0.035 * burst, 0)}
    # Отвёл меч для удара о щит.
    k = K((0, 0), (3 * F, 1, "out"), (5 * F, 0.6)) if t < 6 * F else K((7 * F, 0.3), (9 * F, 1, "out"), (11 * F, 0.6))
    pose("root", rot=1.8 * k, move=(-16 * k, 0))
    pose("chest", rot=3 * k)
    pose("head", rot=-3 * k)
    pose("arm_r", rot=5 * k)
    coat(pose, -6 * k)
    return {"stretch": (1 - 0.01 * k, 1 + 0.015 * k, 0)}


SLAM = 21 * F  # щит вбит в палубу


def ult(t, pose):
    """Эфирная стена, 2.6 с. Вскинул щит над головой, замер, собрав свет, — прыжок — вбил щит в палубу (0.875),
    стена пошла в стороны, держит её плечом — поднялся."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["ult"])
    if body == "lift":
        k = K((4 * F, 0), (10 * F, 1, "out"), (18 * F, 1.1))
        jump = K((14 * F, 0), (18 * F, 1, "out"), (20 * F, 0.6, "in"))
        glow = 0.6 * math.sin(2 * math.pi * 9 * t) * K((8 * F, 0), (14 * F, 1))
        pose("root", rot=2.5 * k, move=(40 * jump, 150 * jump))
        pose("chest", rot=3 * k + 0.5 * glow)
        pose("head", rot=2 * k)
        pose("arms", rot=-14 * (1 - min(k, 1)) + 7 * jump + 0.5 * glow, move=(0, -60 * (1 - min(k, 1))))
        coat(pose, 9 * k - 26 * jump)
        return {"stretch": (1 - 0.03 * jump, 1 + 0.05 * jump, 0)}
    if body == "plant":
        thud = K((20 * F, 1), (SLAM, 1), (SLAM + 0.16, -0.25, "out"), (SLAM + 0.32, 0.1), (SLAM + 0.45, 0))
        hold = K((SLAM + 0.2, 0), (SLAM + 0.5, 1), (2.0, 1), (2.15, 0))
        push = 0.7 * math.sin(2 * math.pi * 8 * t) * hold * K((1.2, 1), (1.9, 0.2))
        pose("chest", rot=-4 * thud - 1.5 * hold + 0.4 * push)
        pose("head", rot=-5 * thud + 4 * hold)
        pose("shield", rot=0.35 * push, move=(0, -14 * max(thud, 0)))
        coat(pose, spring(t, SLAM, -22, 1.7, 2.4) - 7 * hold + 3 * wave(t, 3) * hold)
        return {"stretch": (1 + 0.06 * max(thud, 0), 1 - 0.08 * max(thud, 0), 0)}
    if t > 1:
        return settling(t, pose, 51 * F)
    k = K((0, 0), (4 * F, 1, "out"))
    pose("chest", rot=-4 * k)
    pose("shield", rot=5 * k)
    return {"stretch": (1 + 0.03 * k, 1 - 0.06 * k, 0)}


def hit(t, pose):
    """Попадание, 0.8 с: приняло щитом и бронёй — корпус отбросило, щит мотнуло, тут же собрался."""
    K = lambda *p: keys(t, *p)
    k = K((0, 0), (0.06, 1, "out"), (0.20, 0.7), (0.72, 0))
    lag = K((0.02, 0), (0.12, 1, "out"), (0.30, -0.35), (0.48, 0.15), (0.62, 0))
    pose("root", rot=2 * k)
    pose("chest", rot=6 * lag + 2 * k)
    pose("head", rot=-9 * lag)
    pose("shield", rot=3 * lag, move=(-10 * lag, 4 * lag))
    pose("arm_r", rot=5 * lag)
    coat(pose, -12 * lag)
    return {"slide": -80 * k, "stretch": (1 - 0.02 * k, 1 - 0.02 * k, 0)}


def guard(t, pose):
    """Блок, 0.75 с: ушёл за щит, удар проскрёб его назад, оттолкнул."""
    K = lambda *p: keys(t, *p)
    push = K((0.10, 0), (0.17, 1, "out"), (0.40, 0.8), (0.72, 0))
    x = {"slide": -56 * push}
    if body_of(t, PLAN["guard"]) == "guard":
        jolt = K((0.10, 0), (0.14, 1, "out"), (0.30, 0.2), (0.40, 0.2), (0.48, -0.6, "out"), (0.54, -0.4))
        pose("chest", rot=3 * jolt)
        pose("head", rot=-3 * jolt)
        pose("shield", rot=5 * jolt, move=(-44 * jolt, 0))
        coat(pose, spring(t, 0.12, -12, 2.0, 3.5))
        return x | {"stretch": (1 - 0.03 * max(jolt, 0), 1, 0)}
    return x | settling(t, pose, 13 * F)


def wounded(t, pose):
    """Раненая стойка, 3 с по кругу: на колене, опёрся на меч, тяжело дышит."""
    s = t / 3.0
    b = (0.5 - 0.5 * math.cos(4 * math.pi * s)) ** 0.8
    pose("chest", rot=1.2 - 2.2 * b, move=(0, 6 * b), scale=(1 + 0.014 * b, 1 + 0.011 * b))
    pose("head", rot=-1.5 + 2.8 * b + 1.2 * wave(s, 1, 0.2), move=(0, 3 * b))
    coat(pose, 2 * wave(s, 1, 0.2))
    return {}


def death(t, pose):
    """Поражение, 1.9 с: удар прошёл мимо щита, качнулся — рухнул на колено, повис на мече, голова упала."""
    K = lambda *p: keys(t, *p)
    if body_of(t, PLAN["death"]) == "roar":
        hurt = K((0, 0), (0.12, 1, "out"), (0.36, 0.6), (0.5, 0.9))
        sink = K((0.28, 0), (0.5, 1, "in"))
        pose("root", rot=4 * hurt)
        pose("chest", rot=8 * hurt - 15 * sink)
        pose("head", rot=-9 * hurt - 7 * sink)
        pose("shield", rot=4 * hurt - 3 * sink)
        pose("arm_r", rot=5 * hurt)
        coat(pose, -11 * hurt + 10 * sink)
        return {"slide": -80 * hurt, "stretch": (1 + 0.06 * sink, 1 - 0.16 * sink, 0)}
    thud = K((0.5, 1), (0.66, -0.25, "out"), (0.82, 0.1), (0.95, 0))
    slump = K((0.62, 0), (1.25, 0.8, "out"), (1.8, 1))
    pose("chest", rot=-5 * thud - 5 * slump, move=(0, -8 * slump))
    pose("head", rot=-7 * thud - 11 * slump, move=(4 * slump, -12 * slump))
    coat(pose, spring(t, 0.5, 14, 1.6, 2.6))
    return {"slide": -80 * K((0.5, 1), (0.85, 0)), "stretch": (1 + 0.05 * max(thud, 0), 1 - 0.07 * max(thud, 0) - 0.02 * slump, 0)}


def victory(t, pose):
    """Победа, 3 с по кругу: меч на плече, щит у ноги, посмеивается."""
    s = t / 3.0
    b = 0.5 - 0.5 * math.cos(4 * math.pi * s)
    laugh = abs(math.sin(2 * math.pi * 4 * s)) * max(0.0, math.sin(2 * math.pi * s)) ** 2
    pose("root", rot=0.6 * wave(s, 1))
    pose("chest", rot=-1.0 * wave(s, 1, 0.1), move=(0, 7 * b + 9 * laugh), scale=(1 + 0.011 * b, 1 + 0.008 * b))
    pose("head", rot=2 + 1.5 * wave(s, 1, 0.25) + 3 * laugh)
    pose("arm_r", rot=1.6 * wave(s, 1, 0.3) + 1.5 * laugh)
    coat(pose, 3.4 * wave(s, 1, 0.25) + 1.4 * wave(s, 2))
    return {}


def entry(t, pose):
    """Выход, 1.5 с: спрыгнул со щитом над головой, вбил его в доски — встал."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["entry"])
    if body == "lift":
        pose("root", move=(0, K((0, 330), (9 * F, 0, "in"))))
        pose("arms", rot=3)
        coat(pose, -28 + 6 * wave(t, 5))
        return {"stretch": (0.97, 1.04, 0)}
    if body == "plant":
        thud = K((9 * F, 1), (0.56, -0.2, "out"), (0.72, 0))
        pose("chest", rot=-5 * thud)
        pose("head", rot=-6 * thud + 6 * K((0.65, 0), (0.9, 1)))
        coat(pose, spring(t, 9 * F, -24, 1.7, 2.8))
        return {"stretch": (1 + 0.06 * max(thud, 0), 1 - 0.09 * max(thud, 0), 0)}
    return settling(t, pose, 22 * F)


def running(t, pose, start, end):
    """Разбег за щитом: два тяжёлых шага, корпус вперёд, полы сзади."""
    k = keys(t, (start, 0), (end, 1, "lin"))
    step = abs(math.sin(2 * math.pi * k))
    pose("root", rot=-3 + 3 * k, move=(0, 38 * step))
    pose("chest", rot=-2.5 * step)
    pose("head", rot=3 * step)
    pose("shield", rot=2 - 4 * k, move=(10 * step, 8 * step))
    pose("arm_r", rot=-1 + 2 * k)
    coat(pose, 9 - 15 * k + 4 * wave(t, 6))
    return {"stretch": (1 + 0.04 * step, 1 - 0.03 * step, -6)}


def stepping(t, pose, start, end):
    """Отход спиной вперёд: щит прикрывает, два шага."""
    k = keys(t, (start, 0), (end, 1, "lin"))
    step = abs(math.sin(2 * math.pi * k))
    pose("root", rot=2 - 3 * k, move=(0, 30 * step))
    pose("chest", rot=1.6 * step)
    pose("shield", rot=2 * step, move=(0, 6 * step))
    pose("arm_r", rot=1 - 2 * k)
    coat(pose, 9 - 7 * k)
    return {}


def settling(t, pose, start):
    """Вернулся в стойку: осел и выпрямился."""
    k = keys(t, (start, 1), (start + 0.28, 0))
    pose("chest", rot=-3 * k)
    pose("head", rot=4 * k)
    pose("arm_r", rot=-2.5 * k)
    pose("shield", rot=1.5 * k)
    coat(pose, spring(t, start, 11, 1.6, 2.4))
    return {"stretch": (1 + 0.02 * k, 1 - 0.045 * k, 0)}


PLAN = {
    "attack": [(0, "stand"), (2 * F, "run"), (9 * F, "wind"), (15 * F, "cut"), (26 * F, "back"), (33 * F, "stand")],
    "skill": [(0, "stand"), (5 * F, "bang"), (8 * F, "roar"), (11 * F, "bang"), (14 * F, "roar"), (35 * F, "stand")],
    "ult": [(0, "stand"), (4 * F, "lift"), (20 * F, "plant"), (51 * F, "stand")],
    "guard": [(0, "stand"), (1 * F, "guard"), (13 * F, "stand")],
    "hit": [(0, "roar"), (9 * F, "stand")],
    "wounded": [(0, "kneel")],
    "victory": [(0, "win")],
    "death": [(0, "roar"), (12 * F, "kneel")],
    "entry": [(0, "lift"), (9 * F, "plant"), (22 * F, "stand")],
}
CLIPS = {"idle": (3.0, 2, idle), "attack": (1.7, 1, attack, PLAN["attack"]), "skill": (1.75, 1, skill, PLAN["skill"]), "ult": (2.45, 1, ult, PLAN["ult"]),
         "hit": (0.8, 1, hit, PLAN["hit"]), "guard": (0.75, 1, guard, PLAN["guard"]), "wounded": (3.0, 2, wounded, PLAN["wounded"]),
         "death": (1.9, 1, death, PLAN["death"]), "victory": (3.0, 2, victory, PLAN["victory"]), "entry": (1.4, 1, entry, PLAN["entry"])}
