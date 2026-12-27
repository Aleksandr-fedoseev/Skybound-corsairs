"""Юна — бард с гитарой. Всё в ритме: качает на каждую долю, волосы и фалды договаривают.
Позы — цельные рисунки с костями (posed.py), разметка — bard_poses.py."""
import math

from moves import keys, spring, wave
from posed import F, body_of, build

globals().update(build("bard"))


def sway(pose, rot):
    """Волосы, фалды и кушак."""
    pose("hair", rot=rot)
    pose("coat", rot=0.8 * rot)
    pose("coat_f", rot=-0.18 * rot)


def beat(t, bpm=132):
    """Толчок на каждую долю: резко вниз, мягко вверх."""
    p = (t * bpm / 60) % 1
    return math.exp(-4.5 * p) * math.sin(math.pi * min(1, p * 1.6))


def idle(t, pose):
    """Стойка, 8 долей по кругу: наигрывает, притопывает, покачивает головой."""
    s = t / CLIPS["idle"][0]
    bar = wave(s, 2)
    b = beat(t, 60 * 8 / CLIPS["idle"][0])
    pose("root", rot=1.0 * bar, move=(5 * bar, -7 * b))
    pose("chest", rot=-1.2 * wave(s, 2, 0.08), move=(0, -5 * b))
    pose("head", rot=2.6 * wave(s, 2, 0.12) - 1.5 * b)
    pose("arm_r", rot=3.4 * wave(s, 8), move=(0, 3 * wave(s, 8)))
    pose("arm_l", rot=0.7 * wave(s, 4, 0.1))
    sway(pose, 2.8 * wave(s, 2, 0.25) + 1.1 * b)
    return {}


HIT = 0.42  # аккорд


def attack(t, pose):
    """Искристый аккорд, 1.3 с: вскинула руку, гриф вперёд — и с размаха по струнам (0.42), гитара отдаёт в руки."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["attack"])
    if body == "wind":
        k = K((2 * F, 0), (7 * F, 1, "out"))
        pose("root", rot=2.5 * k, move=(-26 * k, 0))
        pose("chest", rot=4 * k)
        pose("head", rot=-2 * k)
        pose("arm_r", rot=7 * k)
        sway(pose, -9 * k)
        return {"stretch": (1 - 0.01 * k, 1 + 0.03 * k, 0)}
    if body == "strum":
        k = K((9 * F, 1), (HIT, 0, "out"))
        ring = spring(t, HIT, 1, 8, 6)
        lift = K((0.80, 0), (0.95, 1))
        pose("root", rot=5 * k + 1.5 * lift, move=(-54 * k + 8 * ring, 0))
        pose("chest", rot=8 * k - 1.4 * ring + 2 * lift)
        pose("head", rot=-4 * k + 2 * ring)
        pose("arm_r", rot=10 * k + 2 * ring)
        sway(pose, -15 * k + spring(t, HIT, 13, 2.0, 2.8))
        return {"stretch": (1 + 0.05 * k + 0.010 * ring, 1 - 0.05 * k - 0.012 * ring, 0)}
    return settling(t, pose, 23 * F) if t > 0.5 else {}


def skill(t, pose):
    """Шанти абордажа, 1.7 с: топнула — запела, кулак к небу качает на каждую долю, весь отряд подхватывает —
    подпрыгнула на последней строке."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["skill"])
    if body == "sing":
        k = K((3 * F, 1), (0.28, 0, "out"))
        b = beat(t - 0.125, 176)
        side = wave(t - 0.125, 1.45)
        pose("root", rot=1.8 * side, move=(9 * side, -12 * b))
        pose("chest", rot=-5 * k - 1.4 * side, move=(0, -8 * b))
        pose("head", rot=-4 * k + 3.2 * side)
        pose("arm_r", rot=-12 * k + 6 * b, move=(0, -34 * b))
        sway(pose, -10 * k + 5 * side + 4 * b)
        return {"stretch": (1 + 0.022 * b, 1 - 0.03 * b + 0.01, 0)}
    if body == "jump":
        u = K((26 * F, 0), (35 * F, 1, "lin"))
        arc = 4 * u * (1 - u)
        pose("root", rot=4 - 8 * u, move=(0, 170 * arc))
        pose("head", rot=5 - 8 * u)
        sway(pose, -12 + 26 * u)
        return {"stretch": (1 - 0.02 * arc, 1 + 0.035 * arc, 0)}
    if t > 1:
        return settling(t, pose, 35 * F)
    k = K((0, 0), (2 * F, 1, "out"), (3 * F, 0.6))
    pose("chest", rot=-3 * k)
    return {"stretch": (1 + 0.02 * k, 1 - 0.05 * k, 0)}


def ult(t, pose):
    """Абордажный марш, 2.2 с: прыжок с гитарой — проехалась на коленях, выгнулась и рвёт соло, всё быстрее —
    последний аккорд, вскочила."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["ult"])
    if body == "jump":
        u = K((2 * F, 0), (10 * F, 1, "lin"))
        arc = 4 * u * (1 - u)
        pose("root", rot=6 - 12 * u, move=(-90 * (1 - u), 190 * arc))
        pose("head", rot=6 - 10 * u)
        sway(pose, -14 + 30 * u)
        return {"stretch": (1 - 0.02 * arc, 1 + 0.04 * arc, 0)}
    if body == "solo":
        slide = K((10 * F, 1), (0.80, 0, "out"))
        thud = K((10 * F, 1), (0.54, -0.2, "out"), (0.68, 0))
        fast = K((0.6, 0), (0.8, 1), (1.62, 1), (1.72, 0))
        speed = 7 + 5 * K((0.8, 0), (1.5, 1))
        riff = math.sin(2 * math.pi * speed * (t - 0.6)) * fast
        lean = wave(t - 0.6, 0.85) * fast
        bang = beat(t - 0.6, 190) * fast
        pose("root", rot=1.6 * lean)
        pose("chest", rot=-4 * thud + 3 * lean, move=(0, -5 * bang))
        pose("head", rot=5 * lean - 4 * bang)
        pose("arm_r", rot=2.4 * riff, move=(0, 5 * riff))
        pose("arm_l", rot=-1.4 * lean)
        sway(pose, -16 * slide + 8 * lean + 5 * bang)
        return {"slide": -150 * slide, "stretch": (1 + 0.05 * max(thud, 0), 1 - 0.07 * max(thud, 0), 0)}
    if body == "strum":
        k = K((42 * F, 1), (44 * F, 0, "out"))
        ring = spring(t, 44 * F, 1, 7, 6)
        pose("root", rot=4 * k, move=(0, 0))
        pose("chest", rot=8 * k - 1.4 * ring)
        pose("arm_r", rot=9 * k + 2 * ring)
        sway(pose, -14 * k + spring(t, 44 * F, 12, 2.0, 2.8))
        return {"stretch": (1 + 0.05 * k, 1 - 0.06 * k, 0)}
    if t > 1:
        return settling(t, pose, 50 * F)
    k = K((0, 0), (2 * F, 1, "out"))
    pose("chest", rot=-4 * k)
    return {"stretch": (1 + 0.04 * k, 1 - 0.08 * k, 0)}


def hit(t, pose):
    """Попадание, 0.8 с: отшатнулась, волосы хлестнули, тряхнула головой."""
    K = lambda *p: keys(t, *p)
    k = K((0, 0), (0.07, 1, "out"), (0.22, 0.7), (0.72, 0))
    lag = K((0.02, 0), (0.13, 1, "out"), (0.32, -0.35), (0.50, 0.15), (0.65, 0))
    pose("root", rot=4 * k)
    pose("chest", rot=7 * lag + 3 * k)
    pose("head", rot=-10 * lag)
    pose("arm_r", rot=5 * lag)
    sway(pose, -16 * lag)
    return {"slide": -105 * k, "stretch": (1 - 0.02 * k, 1 - 0.03 * k, 0)}


def guard(t, pose):
    """Блок, 0.75 с: закрылась декой, гитара загудела."""
    K = lambda *p: keys(t, *p)
    push = K((0.10, 0), (0.17, 1, "out"), (0.38, 0.8), (0.70, 0))
    if body_of(t, PLAN["guard"]) == "guard":
        jolt = K((0.10, 0), (0.14, 1, "out"), (0.32, 0.1), (0.45, 0))
        hum = 0.9 * spring(t, 0.13, 1, 13, 7)
        pose("chest", rot=4 * jolt + hum)
        pose("head", rot=-4 * jolt)
        sway(pose, spring(t, 0.12, -13, 2.0, 3.5))
        return {"slide": -70 * push, "stretch": (1 - 0.03 * jolt, 1, 0)}
    return {"slide": -70 * push} | settling(t, pose, 13 * F)


def wounded(t, pose):
    """Раненая стойка, по кругу: оперлась на гитару, переводит дух."""
    s = t / CLIPS["wounded"][0]
    b = (0.5 - 0.5 * math.cos(4 * math.pi * s)) ** 0.8
    pose("chest", rot=1.1 - 2.2 * b, move=(0, 6 * b), scale=(1 + 0.012 * b, 1 + 0.010 * b))
    pose("head", rot=-1.5 + 2.8 * b)
    sway(pose, 2.0 * wave(s, 1, 0.2))
    return {}


def death(t, pose):
    """Поражение, 1.9 с: качнулась, упёрлась гитарой в палубу и осела."""
    K = lambda *p: keys(t, *p)
    if body_of(t, PLAN["death"]) == "guard":
        hurt = K((0, 0), (0.11, 1, "out"), (0.36, 0.6), (0.5, 0.9))
        sink = K((0.28, 0), (0.5, 1, "in"))
        pose("root", rot=5 * hurt)
        pose("chest", rot=7 * hurt - 14 * sink)
        pose("head", rot=-8 * hurt)
        sway(pose, -14 * hurt)
        return {"slide": -85 * hurt, "stretch": (1 + 0.05 * sink, 1 - 0.15 * sink, 0)}
    thud = K((0.5, 1), (0.66, -0.2, "out"), (0.84, 0))
    slump = K((0.62, 0), (1.25, 0.8, "out"), (1.8, 1))
    pose("chest", rot=-4 * thud - 5 * slump, move=(0, -7 * slump))
    pose("head", rot=-6 * thud - 10 * slump, move=(3 * slump, -10 * slump))
    sway(pose, spring(t, 0.5, 14, 1.6, 2.6))
    return {"slide": -85 * K((0.5, 1), (0.86, 0)), "stretch": (1 + 0.04 * max(thud, 0), 1 - 0.06 * max(thud, 0) - 0.015 * slump, 0)}


def victory(t, pose):
    """Победа, по кругу: озорной поклон, рука в сторону, подмигивает."""
    s = t / CLIPS["victory"][0]
    b = 0.5 - 0.5 * math.cos(4 * math.pi * s)
    pose("root", rot=1.0 * wave(s, 1))
    pose("chest", rot=-2.2 * b, move=(0, -6 * b))
    pose("head", rot=2.6 * wave(s, 1, 0.2) - 1.5 * b)
    pose("arm_r", rot=3 * wave(s, 1, 0.3) + 2 * b)
    sway(pose, 4 * wave(s, 1, 0.25) + 1.6 * wave(s, 2))
    return {}


def entry(t, pose):
    """Выход, 1.2 с: впрыгнула с гитарой, ударила по струнам в приземлении."""
    K = lambda *p: keys(t, *p)
    body = body_of(t, PLAN["entry"])
    if body == "jump":
        fall = K((0, 1), (8 * F, 0, "in"))
        pose("root", rot=5 * fall, move=(-110 * fall, 250 * fall))
        sway(pose, 14 + 4 * wave(t, 5))
        return {"stretch": (0.97, 1.05, 0)}
    if body == "strum":
        thud = K((8 * F, 1), (0.48, -0.25, "out"), (0.62, 0))
        ring = spring(t, 9 * F, 1, 8, 6)
        pose("chest", rot=-5 * thud - 1.3 * ring)
        pose("arm_r", rot=8 * max(thud, 0) + 2 * ring)
        sway(pose, spring(t, 8 * F, -18, 1.9, 2.8))
        return {"stretch": (1 + 0.06 * max(thud, 0), 1 - 0.09 * max(thud, 0), 0)}
    return settling(t, pose, 19 * F)


def settling(t, pose, start):
    """Вернулась в стойку: спружинила и поймала ритм."""
    k = keys(t, (start, 1), (start + 0.28, 0))
    pose("chest", rot=-3 * k)
    pose("head", rot=4 * k)
    pose("arm_r", rot=5 * k)
    sway(pose, spring(t, start, 12, 1.7, 2.4))
    return {"stretch": (1 + 0.02 * k, 1 - 0.045 * k, 0)}


PLAN = {
    "attack": [(0, "stand"), (2 * F, "wind"), (9 * F, "strum"), (23 * F, "stand")],
    "skill": [(0, "stand"), (3 * F, "sing"), (26 * F, "jump"), (35 * F, "stand")],
    "ult": [(0, "stand"), (2 * F, "jump"), (10 * F, "solo"), (42 * F, "strum"), (50 * F, "stand")],
    "guard": [(0, "stand"), (1 * F, "guard"), (13 * F, "stand")],
    "wounded": [(0, "kneel")],
    "victory": [(0, "win")],
    "death": [(0, "guard"), (12 * F, "kneel")],
    "entry": [(0, "jump"), (8 * F, "strum"), (19 * F, "stand")],
}
LOOP = 88 * F
CLIPS = {"idle": (LOOP, 2, idle), "attack": (1.3, 1, attack, PLAN["attack"]), "skill": (1.8, 1, skill, PLAN["skill"]), "ult": (2.4, 1, ult, PLAN["ult"]),
         "hit": (0.8, 1, hit, [(0, "stand")]), "guard": (0.8, 1, guard, PLAN["guard"]), "wounded": (LOOP, 2, wounded, PLAN["wounded"]), "death": (1.9, 1, death, PLAN["death"]),
         "victory": (LOOP, 2, victory, PLAN["victory"]), "entry": (1.15, 1, entry, PLAN["entry"])}
