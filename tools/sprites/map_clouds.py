#!/usr/bin/env python3
"""Дневные облака карты из закатных облаков главного меню: розовый → кремовый, тени голубоватые.

  python3 tools/sprites/map_clouds.py   # menu/cloud_N.png → map/cloud_N.png
"""
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[2] / "crates/game/assets"
CREAM = np.array([1.0, 0.97, 0.91])
SHADE = np.array([0.74, 0.80, 0.92])

for k in range(1, 5):
    a = np.asarray(Image.open(ROOT / f"menu/cloud_{k}.png").convert("RGBA")).astype(np.float32)
    rgb = a[..., :3] / 255
    lum = rgb @ np.array([0.3, 0.59, 0.11])
    t = np.clip((lum - 0.4) / 0.45, 0, 1)[..., None]
    base = (SHADE * (1 - t) + CREAM * t) * np.clip(lum * 1.25 + 0.12, 0, 1)[..., None]
    a[..., :3] = np.clip((base * 0.9 + rgb * 0.1) * 255, 0, 255)
    Image.fromarray(a.astype(np.uint8), "RGBA").save(ROOT / f"map/cloud_{k}.png", optimize=True)
    print(f"map/cloud_{k}.png")
