"""Сора — шаманка ветра: всё течёт. Волосы, ленты и рукава никогда не стоят, посох ведёт движение.
Позы — цельные рисунки с костями (posed.py), разметка — shaman_poses.py."""
import math

from moves import keys, spring, wave
from posed import F, body_of, build

globals().update(build("shaman"))


def air(pose, rot, t=0.0, live=1.0):
    """Волосы, ленты, подол: общий ветер `rot` и своя рябь каждой части."""
    w = lambda hz, lag: live * math.sin(2 * math.pi * (hz * t - lag))
    pose("hair", rot=rot + 2.0 * w(0.55, 0.0))
    pose("ribbon", rot=1.4 * rot + 3.0 * w(0.8, 0.2))
    pose("ribbon_f", rot=-0.8 * rot + 2.6 * w(0.7, 0.45))
    pose("skirt", rot=0.6 * rot + 1.2 * w(0.5, 0.3))


def idle(t, pose):
    """Стойка, по кругу: дышит вместе с ветром, посох чуть ведёт."""
    s = t / CLIPS["idle"][0]
    b = 0.5 - 0.5 * math.cos(2 * math.pi * s)
    pose("root", rot=0.5 * wave(s, 1, 0.2))
    pose("chest", rot=-0.8 * wave(s, 1, 0.1), move=(0, 7 * b), scale=(1 + 0.008 * b, 1 + 0.008 * b))
    pose("head", rot=1.6 * wave(s, 1, 0.3), move=(0, 2 * b))
    pose("arm_f", rot=2.4 * wave(s, 1, 0.35), move=(0, 5 * b))
    pose("staff", rot=0.7 * wave(s, 1, 0.15))
    pose("hair", rot=2.4 * wave(s, 1, 0.3) + 1.0 * wave(s, 2))
    pose("ribbon", rot=4.0 * wave(s, 1, 0.4) + 1.8 * wave(s, 3, 0.1))
    pose("ribbon_f", rot=3.4 * wave(s, 1, 0.65) + 1.5 * wave(s, 2, 0.3))
    pose("skirt", rot=1.3 * wave(s, 1, 0.5))
    return {}


def attack(t, pose):
    """Порыв, 1.25 с: отвела посох, набрала ветер — выпад кольцом вперёд (0.42), рукава и волосы сорвало следом."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["attack"])
    if body == "wind":
        k = K((2 * F, 0), (7 * F, 1, "out"))
        pose("root", rot=2.5 * k, move=(-30 * k, 0))
        pose("chest", rot=4 * k)
        pose("head", rot=-2.5 * k)
        air(pose, -7 * k, t)
        return {"stretch": (1, 1 + 0.015 * k, 0)}
    if body == "gust":
        k = K((9 * F, 1), (0.42, 0, "out"))
        flow = K((0.42, 0), (0.62, 1), (0.95, 0))
        pose("root", rot=5 * k, move=(-60 * k + 10 * flow, 0))
        pose("chest", rot=8 * k - 1.5 * flow)
        pose("head", rot=-4 * k)
        pose("arm_f", rot=9 * k - 1.5 * flow)
        air(pose, -15 * k + 7 * flow, 2.2 * t)
        return {"stretch": (1 + 0.05 * k, 1 - 0.03 * k, -5)}
    return settling(t, pose, 22 * F) if t > 0.5 else {}


def skill(t, pose):
    """Стена ветра, 1.5 с: подняла посох над головой обеими руками — воздух встал столбом (0.45), всё на ней
    потянуло вверх."""
    K = lambda *p: keys(t, *p)
    if body_of(t, PLAN["skill"]) == "wall":
        k = K((4 * F, 1), (0.45, 0, "out"))
        up = K((0.35, 0), (0.6, 1), (0.95, 1), (1.12, 0))
        pose("root", rot=0.8 * wave(t, 0.8) * up, move=(0, 30 * up))
        pose("chest", rot=-3 * k, move=(0, -36 * k))
        pose("head", rot=-4 * k + 2 * up)
        pose("arms", rot=-5 * k + 1.2 * wave(t, 0.8) * up, move=(0, -46 * k))
        air(pose, 5 * k - 10 * up, 2.0 * t)
        return {"stretch": (1 + 0.02 * k - 0.012 * up, 1 - 0.05 * k + 0.025 * up, 0)}
    if t > 0.6:
        return settling(t, pose, 27 * F)
    k = K((0, 0), (4 * F, 1, "out"))
    pose("chest", rot=-3 * k)
    air(pose, 4 * k, t)
    return {"stretch": (1 + 0.02 * k, 1 - 0.05 * k, 0)}


def ult(t, pose):
    """Буря, 2.5 с: замах, оторвалась от палубы, посох к небу — висит в столбе ветра, всё кружит всё быстрее
    (0.6–1.9) — плавно ступила обратно."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["ult"])
    if body == "wind":
        k = K((0, 0), (0.24, 1, "out"))
        pose("root", rot=2.5 * k, move=(-22 * k, -8 * k))
        pose("chest", rot=4 * k)
        air(pose, -8 * k, 1.5 * t)
        return {"stretch": (1 + 0.015 * k, 1 - 0.04 * k, 0)}
    if body == "storm":
        k = K((8 * F, 1), (0.62, 0, "out"))
        fly = K((8 * F, 0), (0.8, 1), (1.75, 1), (2.05, 0))
        fast = 1.6 + 1.6 * K((0.6, 0), (1.6, 1))
        pose("root", rot=5 * k + 1.8 * wave(t, 0.6) * fly, move=(0, 170 * fly + 16 * math.sin(2 * math.pi * 0.9 * t) * fly))
        pose("chest", rot=6 * k + 1.2 * wave(t, 0.6, 0.15) * fly)
        pose("head", rot=-3 * k + 2 * fly)
        pose("arm_f", rot=9 * k + 2.2 * wave(t, 0.9) * fly)
        air(pose, -12 * k + 6 * math.sin(2 * math.pi * 1.3 * t) * fly, fast * t, 1.7)
        return {"stretch": (1 - 0.015 * fly, 1 + 0.03 * fly, 0)}
    return settling(t, pose, 49 * F)


def hit(t, pose):
    """Попадание, 0.8 с: порывом откинуло, ленты хлестнули, посох удержал."""
    K = lambda *p: keys(t, *p)
    k = K((0, 0), (0.07, 1, "out"), (0.22, 0.7), (0.72, 0))
    lag = K((0.02, 0), (0.13, 1, "out"), (0.34, -0.35), (0.52, 0.15), (0.68, 0))
    pose("root", rot=4 * k)
    pose("chest", rot=6 * lag + 3 * k)
    pose("head", rot=-8 * lag)
    pose("arm_f", rot=9 * lag)
    air(pose, -15 * lag, t)
    return {"slide": -100 * k, "stretch": (1 - 0.02 * k, 1 - 0.02 * k, 0)}


def guard(t, pose):
    """Блок, 0.8 с: посох перед собой, ветер разбился о него."""
    K = lambda *p: keys(t, *p)
    push = K((0.10, 0), (0.17, 1, "out"), (0.40, 0.8), (0.74, 0))
    if body_of(t, PLAN["guard"]) == "guard":
        jolt = K((0.10, 0), (0.15, 1, "out"), (0.34, 0.1), (0.5, 0))
        pose("chest", rot=4 * jolt)
        pose("head", rot=-3 * jolt)
        air(pose, spring(t, 0.12, -13, 1.8, 3.0), 2 * t)
        return {"slide": -60 * push}
    return {"slide": -60 * push} | settling(t, pose, 13 * F)


def wounded(t, pose):
    """Раненая стойка, по кругу: на колене, держится за посох."""
    s = t / CLIPS["wounded"][0]
    b = (0.5 - 0.5 * math.cos(4 * math.pi * s)) ** 0.8
    pose("chest", rot=0.8 - 1.7 * b, move=(0, 5 * b), scale=(1 + 0.012 * b, 1 + 0.010 * b))
    pose("head", rot=-1.4 + 2.6 * b)
    pose("hair", rot=1.6 * wave(s, 1, 0.2))
    pose("ribbon", rot=2.4 * wave(s, 1, 0.35))
    pose("ribbon_f", rot=2.0 * wave(s, 1, 0.6))
    return {}


def death(t, pose):
    """Поражение, 2.0 с: ветер стих — ленты опали, опустилась на колено у посоха."""
    K = lambda *p: keys(t, *p)
    if body_of(t, PLAN["death"]) == "guard":
        hurt = K((0, 0), (0.12, 1, "out"), (0.40, 0.6), (0.54, 0.9))
        sink = K((0.32, 0), (0.54, 1, "in"))
        pose("root", rot=4 * hurt)
        pose("chest", rot=6 * hurt - 12 * sink)
        pose("head", rot=-7 * hurt)
        air(pose, -12 * hurt, t)
        return {"slide": -75 * hurt, "stretch": (1 + 0.05 * sink, 1 - 0.14 * sink, 0)}
    thud = K((0.54, 1), (0.72, -0.2, "out"), (0.90, 0))
    slump = K((0.66, 0), (1.35, 0.8, "out"), (1.9, 1))
    pose("chest", rot=-4 * thud - 4 * slump, move=(0, -7 * slump))
    pose("head", rot=-5 * thud - 9 * slump, move=(3 * slump, -9 * slump))
    air(pose, spring(t, 0.54, 13, 1.4, 2.2), t, 1 - slump)
    return {"slide": -75 * K((0.54, 1), (0.92, 0)), "stretch": (1 + 0.04 * max(thud, 0), 1 - 0.06 * max(thud, 0) - 0.015 * slump, 0)}


def victory(t, pose):
    """Победа, по кругу: полуоборот, глаза закрыты, ленты плывут."""
    s = t / CLIPS["victory"][0]
    b = 0.5 - 0.5 * math.cos(4 * math.pi * s)
    pose("root", rot=0.9 * wave(s, 1), move=(6 * wave(s, 1), 0))
    pose("chest", rot=-1.2 * wave(s, 1, 0.1), move=(0, 6 * b))
    pose("head", rot=2.0 * wave(s, 1, 0.25))
    pose("hair", rot=3.4 * wave(s, 1, 0.3) + 1.2 * wave(s, 2))
    pose("ribbon", rot=5.0 * wave(s, 1, 0.45) + 2.0 * wave(s, 2, 0.2))
    pose("ribbon_f", rot=4.4 * wave(s, 1, 0.7) + 1.6 * wave(s, 3))
    pose("skirt", rot=1.8 * wave(s, 1, 0.5))
    return {}


def entry(t, pose):
    """Выход, 1.4 с: опустилась на порыве ветра."""
    K = lambda *p: keys(t, *p)
    if body_of(t, PLAN["entry"]) == "storm":
        fall = K((0, 1), (0.66, 0, "s"))
        pose("root", rot=4 * wave(t, 0.8) * fall, move=(-60 * fall, 250 * fall))
        air(pose, 9 * fall, 1.8 * t, 1.5)
        return {"stretch": (1 - 0.012 * fall, 1 + 0.02 * fall, 0)}
    return settling(t, pose, 17 * F)


def settling(t, pose, start):
    """Ступила в стойку: ветер отпускает."""
    k = keys(t, (start, 1), (start + 0.36, 0))
    pose("chest", rot=-2.5 * k)
    pose("head", rot=3 * k)
    pose("arm_f", rot=6 * k)
    pose("staff", rot=1.5 * k)
    air(pose, spring(t, start, 11, 1.2, 1.9), t, k)
    return {"stretch": (1 + 0.012 * k, 1 - 0.03 * k, 0)}


PLAN = {
    "attack": [(0, "stand"), (2 * F, "wind"), (9 * F, "gust"), (22 * F, "stand")],
    "skill": [(0, "stand"), (4 * F, "wall"), (27 * F, "stand")],
    "ult": [(0, "wind"), (8 * F, "storm"), (49 * F, "stand")],
    "guard": [(0, "stand"), (1 * F, "guard"), (13 * F, "stand")],
    "wounded": [(0, "kneel")],
    "victory": [(0, "win")],
    "death": [(0, "guard"), (13 * F, "kneel")],
    "entry": [(0, "storm"), (17 * F, "stand")],
}
LOOP = 96 * F
CLIPS = {"idle": (LOOP, 2, idle), "attack": (1.3, 1, attack, PLAN["attack"]), "skill": (1.55, 1, skill, PLAN["skill"]), "ult": (2.45, 1, ult, PLAN["ult"]),
         "hit": (0.8, 1, hit, [(0, "stand")]), "guard": (0.85, 1, guard, PLAN["guard"]), "wounded": (LOOP, 2, wounded, PLAN["wounded"]), "death": (2.0, 1, death, PLAN["death"]),
         "victory": (LOOP, 2, victory, PLAN["victory"]), "entry": (1.2, 1, entry, PLAN["entry"])}
