"""Лира — штурман: холодная точность, ни одного лишнего движения; плащ делает всё остальное.
Позы — цельные рисунки с костями (posed.py), разметка — navigator_poses.py."""
import math

from moves import keys, spring, wave
from posed import F, body_of, build

globals().update(build("navigator"))


def cloak(pose, rot):
    """Плащ, коса и перо."""
    pose("cape", rot=rot)
    pose("cape_f", rot=-0.5 * rot)
    pose("braid", rot=0.7 * rot)


def idle(t, pose):
    """Стойка, по кругу: ровное дыхание, астролябия чуть поворачивается к ветру."""
    s = t / CLIPS["idle"][0]
    b = 0.5 - 0.5 * math.cos(2 * math.pi * s)
    pose("root", rot=0.3 * wave(s, 1, 0.2))
    pose("chest", rot=-0.6 * wave(s, 1, 0.1), move=(0, 6 * b), scale=(1 + 0.008 * b, 1 + 0.007 * b))
    pose("head", rot=1.3 * wave(s, 1, 0.3), move=(0, 2 * b))
    pose("arm_f", rot=2.2 * wave(s, 1, 0.4), move=(0, 4 * b))
    cloak(pose, 2.6 * wave(s, 1, 0.3) + 1.0 * wave(s, 2, 0.1))
    return {}


SHOT = 13 * F  # выстрел


def attack(t, pose):
    """Сигнальный выстрел, 1.35 с: вскинула ракетницу, прицелилась на выдохе — выстрел (0.54), отдача подбросила
    руку — спокойно опустила."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["attack"])
    if body == "aim":
        k = K((3 * F, 1), (8 * F, 0, "out"))
        still = K((8 * F, 0), (12 * F, 1))
        pose("root", rot=2 * k, move=(-20 * k, 0))
        pose("chest", rot=4 * k)
        pose("head", rot=-2 * k)
        pose("arm_f", rot=-20 * k + 0.5 * math.sin(2 * math.pi * 3 * t) * (1 - still))
        cloak(pose, -8 * k)
        return {"stretch": (1 + 0.01 * k, 1, 0)}
    if body == "recoil":
        k = K((SHOT, 1), (SHOT + 0.10, 0, "out"))
        rest = K((SHOT + 0.22, 0), (24 * F, 1))
        pose("root", rot=-3 * k + 1.5 * rest, move=(30 * k, 0))
        pose("chest", rot=-5 * k - 1.5 * rest)
        pose("head", rot=3 * k)
        pose("arm_f", rot=-13 * k - 7 * rest)
        cloak(pose, spring(t, SHOT, -15, 1.9, 2.6))
        return {"slide": -26 * K((SHOT, 0), (SHOT + 0.08, 1, "out"), (24 * F, 0.4)), "stretch": (1 - 0.02 * k, 1 + 0.01 * k, 0)}
    return settling(t, pose, 24 * F) if t > 0.6 else {}


def skill(t, pose):
    """Туманная завеса, 1.6 с: подобрала край плаща — и широким взмахом послала пелену на врагов (0.46), плащ
    долго догоняет."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["skill"])
    if body == "guard":
        k = K((0, 0), (0.14, 1, "out"), (7 * F, 1.2))
        pose("root", rot=2 * k, move=(-26 * k, 0))
        pose("chest", rot=3.5 * k)
        pose("head", rot=-2 * k)
        cloak(pose, -5 * k)
        return {"stretch": (1 + 0.01 * k, 1 - 0.03 * k, 0)}
    if body == "sweep":
        k = K((7 * F, 1), (0.46, 0, "out"))
        drift = K((0.46, 0), (1.05, 1))
        pose("root", rot=5 * k - 1.0 * drift, move=(-70 * k + 14 * drift, 0))
        pose("chest", rot=9 * k - 1.5 * drift)
        pose("head", rot=-5 * k)
        pose("arm_f", rot=10 * k - 2 * drift)
        cloak(pose, -14 * k + spring(t, 0.44, 11, 1.1, 1.7))
        return {"stretch": (1 + 0.05 * k, 1 - 0.03 * k, -6)}
    return settling(t, pose, 27 * F)


def ult(t, pose):
    """Штурманский манёвр, 2.0 с: подняла астролябию к ветру, выждала — шаг вперёд, палец на цель: «Залп!» (0.80)."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["ult"])
    if body == "read":
        k = K((0, 1), (0.22, 0, "out"))
        lift = K((0.2, 0), (0.7, 1))
        pose("root", move=(0, 14 * lift))
        pose("chest", rot=-3 * k + 1.0 * wave(t, 0.8))
        pose("head", rot=-4 * k + 2 * lift)
        pose("arm_f", rot=-7 * k + 3 * wave(t, 0.8), move=(0, -40 * k))
        cloak(pose, 6 * k - 7 * lift + 3 * wave(t, 1.5))
        return {"stretch": (1 - 0.005 * lift, 1 + 0.015 * lift, 0)}
    if body == "order":
        k = K((17 * F, 1), (0.80, 0, "out"))
        jolt = spring(t, 0.80, 1, 5, 7)
        pose("root", rot=6 * k, move=(-80 * k + 6 * jolt, 0))
        pose("chest", rot=9 * k - 1.5 * jolt)
        pose("head", rot=-5 * k + jolt)
        pose("arm_f", rot=12 * k + 2 * jolt)
        cloak(pose, -16 * k + spring(t, 0.80, 13, 1.5, 1.9) + 3 * wave(t, 2.2))
        return {"stretch": (1 + 0.05 * k, 1 - 0.05 * k, -4)}
    return settling(t, pose, 38 * F)


def hit(t, pose):
    """Попадание, 0.75 с: отшатнулась, удержала шляпу, выпрямилась."""
    K = lambda *p: keys(t, *p)
    k = K((0, 0), (0.06, 1, "out"), (0.20, 0.7), (0.66, 0))
    lag = K((0.02, 0), (0.12, 1, "out"), (0.30, -0.3), (0.46, 0.12), (0.6, 0))
    pose("root", rot=3.5 * k)
    pose("chest", rot=6 * lag + 3 * k)
    pose("head", rot=-8 * lag)
    pose("arm_f", rot=9 * lag)
    cloak(pose, -14 * lag)
    return {"slide": -95 * k, "stretch": (1 - 0.02 * k, 1 - 0.02 * k, 0)}


def guard(t, pose):
    """Блок, 0.75 с: закрылась плащом, ткань приняла удар."""
    K = lambda *p: keys(t, *p)
    push = K((0.10, 0), (0.17, 1, "out"), (0.38, 0.8), (0.70, 0))
    if body_of(t, PLAN["guard"]) == "guard":
        jolt = K((0.10, 0), (0.15, 1, "out"), (0.34, 0.1), (0.48, 0))
        pose("chest", rot=4 * jolt)
        pose("head", rot=-3 * jolt)
        cloak(pose, spring(t, 0.12, -12, 1.8, 3.0))
        return {"slide": -60 * push, "stretch": (1 - 0.03 * jolt, 1, 0)}
    return {"slide": -60 * push} | settling(t, pose, 13 * F)


def wounded(t, pose):
    """Раненая стойка, по кругу: на колене, шляпа в руке."""
    s = t / CLIPS["wounded"][0]
    b = (0.5 - 0.5 * math.cos(4 * math.pi * s)) ** 0.8
    pose("chest", rot=1.0 - 2.0 * b, move=(0, 6 * b), scale=(1 + 0.012 * b, 1 + 0.010 * b))
    pose("head", rot=-1.4 + 2.6 * b)
    cloak(pose, 1.8 * wave(s, 1, 0.2))
    return {}


def death(t, pose):
    """Поражение, 1.9 с: прикрылась плащом, не удержалась, опустилась на колено."""
    K = lambda *p: keys(t, *p)
    if body_of(t, PLAN["death"]) == "guard":
        hurt = K((0, 0), (0.11, 1, "out"), (0.36, 0.6), (0.5, 0.9))
        sink = K((0.28, 0), (0.5, 1, "in"))
        pose("root", rot=5 * hurt)
        pose("chest", rot=7 * hurt - 13 * sink)
        pose("head", rot=-7 * hurt)
        cloak(pose, -11 * hurt)
        return {"slide": -80 * hurt, "stretch": (1 + 0.05 * sink, 1 - 0.14 * sink, 0)}
    thud = K((0.5, 1), (0.66, -0.2, "out"), (0.84, 0))
    slump = K((0.62, 0), (1.25, 0.8, "out"), (1.8, 1))
    pose("chest", rot=-4 * thud - 5 * slump, move=(0, -7 * slump))
    pose("head", rot=-5 * thud - 9 * slump, move=(3 * slump, -9 * slump))
    cloak(pose, spring(t, 0.5, 12, 1.5, 2.4))
    return {"slide": -80 * K((0.5, 1), (0.86, 0)), "stretch": (1 + 0.04 * max(thud, 0), 1 - 0.06 * max(thud, 0) - 0.015 * slump, 0)}


def victory(t, pose):
    """Победа, по кругу: касается шляпы, едва заметная улыбка, плащ колышется."""
    s = t / CLIPS["victory"][0]
    b = 0.5 - 0.5 * math.cos(4 * math.pi * s)
    pose("root", rot=0.5 * wave(s, 1))
    pose("chest", rot=-0.9 * wave(s, 1, 0.1), move=(0, 6 * b))
    pose("head", rot=1.8 * wave(s, 1, 0.25) - 1.5 * b)
    pose("arm_f", rot=1.4 * wave(s, 1, 0.3))
    cloak(pose, 3.4 * wave(s, 1, 0.25) + 1.3 * wave(s, 2))
    return {}


def entry(t, pose):
    """Выход, 1.2 с: шагнула из-под плаща и расправила его."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["entry"])
    if body == "guard":
        step = K((0, 1), (0.36, 0, "out"))
        pose("root", rot=-2 * step, move=(0, 16 * abs(math.sin(2 * math.pi * 1.4 * t)) * step))
        cloak(pose, 10 * step)
        return {"slide": -260 * step}
    if body == "sweep":
        k = K((9 * F, 1), (0.52, 0, "out"))
        pose("chest", rot=7 * k)
        pose("arm_f", rot=8 * k)
        cloak(pose, -12 * k + spring(t, 0.5, 10, 1.4, 2.0))
        return {"stretch": (1 + 0.03 * k, 1 - 0.02 * k, 0)}
    return settling(t, pose, 20 * F)


def settling(t, pose, start):
    """Вернулась в стойку: выпрямилась, плащ улёгся."""
    k = keys(t, (start, 1), (start + 0.32, 0))
    pose("chest", rot=-2.5 * k)
    pose("head", rot=3 * k)
    pose("arm_f", rot=6 * k)
    cloak(pose, spring(t, start, 11, 1.3, 2.0))
    return {"stretch": (1 + 0.01 * k, 1 - 0.025 * k, 0)}


PLAN = {
    "attack": [(0, "stand"), (3 * F, "aim"), (SHOT, "recoil"), (24 * F, "stand")],
    "skill": [(0, "guard"), (7 * F, "sweep"), (27 * F, "stand")],
    "ult": [(0, "read"), (17 * F, "order"), (38 * F, "stand")],
    "guard": [(0, "stand"), (1 * F, "guard"), (13 * F, "stand")],
    "wounded": [(0, "kneel")],
    "victory": [(0, "win")],
    "death": [(0, "guard"), (12 * F, "kneel")],
    "entry": [(0, "guard"), (9 * F, "sweep"), (20 * F, "stand")],
}
LOOP = 84 * F
CLIPS = {"idle": (LOOP, 2, idle), "attack": (1.35, 1, attack, PLAN["attack"]), "skill": (1.5, 1, skill, PLAN["skill"]), "ult": (1.95, 1, ult, PLAN["ult"]),
         "hit": (0.75, 1, hit, [(0, "stand")]), "guard": (0.8, 1, guard, PLAN["guard"]), "wounded": (LOOP, 2, wounded, PLAN["wounded"]), "death": (1.9, 1, death, PLAN["death"]),
         "victory": (LOOP, 2, victory, PLAN["victory"]), "entry": (1.2, 1, entry, PLAN["entry"])}
