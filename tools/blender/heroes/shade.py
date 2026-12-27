"""Тэсс — крышная тень: два кинжала обратным хватом. Лёгкая и резкая: низкие стойки, длинные выпады, плащ договаривает.
Позы — цельные рисунки с костями (posed.py), разметка — shade_poses.py."""
import math

from moves import keys, spring, wave
from posed import F, body_of, build

DUSK = (0.72, 0.52, 1.0, 0.85)
globals().update(build("shade", {"near": DUSK, "far": DUSK}))
TRAIL = (24, 1 / 300)
STRANDS = ((0.0, 0.0), (0.3, 0.4), (0.5, 0.15), (0.75, 0.9), (0.9, 0.5), (1.0, 0.0))


def flow(pose, rot):
    """Плащ и волосы: волосы вполовину."""
    pose("cape", rot=rot)
    pose("cape_f", rot=-0.6 * rot)
    pose("hair", rot=0.4 * rot)


def idle(t, pose):
    """Стойка, 2.6 с по кругу: пружинит на согнутых, кинжалы поигрывают, плащ дышит."""
    s = t / 2.6
    b = 0.5 - 0.5 * math.cos(2 * math.pi * s)
    pose("root", rot=0.5 * wave(s, 1, 0.2), move=(4 * wave(s, 1), 0))
    pose("chest", rot=-0.9 * wave(s, 1, 0.1), move=(0, 8 * b), scale=(1 + 0.011 * b, 1 + 0.009 * b))
    pose("head", rot=1.5 * wave(s, 1, 0.3))
    pose("arm_f", rot=2.6 * wave(s, 1, 0.35) + 0.8 * wave(s, 2), move=(0, 4 * b))
    pose("arm_b", rot=-2.4 * wave(s, 1, 0.25), move=(0, 4 * b))
    flow(pose, 3.2 * wave(s, 1, 0.3) + 1.2 * wave(s, 2, 0.1))
    return {}


HIT = 11 * F  # второй разрез: урон


def attack(t, pose):
    """Кинжал, 1.15 с. Нырнула и пронеслась (игра ведёт 0.06–0.27) — разрез вперёд — разворот, второй снизу
    вверх (0.46) — отпрыгнула кувырком назад."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["attack"])
    x = {"trail": {"far": K((6 * F, 0), (7 * F, 1), (9 * F, 0.7), (10 * F, 0)), "near": K((9.5 * F, 0), (10 * F, 1), (HIT + 0.05, 1), (HIT + 0.15, 0))}}
    if body == "run":
        return x | sprint(t, pose, 1.5 * F, 6.5 * F)
    if body == "cut1":
        k = K((6 * F, 1), (8 * F, 0, "out"))
        pose("root", rot=5 * k, move=(-70 * k, 0))
        pose("chest", rot=9 * k)
        pose("arm_f", rot=13 * k)
        pose("arm_b", rot=-6 * k)
        flow(pose, -16 * k + spring(t, 8 * F, 9, 2.4, 4))
        return x | {"stretch": (1 + 0.06 * k, 1 - 0.05 * k, -8)}
    if body == "cut2":
        k = K((9 * F, 1), (HIT, 0, "out"))
        thud = spring(t, HIT, 1, 6, 9)
        lift = K((HIT + 0.16, 0), (18 * F, 1))
        pose("root", rot=-6 * k + 2 * lift, move=(-30 * k + 14 * thud, 0))
        pose("chest", rot=-11 * k - 2 * thud + 2 * lift)
        pose("arm_f", rot=-9 * k - 2 * thud)
        pose("head", rot=5 * k)
        flow(pose, 9 * k + spring(t, HIT, 10, 2.2, 3.5))
        return x | {"stretch": (1 + 0.05 * k, 1 - 0.04 * k, 10)}
    if body == "back":
        return x | hopping(t, pose, 17 * F, 24 * F)
    if t > 0.5:
        return x | settling(t, pose, 24 * F)
    k = K((0, 0), (1.5 * F, 1, "out"))
    pose("chest", rot=-5 * k)
    return x | {"stretch": (1 + 0.05 * k, 1 - 0.08 * k, 0)}


STAB = 0.6  # удар в спину: тот же миг — windup умения


def skill(t, pose):
    """Удар из тени, 1.5 с: скрестила кинжалы и ушла в дым — упала сверху за спиной врага, вбила оба клинка (0.60)
    — растаяла — вышла из дыма дома."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["skill"])
    x = {"trail": {"near": K((0.44, 0), (0.5, 1), (0.64, 1), (0.74, 0)), "far": K((0.44, 0), (0.5, 1), (0.64, 1), (0.74, 0))}}
    if body == "cast":
        k = K((0, 0), (0.10, 1, "out")) if t < 0.5 else K((1.08, 1), (1.24, 0))
        shut = K((0, 0), (0.12, 1, "in")) if t < 0.5 else 0
        pose("root", move=(0, -26 * k))
        pose("chest", rot=-3 * k)
        flow(pose, -9 * k)
        return x | {"stretch": (1 - 0.18 * shut, 1 - 0.06 * k + 0.06 * shut, 0)}
    if body == "drop":
        fall = K((0.24, 1), (0.40, 0.75), (STAB - 0.03, 0, "in"))
        pose("root", rot=5 * fall, move=(-30 * fall, 210 * fall))
        pose("chest", rot=4 * fall)
        pose("arms", rot=7 * fall)
        pose("arm_f", rot=7 * fall)
        flow(pose, 10 * fall + 4 * wave(t, 6))
        return x | {"stretch": (0.97, 1.05, 0)}
    if body == "stab":
        thud = K((STAB - 0.02, 1), (STAB, 1), (STAB + 0.14, -0.3, "out"), (STAB + 0.3, 0))
        twist = K((STAB + 0.12, 0), (STAB + 0.2, 1), (STAB + 0.32, 0.4))
        pose("root", rot=-1.5 * twist)
        pose("chest", rot=-4 * thud - 2 * twist)
        pose("head", rot=-4 * thud + 4 * twist)
        flow(pose, spring(t, STAB, -24, 2.0, 3))
        return x | {"stretch": (1 + 0.08 * max(thud, 0), 1 - 0.10 * max(thud, 0), 0)}
    return x | settling(t, pose, 30 * F)


# Окна ударов ульты: игра показывает их у разных врагов (shade_cuts в data/spells.json).
CUTS = ((8 * F, 13 * F), (13 * F, 18 * F), (18 * F, 23 * F), (23 * F, 29 * F))


def ult(t, pose):
    """Тысяча теней, 2.0 с. Собрала тени в кокон — и четыре разных удара, каждый в своём окне; под конец выходит из
    последней тени, встряхнув клинки."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["ult"])
    x = {"trail": {n: max(K((a, 0), (a + 0.05, 1), (b - 0.08, 0.8), (b - 0.01, 0)) for a, b in CUTS) for n in ("near", "far")}}
    if body == "cast":
        k = K((0, 0), (0.14, 1, "out"))
        shake = 0.8 * math.sin(2 * math.pi * 12 * t) * k
        pose("root", move=(0, -30 * k))
        pose("chest", rot=-4 * k + shake)
        flow(pose, -12 * k + 6 * wave(t, 4))
        return {"stretch": (1 + 0.03 * k, 1 - 0.07 * k, 0)}
    for (a, b), name in zip(CUTS, ("cut1", "spin", "cut2", "stab")):
        if a - 1e-3 <= t < b - 1e-3:
            k = keys(t, (a, 1), (a + 0.12, 0, "out"))
            late = keys(t, (a + 0.10, 0), (b, 1))
            side = -1 if name == "cut2" else 1
            pose("root", rot=6 * side * k, move=(-80 * k + 16 * late, 0))
            pose("chest", rot=10 * side * k - 2 * late)
            pose("arm_f", rot=(12 if side > 0 else -9) * abs(k))
            pose("arm_b", rot=-6 * k)
            flow(pose, (-16 if side > 0 else 7) * k + (8 if side > 0 else 3) * late)
            return x | {"stretch": (1 + 0.07 * k, 1 - 0.05 * k, -6 * side)}
    return x | settling(t, pose, 29 * F)


def hit(t, pose):
    """Попадание, 0.7 с: лёгкую отбросило сильнее других, плащ взлетел, тут же снова в стойке."""
    K = lambda *p: keys(t, *p)
    k = K((0, 0), (0.06, 1, "out"), (0.20, 0.7), (0.62, 0))
    lag = K((0.02, 0), (0.12, 1, "out"), (0.28, -0.4), (0.44, 0.15), (0.58, 0))
    pose("root", rot=4 * k)
    pose("chest", rot=8 * lag + 3 * k)
    pose("head", rot=-11 * lag)
    pose("arm_f", rot=14 * lag)
    pose("arm_b", rot=-4 * lag)
    flow(pose, -18 * lag)
    return {"slide": -130 * k, "stretch": (1 - 0.03 * k, 1 - 0.02 * k, 0)}


def guard(t, pose):
    """Блок, 0.7 с: поймала удар на скрещённые кинжалы, отвела."""
    K = lambda *p: keys(t, *p)
    push = K((0.10, 0), (0.17, 1, "out"), (0.36, 0.8), (0.66, 0))
    if body_of(t, PLAN["guard"]) == "guard":
        jolt = K((0.10, 0), (0.14, 1, "out"), (0.30, 0.2), (0.40, -0.5, "out"))
        pose("chest", rot=5 * jolt)
        pose("head", rot=-4 * jolt)
        flow(pose, spring(t, 0.12, -16, 2.2, 3.5))
        return {"slide": -80 * push, "stretch": (1 - 0.03 * max(jolt, 0), 1, 0)}
    return {"slide": -80 * push} | settling(t, pose, 12 * F)


def wounded(t, pose):
    """Раненая стойка, 2.8 с по кругу: на колене, держится за бок."""
    s = t / 2.8
    b = (0.5 - 0.5 * math.cos(4 * math.pi * s)) ** 0.8
    pose("chest", rot=1.2 - 2.4 * b, move=(0, 7 * b), scale=(1 + 0.015 * b, 1 + 0.012 * b))
    pose("head", rot=-1.6 + 3 * b + 1.2 * wave(s, 1, 0.2))
    flow(pose, 2.4 * wave(s, 1, 0.2))
    return {}


def death(t, pose):
    """Поражение, 1.7 с: удар скрутил, осела на колено, голова повисла."""
    K = lambda *p: keys(t, *p)
    if body_of(t, PLAN["death"]) == "guard":
        hurt = K((0, 0), (0.10, 1, "out"), (0.32, 0.7), (0.42, 1))
        sink = K((0.24, 0), (0.42, 1, "in"))
        pose("root", rot=6 * hurt)
        pose("chest", rot=9 * hurt - 16 * sink)
        pose("head", rot=-9 * hurt)
        flow(pose, -16 * hurt)
        return {"slide": -110 * hurt, "stretch": (1 + 0.06 * sink, 1 - 0.16 * sink, 0)}
    thud = K((0.42, 1), (0.58, -0.25, "out"), (0.74, 0.1), (0.86, 0))
    slump = K((0.54, 0), (1.15, 0.8, "out"), (1.6, 1))
    pose("chest", rot=-5 * thud - 6 * slump, move=(0, -9 * slump))
    pose("head", rot=-6 * thud - 12 * slump, move=(4 * slump, -12 * slump))
    flow(pose, spring(t, 0.42, 16, 1.7, 2.6))
    return {"slide": -110 * K((0.42, 1), (0.76, 0)), "stretch": (1 + 0.05 * max(thud, 0), 1 - 0.07 * max(thud, 0) - 0.02 * slump, 0)}


def victory(t, pose):
    """Победа, 2.8 с по кругу: бедро в сторону, кинжал на пальце, косая ухмылка."""
    s = t / 2.8
    b = 0.5 - 0.5 * math.cos(4 * math.pi * s)
    pose("root", rot=0.9 * wave(s, 1))
    pose("chest", rot=-1.4 * wave(s, 1, 0.1), move=(0, 7 * b))
    pose("head", rot=2 + 2 * wave(s, 1, 0.25))
    pose("arm_f", rot=2.4 * wave(s, 2, 0.2))
    flow(pose, 4 * wave(s, 1, 0.25) + 1.5 * wave(s, 2))
    return {}


def entry(t, pose):
    """Выход, 1.2 с: упала с рея, вонзив кинжалы в доски, — поднялась."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["entry"])
    if body == "drop":
        pose("root", move=(0, K((0, 250), (8 * F, 0, "in"))))
        flow(pose, 14 + 5 * wave(t, 6))
        return {"stretch": (0.95, 1.06, 0)}
    if body == "stab":
        thud = K((8 * F, 1), (0.48, -0.2, "out"), (0.62, 0))
        pose("chest", rot=-5 * thud)
        pose("head", rot=-5 * thud + 6 * K((0.52, 0), (0.74, 1)))
        flow(pose, spring(t, 8 * F, -24, 1.9, 2.8))
        return {"stretch": (1 + 0.07 * max(thud, 0), 1 - 0.10 * max(thud, 0), 0)}
    return settling(t, pose, 18 * F)


def sprint(t, pose, start, end):
    """Низкий стелющийся бег."""
    k = keys(t, (start, 0), (end, 1, "lin"))
    step = abs(math.sin(2 * math.pi * k))
    pose("root", rot=-3 + 4 * k, move=(0, 26 * step))
    pose("head", rot=3 * step)
    pose("arm_b", rot=6 - 10 * k)
    pose("arm_f", rot=5 - 8 * k)
    flow(pose, 8 - 12 * k + 5 * wave(t, 7))
    return {"stretch": (1 + 0.07 * step, 1 - 0.05 * step, -8)}


def hopping(t, pose, start, end):
    """Лёгкий прыжок спиной вперёд одной дугой."""
    k = keys(t, (start, 0), (end, 1, "lin"))
    arc = 4 * k * (1 - k)
    pose("root", rot=7 - 10 * k, move=(0, 130 * arc))
    pose("arm_f", rot=6 - 10 * k)
    pose("arm_b", rot=-1.5 + 2 * k)
    flow(pose, -14 + 24 * k)
    return {"stretch": (1 - 0.02 * arc, 1 + 0.03 * arc, 0)}


def settling(t, pose, start):
    """Приземлилась в стойку: спружинила."""
    k = keys(t, (start, 1), (start + 0.24, 0))
    pose("chest", rot=-4 * k)
    pose("head", rot=5 * k)
    pose("arm_f", rot=9 * k)
    pose("arm_b", rot=-2 * k)
    flow(pose, spring(t, start, 14, 1.9, 2.6))
    return {"stretch": (1 + 0.04 * k, 1 - 0.07 * k, 0)}


PLAN = {
    "attack": [(0, "stand"), (1.5 * F, "run"), (6 * F, "cut1"), (9 * F, "cut2"), (17 * F, "back"), (24 * F, "stand")],
    "skill": [(0, "cast"), (0.24, "drop"), (STAB - 0.02, "stab"), (1.08, "cast"), (30 * F, "stand")],
    "ult": [(0, "cast"), (CUTS[0][0], "cut1"), (CUTS[1][0], "spin"), (CUTS[2][0], "cut2"), (CUTS[3][0], "stab"), (29 * F, "stand")],
    "guard": [(0, "stand"), (1 * F, "guard"), (12 * F, "stand")],
    "wounded": [(0, "kneel")],
    "victory": [(0, "win")],
    "death": [(0, "guard"), (10 * F, "kneel")],
    "entry": [(0, "drop"), (8 * F, "stab"), (18 * F, "stand")],
}
CLIPS = {"idle": (2.6, 2, idle), "attack": (1.25, 1, attack, PLAN["attack"]), "skill": (1.5, 1, skill, PLAN["skill"]), "ult": (1.55, 1, ult, PLAN["ult"]),
         "hit": (0.7, 1, hit), "guard": (0.7, 1, guard, PLAN["guard"]), "wounded": (2.8, 2, wounded, PLAN["wounded"]), "death": (1.7, 1, death, PLAN["death"]),
         "victory": (2.8, 2, victory, PLAN["victory"]), "entry": (1.1, 1, entry, PLAN["entry"])}
