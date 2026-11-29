#!/usr/bin/env python3
"""Листы эффектов (сетка 3×2 на чёрном, Nano Banana Pro в Meshy) → отдельные спрайты с прозрачностью.

  python3 tools/sprites/vfx_cut.py      # art/2d/fx/meshy_vfx*.png → crates/game/assets/fx/vfx/

Прозрачность — из яркости (эффекты светятся на чёрном), цвет освобождается от чёрного.
Пустое имя в SHEETS — эффект не нужен игре.
"""
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "crates/game/assets/fx/vfx"
SHEETS = {
    "meshy_vfx1.png": [["impact", "slash", "muzzle"], ["splash", "heal", "lightning"]],
    "meshy_vfx2.png": [["ult_burst", "cannon", "crit"], ["smoke", "wind_slash", ""]],
}


def cut(cell: np.ndarray) -> Image.Image:
    al = np.clip((cell.max(-1) - 0.05) / 0.5, 0, 1)
    h, w = al.shape
    edge = np.minimum(np.minimum(np.arange(h), np.arange(h)[::-1])[:, None], np.minimum(np.arange(w), np.arange(w)[::-1])[None, :])
    al *= np.clip(edge / 10, 0, 1)
    col = np.clip(cell / np.maximum(al[..., None], 1e-3), 0, 1)
    im = Image.fromarray((np.dstack([col, al]) * 255).astype(np.uint8), "RGBA")
    return im.crop(im.getbbox())


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for sheet, rows in SHEETS.items():
        src = np.asarray(Image.open(ROOT / "art/2d/fx" / sheet).convert("RGB")).astype(np.float32) / 255
        h, w, _ = src.shape
        for r, names in enumerate(rows):
            for c, name in enumerate(names):
                if name:
                    cell = src[r * h // len(rows):(r + 1) * h // len(rows), c * w // len(names):(c + 1) * w // len(names)]
                    cut(cell).save(OUT / f"{name}.png", optimize=True)
                    print(name)


if __name__ == "__main__":
    main()
