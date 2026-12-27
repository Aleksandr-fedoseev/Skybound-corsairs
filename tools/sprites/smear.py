#!/usr/bin/env python3
"""Смаз вращения на кадрах куклы: чем дальше от оси, тем сильнее размыто вдоль поворота, и след прошлой фазы.

  python3 tools/sprites/smear.py ren   # клипы и кадры — SMEAR в tools/blender/heroes/<герой>.py; зовёт render_hero.sh
"""
import importlib
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[2]


def blur_x(a, r):
    """Скользящее среднее по горизонтали (цвет умножен на прозрачность)."""
    c = np.cumsum(np.pad(a, ((0, 0), (r + 1, r), (0, 0))), axis=1, dtype=np.float64)
    return ((c[:, 2 * r + 1:] - c[:, :-2 * r - 1]) / (2 * r + 1)).astype(np.float32)


def main(hero, clips):
    sys.path.insert(0, str(ROOT / "tools/blender"))
    spec = importlib.import_module(f"heroes.{hero}")
    for clip, (first, last) in getattr(spec, "SMEAR", {}).items():
        folder = ROOT / "art/2d" / hero / "puppet/frames" / clip
        meta = json.loads((folder / "meta.json").read_text())
        if (clips and clip not in clips) or meta.get("smeared"):
            continue
        k = meta["scale"]
        axis = (spec.AXIS[0] - meta["view"][0]) * k
        load = lambda i: np.asarray(Image.open(folder / f"{i:04}.png").convert("RGBa")).astype(np.float32)
        raw = {i: load(i) for i in range(first - 1, last + 1)}
        away = np.clip(np.abs(np.arange(raw[first].shape[1]) - axis) / (620 * k), 0, 1)[None, :, None]
        for i in range(first, last + 1):
            now = raw[i]
            soft = blur_x(now, round(70 * k))
            now = now * (1 - 0.72 * away) + soft * 1.25 * 0.72 * away        # клинки и полы смазаны, тело резкое
            ghost = blur_x(raw[i - 1], round(110 * k)) * 0.5 * (0.25 + 0.75 * away)
            now = now + ghost * (1 - now[..., 3:] / 255).clip(0, 1)
            Image.fromarray(now.clip(0, 255).round().astype(np.uint8), "RGBa").convert("RGBA").save(folder / f"{i:04}.png")
        meta["smeared"] = True
        (folder / "meta.json").write_text(json.dumps(meta))
        print(hero, clip, f"смаз {first}–{last}")


main(sys.argv[1], sys.argv[2:])
