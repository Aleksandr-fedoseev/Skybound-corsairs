"""Цельный рисунок позы как разворот куклы: одна картинка на сетке, гибкие места — многоугольники с костями.

  drawn_body("throw1", foot=(700, 2300), at=(750, 2600), parts={"arm": Part(ось, конец, область, родитель)})

Точки — в пикселях рисунка 1512×2688 (как в puppet_src). `foot` — опорная точка на рисунке, `at` — куда она
встаёт на поле куклы, `scale` — если рисунок крупнее остальных.
"""
from types import SimpleNamespace

import numpy as np


def Part(pivot, tip, area, parent="chest", soft=45):
    """Гибкое место: ось вращения, конец кости, многоугольник области, кость-родитель, мягкость края (px)."""
    return SimpleNamespace(pivot=pivot, tip=tip, area=np.array(area, float), parent=parent, soft=soft)


def inside(pts, poly, soft):
    """Доля 0…1: глубоко внутри многоугольника — 1, снаружи дальше `soft`/2 — 0."""
    x, y = pts[:, 0], pts[:, 1]
    a, b = poly, np.roll(poly, -1, 0)
    odd = np.zeros(len(pts), bool)
    dist = np.full(len(pts), 1e9)
    for (x1, y1), (x2, y2) in zip(a, b):
        cross = (y1 > y) != (y2 > y)
        with np.errstate(divide="ignore", invalid="ignore"):
            odd ^= cross & (x < (x2 - x1) * (y - y1) / (y2 - y1 if y2 != y1 else 1e-9) + x1)
        dx, dy = x2 - x1, y2 - y1
        k = np.clip(((x - x1) * dx + (y - y1) * dy) / max(dx * dx + dy * dy, 1e-9), 0, 1)
        dist = np.minimum(dist, np.hypot(x - x1 - k * dx, y - y1 - k * dy))
    k = np.clip(np.where(odd, dist, -dist) / soft + 0.5, 0, 1)
    return k * k * (3 - 2 * k)


def drawn_body(name, foot, at, waist, neck, parts, scale=1.0, track=None, still=None, bend=(-1, -1), extra=()):
    """`waist` и `neck` — точки пояса и шеи: ниже пояса рисунок стоит, выше — качается грудью."""
    move = lambda p: (at[0] + (p[0] - foot[0]) * scale, at[1] + (p[1] - foot[1]) * scale)

    def tune(pts, bones):
        if "root" not in bones:
            return {}
        src = np.stack([(pts[:, 0] - at[0]) / scale + foot[0], (pts[:, 1] - at[1]) / scale + foot[1]], 1)
        out, rest = {}, np.ones(len(pts))
        for bone, p in reversed(list(parts.items())):       # последняя в списке область — главная
            k = inside(src, p.area, p.soft) * rest
            out[bone], rest = k, rest * (1 - k)
        up = np.clip((waist[1] - src[:, 1]) / 130 + 0.5, 0, 1)
        out["chest"], out["root"] = up * rest, (1 - up) * rest
        total = {b: out[b] for b in ("root", "chest", *parts)}
        # Веса уже полные: движок применяет доли по очереди, пересчитываем их в «долю от остатка».
        left, result = np.ones(len(pts)), {}
        for b in reversed(list(total)):
            result[b] = np.where(left > 1e-4, np.clip(total[b] / np.maximum(left, 1e-4), 0, 1), 0)
            left = left - total[b]
        return dict(reversed(list(result.items())))

    bones = {"root": (move((waist[0], waist[1] + 200)), move(waist), None), "chest": (move(waist), move(neck), "root")}
    for bone, p in parts.items():
        bones[bone] = (move(p.pivot), move(p.tip), p.parent)
    for bone, (a, b, parent) in (still or {}).items():     # кости стойки, которых нет на рисунке: движок ждёт их
        bones.setdefault(bone, (a, b, parent if parent in bones or parent in (still or {}) else None))
    return SimpleNamespace(
        HEEL=at, AXIS=at, BEND=bend, tune=tune, TRAILS={}, BONES=bones, DEFAULT=(name,),
        TRACK={k: (bone, move(p)) for k, (bone, p) in (track or {}).items()},
        PIECES=[(name, 0.2, ["root", "chest", *parts], {"from": (foot, (foot[0], foot[1] - 1000)), "to": (at, move((foot[0], foot[1] - 1000)))}), *extra])
