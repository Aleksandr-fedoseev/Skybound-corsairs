"""Ива — лекарь с медузой. Мягкие, плавные движения; медуза — отдельная деталь и живёт своей жизнью: парит у ладони,
копит разряд, бросается вперёд, прикрывает хозяйку. Позы — posed.py, разметка — lantern_poses.py."""
import math

from moves import keys, spring, wave
from posed import F, body_of, build

globals().update(build("lantern"))


def soft(pose, rot):
    """Накидка, полы и коса: договаривают за телом."""
    pose("cape", rot=rot)
    pose("coat", rot=0.7 * rot)
    pose("coat_f", rot=-0.3 * rot)
    pose("braid", rot=1.1 * rot)


def jelly(pose, t, at=(0, 0), size=1.0, pulse=0.0, rot=0.0, calm=1.0):
    """Медуза: парит, сжимаясь и вытягиваясь (плывёт толчками). `at` — сдвиг от ладони в стойке."""
    beat = math.sin(2 * math.pi * 1.1 * t)
    squash = 0.05 * beat * calm
    pose("jelly", rot=rot + 5 * calm * math.sin(2 * math.pi * 0.5 * t + 0.6),
         move=(at[0] + 14 * calm * math.sin(2 * math.pi * 0.35 * t), at[1] + 24 * calm * math.sin(2 * math.pi * 0.55 * t) + 10 * beat * calm),
         scale=(size * (1 - squash + 0.10 * pulse), size * (1 + squash + 0.10 * pulse)))


def idle(t, pose):
    """Стойка, 40/11 с по кругу: спокойное дыхание, следит за медузой."""
    T = CLIPS["idle"][0]
    s = t / T
    b = 0.5 - 0.5 * math.cos(2 * math.pi * s)
    pose("root", rot=0.4 * wave(s, 1, 0.2))
    pose("chest", rot=-0.7 * wave(s, 1, 0.1), move=(0, 6 * b), scale=(1 + 0.009 * b, 1 + 0.008 * b))
    pose("head", rot=1.6 * wave(s, 1, 0.3), move=(0, 2 * b))
    pose("arm_f", rot=2.4 * wave(s, 1, 0.35), move=(0, 5 * b))
    pose("arm_b", rot=-1.6 * wave(s, 1, 0.2))
    soft(pose, 2.2 * wave(s, 1, 0.3) + 0.8 * wave(s, 2))
    # Целое число качаний за круг — без шва.
    beat = math.sin(2 * math.pi * 4 * s)
    pose("jelly", rot=5 * wave(s, 2, 0.1), move=(14 * wave(s, 1), 24 * wave(s, 2) + 9 * beat), scale=(1 - 0.05 * beat, 1 + 0.05 * beat))
    return {}


def attack(t, pose):
    """Разряд, 1.25 с: притянула медузу к плечу, та набрала заряд — выпад ладонью, медуза метнулась вперёд и
    хлестнула (0.40) — вернулась."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["attack"])
    fly = K((8 * F, 0), (0.42, 1, "out"), (0.60, 0.85), (0.95, 0))
    charge = K((0.02, 0), (0.26, 1), (0.36, 1), (0.42, 0))
    back = K((0, 0), (0.16, 1), (0.30, 1), (0.36, 0))
    jelly(pose, t, (-960 * back + 280 * fly, -130 * back - 60 * fly), 1 + 0.16 * charge + 0.10 * fly, charge * math.sin(2 * math.pi * 14 * t), -22 * fly + 14 * back, 1 - 0.7 * max(charge, fly))
    if body == "wind":
        k = K((2 * F, 0), (6 * F, 1, "out"))
        pose("root", rot=2 * k, move=(-24 * k, 0))
        pose("chest", rot=3 * k)
        pose("head", rot=-2 * k)
        soft(pose, -8 * k)
        return {"stretch": (1, 1 + 0.015 * k, 0)}
    if body == "send":
        k = K((8 * F, 1), (0.42, 0, "out"))
        jolt = spring(t, 0.40, 1, 5, 7)
        lift = K((0.66, 0), (0.86, 1))
        pose("root", rot=4 * k + 1.5 * lift, move=(-50 * k, 0))
        pose("chest", rot=7 * k - 1.5 * jolt + 2 * lift)
        pose("head", rot=-4 * k)
        pose("arm_f", rot=9 * k + 2.5 * jolt)
        soft(pose, -13 * k + spring(t, 0.40, 9, 1.9, 3))
        return {"stretch": (1 + 0.04 * k, 1 - 0.03 * k, 0)}
    return settling(t, pose, 21 * F) if t > 0.5 else {}


def skill(t, pose):
    """Оберег, 1.5 с: сложила руки — подняла ладони к небу, медуза взмыла над головой и разрослась, из неё
    расходятся пузыри (0.30) — опустила руки."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["skill"])
    up = K((0.10, 0), (0.42, 1, "out"), (1.0, 1), (1.35, 0))
    jelly(pose, t, (-60 * up, 240 * up), 1 + 0.40 * up, 0.5 * up * math.sin(2 * math.pi * 5 * t), 360 * K((0.20, 0), (0.85, 1)), 1 - 0.5 * up)
    if body == "pray":
        k = K((0, 0), (0.10, 1, "out"))
        pose("chest", rot=-2 * k)
        pose("head", rot=-3 * k)
        soft(pose, 4 * k)
        return {"stretch": (1 + 0.015 * k, 1 - 0.03 * k, 0)}
    if body == "raise":
        k = K((6 * F, 1), (0.42, 0, "out"))
        sway = wave(t - 0.42, 0.9) * K((0.42, 0), (0.6, 1))
        low = K((0.95, 0), (1.10, 1))
        pose("root", rot=1.0 * sway, move=(0, 26 * (1 - k) * (1 - low)))
        pose("chest", rot=-4 * k + 1.2 * sway - 2 * low)
        pose("head", rot=-5 * k + 2 * sway)
        pose("arms", rot=-8 * k + 1.5 * sway - 3 * low, move=(0, -30 * k))
        soft(pose, -10 * k + 5 * sway + 3 * wave(t, 1.6))
        return {"stretch": (1 - 0.01 * (1 - k), 1 + 0.02 * (1 - k) - 0.02 * low, 0)}
    return settling(t, pose, 27 * F)


def ult(t, pose):
    """Второе дыхание, 2.1 с: собралась в молитве, медуза сжалась в яркую точку у груди — раскинула руки, та
    взлетела маяком высоко над ней (0.50), всё вокруг подняло ветром — медленно опустилась."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["ult"])
    gather = K((0, 0), (0.30, 1), (0.44, 1), (0.52, 0))
    up = K((0.46, 0), (0.72, 1, "out"), (1.55, 1), (1.95, 0))
    jelly(pose, t, (-450 * gather - 100 * up, -330 * gather + 270 * up), 1 - 0.5 * gather + 0.60 * up, up * math.sin(2 * math.pi * 6 * t), 0, 1 - 0.6 * max(gather, up))
    if body == "pray":
        k = K((0, 0), (0.18, 1, "out"))
        tremble = 0.6 * math.sin(2 * math.pi * 11 * t) * K((0.2, 0), (0.44, 1))
        pose("root", move=(0, -10 * k))
        pose("chest", rot=-3 * k + tremble)
        pose("head", rot=-4 * k)
        soft(pose, 5 * k + 4 * wave(t, 3) * k)
        return {"stretch": (1 + 0.02 * k, 1 - 0.04 * k, 0)}
    if body == "call":
        k = K((11 * F, 1), (0.66, 0, "out"))
        air = K((0.46, 0), (0.75, 1), (1.45, 1), (1.62, 0))
        sway = wave(t - 0.5, 0.7)
        pose("root", rot=1.2 * sway * air, move=(0, 46 * air + 8 * math.sin(2 * math.pi * 1.2 * t) * air))
        pose("chest", rot=-7 * k + 1.5 * sway * air)
        pose("head", rot=5 * (1 - k) * air)
        pose("arm_f", rot=-12 * k + 2 * sway * air)
        pose("arm_b", rot=12 * k - 2 * sway * air)
        soft(pose, -14 * k + (8 * math.sin(2 * math.pi * 1.7 * t) - 5) * air)
        return {"stretch": (1 - 0.015 * air, 1 + 0.03 * air, 0)}
    return settling(t, pose, 39 * F)


def hit(t, pose):
    """Попадание, 0.8 с: отшатнулась, медузу отбросило, она испуганно сжалась и вернулась."""
    K = lambda *p: keys(t, *p)
    k = K((0, 0), (0.07, 1, "out"), (0.22, 0.7), (0.72, 0))
    lag = K((0.02, 0), (0.13, 1, "out"), (0.32, -0.35), (0.50, 0.15), (0.65, 0))
    pose("root", rot=4 * k)
    pose("chest", rot=7 * lag + 3 * k)
    pose("head", rot=-9 * lag)
    pose("arm_f", rot=10 * lag)
    pose("arm_b", rot=-5 * lag)
    soft(pose, -13 * lag)
    jelly(pose, t, (-90 * lag, 120 * k), 1 - 0.14 * k, 0, 30 * lag, 1 - 0.6 * k)
    return {"slide": -110 * k, "stretch": (1 - 0.02 * k, 1 - 0.03 * k, 0)}


def guard(t, pose):
    """Блок, 0.8 с: закрылась руками, медуза прыгнула перед ней и раздулась щитом."""
    K = lambda *p: keys(t, *p)
    push = K((0.10, 0), (0.17, 1, "out"), (0.40, 0.8), (0.75, 0))
    front = K((0, 0), (0.09, 1, "out"), (0.45, 1), (0.72, 0))
    jolt = K((0.10, 0), (0.15, 1, "out"), (0.34, 0.1), (0.5, 0))
    jelly(pose, t, (-70 * front - 60 * jolt, -260 * front), 1 + 0.55 * front - 0.12 * jolt, 0, -10 * jolt, 1 - 0.8 * front)
    if body_of(t, PLAN["guard"]) == "guard":
        pose("chest", rot=4 * jolt)
        pose("head", rot=-3 * jolt)
        soft(pose, spring(t, 0.12, -11, 2.0, 3.5))
        return {"slide": -60 * push}
    return {"slide": -60 * push} | settling(t, pose, 13 * F)


def wounded(t, pose):
    """Раненая стойка, 40/11 с по кругу: сидит на коленях, медуза тревожно вьётся у плеча."""
    s = t / CLIPS["wounded"][0]
    b = (0.5 - 0.5 * math.cos(4 * math.pi * s)) ** 0.8
    pose("chest", rot=1.0 - 2.0 * b, move=(0, 6 * b), scale=(1 + 0.012 * b, 1 + 0.010 * b))
    pose("head", rot=-1.4 + 2.6 * b)
    soft(pose, 1.8 * wave(s, 1, 0.2))
    beat = wave(s, 4)
    pose("jelly", rot=6 * wave(s, 2), move=(130 + 26 * wave(s, 1), -330 + 22 * wave(s, 2) + 8 * beat), scale=(0.86 * (1 - 0.05 * beat), 0.86 * (1 + 0.05 * beat)))
    return {}


def death(t, pose):
    """Поражение, 2.0 с: качнулась, опустилась на колени, медуза гаснет и ложится к ней в ладони."""
    K = lambda *p: keys(t, *p)
    down = K((0.3, 0), (1.3, 1))
    jelly(pose, t, (90 * down, -1440 * down), 1 - 0.30 * down, 0, 24 * down, 1 - 0.8 * down)
    if body_of(t, PLAN["death"]) == "guard":
        hurt = K((0, 0), (0.12, 1, "out"), (0.40, 0.6), (0.54, 0.9))
        sink = K((0.32, 0), (0.54, 1, "in"))
        pose("root", rot=5 * hurt)
        pose("chest", rot=7 * hurt - 13 * sink)
        pose("head", rot=-7 * hurt)
        soft(pose, -10 * hurt)
        return {"slide": -80 * hurt, "stretch": (1 + 0.05 * sink, 1 - 0.14 * sink, 0), "alpha": {"jelly": 1 - 0.45 * down}}
    thud = K((0.54, 1), (0.72, -0.2, "out"), (0.90, 0))
    slump = K((0.66, 0), (1.35, 0.8, "out"), (1.9, 1))
    pose("chest", rot=-4 * thud - 4 * slump, move=(0, -7 * slump))
    pose("head", rot=-5 * thud - 9 * slump, move=(3 * slump, -9 * slump))
    soft(pose, spring(t, 0.54, 12, 1.5, 2.6))
    return {"slide": -80 * K((0.54, 1), (0.9, 0)), "stretch": (1 + 0.04 * max(thud, 0), 1 - 0.06 * max(thud, 0) - 0.015 * slump, 0), "alpha": {"jelly": 1 - 0.45 * down}}


def victory(t, pose):
    """Победа, 40/11 с по кругу: смеётся, медуза облетает её кругом."""
    s = t / CLIPS["victory"][0]
    b = 0.5 - 0.5 * math.cos(4 * math.pi * s)
    a = 2 * math.pi * s
    pose("root", rot=0.9 * wave(s, 1), move=(0, 12 * b))
    pose("chest", rot=-1.4 * wave(s, 1, 0.1), move=(0, 6 * b))
    pose("head", rot=2.4 * wave(s, 1, 0.25))
    soft(pose, 3.6 * wave(s, 1, 0.25) + 1.4 * wave(s, 2))
    beat = wave(s, 4)
    near = math.sin(a)  # полкруга перед ней, полкруга за спиной
    pose("jelly", rot=-14 * math.cos(a), move=(-540 + 600 * math.cos(a), -330 - 260 * near + 10 * beat), scale=((1 + 0.12 * near) * (1 - 0.05 * beat), (1 + 0.12 * near) * (1 + 0.05 * beat)))
    return {"z": {"jelly": 0.9 if near > 0 else -0.6}}


def entry(t, pose):
    """Выход, 1.3 с: плавно спустилась, держась за медузу-парашют, — ступила на палубу."""
    K = lambda *p: keys(t, *p)
    fall = K((0, 1), (0.62, 0, "s"))
    jelly(pose, t, (-60 * K((0, 1), (0.6, 1), (1.0, 0)), 240 * K((0, 1), (0.6, 1), (1.0, 0)) + 230 * fall), 1 + 0.5 * K((0, 1), (0.6, 1), (1.0, 0)), 0, 0, 0.4)
    if body_of(t, PLAN["entry"]) == "raise":
        pose("root", rot=3 * wave(t, 0.9) * fall, move=(0, 230 * fall))
        soft(pose, 9 * fall + 4 * wave(t, 1.6) * fall)
        return {"stretch": (1 - 0.01 * fall, 1 + 0.02 * fall, 0)}
    return settling(t, pose, 17 * F)


def settling(t, pose, start):
    """Вернулась в стойку: выдохнула."""
    k = keys(t, (start, 1), (start + 0.34, 0))
    pose("chest", rot=-2.5 * k)
    pose("head", rot=3 * k)
    pose("arm_f", rot=6 * k)
    pose("arm_b", rot=-3 * k)
    soft(pose, spring(t, start, 9, 1.5, 2.4))
    return {"stretch": (1 + 0.012 * k, 1 - 0.03 * k, 0)}


PLAN = {
    "attack": [(0, "stand"), (2 * F, "wind"), (8 * F, "send"), (21 * F, "stand")],
    "skill": [(0, "pray"), (6 * F, "raise"), (27 * F, "stand")],
    "ult": [(0, "pray"), (11 * F, "call"), (39 * F, "stand")],
    "guard": [(0, "stand"), (1 * F, "guard"), (13 * F, "stand")],
    "wounded": [(0, "kneel")],
    "victory": [(0, "win")],
    "death": [(0, "guard"), (13 * F, "kneel")],
    "entry": [(0, "raise"), (17 * F, "stand")],
}
LOOP = 88 * F
CLIPS = {"idle": (LOOP, 2, idle), "attack": (1.25, 1, attack, PLAN["attack"]), "skill": (1.5, 1, skill, PLAN["skill"]), "ult": (2.05, 1, ult, PLAN["ult"]),
         "hit": (0.8, 1, hit, [(0, "stand")]), "guard": (0.85, 1, guard, PLAN["guard"]), "wounded": (LOOP, 2, wounded, PLAN["wounded"]), "death": (2.0, 1, death, PLAN["death"]),
         "victory": (LOOP, 2, victory, PLAN["victory"]), "entry": (1.15, 1, entry, PLAN["entry"])}
