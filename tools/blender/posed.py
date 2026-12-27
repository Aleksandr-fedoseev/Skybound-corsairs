"""Герой из цельных рисунков поз: разметка <облик>_poses.py + области puppet/areas.json → развороты куклы для puppet.py.

  from posed import build
  globals().update(build("shade", BLADES))   # BODIES, PIECES, BONES… — то, что ждёт puppet.py
"""
import importlib
import json
import os

from drawn import Part, drawn_body

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
F = 1 / 24


def body_of(t, plan):
    """Какой рисунок стоит в момент t: план — [(с какой секунды, поза), …]."""
    name = "stand"
    for start, body in plan:
        if t >= start - 1e-3:
            name = body
    return name


def build(art, colors=None):
    """`colors` — цвет следа по клинкам: в позе blades = {"имя": (кость, основание, остриё)}."""
    poses = importlib.import_module(f"{art}_poses")
    areas = json.load(open(os.path.join(ROOT, "art/2d", art, "puppet/areas.json")))
    bodies = {}
    for key, spec in poses.POSES.items():
        spec = dict(spec)
        at, scale, foot = spec.pop("at", poses.AT), spec.pop("scale", 1.0), spec["foot"]
        blades, track, extra = spec.pop("blades", {}), spec.pop("track", None), spec.pop("extra", getattr(poses, "EXTRA", ()))
        spec["parts"] = {k: Part(v[0], v[1], areas[f"{key}/{k}"], *v[3:]) for k, v in spec["parts"].items()}
        body = drawn_body(**spec, at=at, scale=scale, still=poses.STILL, bend=(1, 1), track=track, extra=extra)
        move = lambda p: (at[0] + (p[0] - foot[0]) * scale, at[1] + (p[1] - foot[1]) * scale)
        body.TRAILS = {n: (bone, move(a), move(b), (colors or {}).get(n, (0.8, 0.9, 1.0, 0.9))) for n, (bone, a, b) in blades.items()}
        body.DEFAULT = (spec["name"], *(p[0] for p in extra))
        bodies[key] = body
    stand = bodies.pop("stand")
    for body in bodies.values():
        body.TRAILS = stand.TRAILS | body.TRAILS
    return {"BODIES": bodies, "VIEW": poses.VIEW, "AT": poses.AT, "HEEL": stand.HEEL, "AXIS": stand.AXIS, "BEND": stand.BEND, "tune": stand.tune,
            "BONES": stand.BONES, "PIECES": stand.PIECES, "DEFAULT": stand.DEFAULT, "TRAILS": stand.TRAILS, "TRACK": stand.TRACK}
