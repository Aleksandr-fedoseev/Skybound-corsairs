#!/usr/bin/env python3
"""Полоски над бойцами: рамка (тёмная, латунная кайма) и заливка (белая с бликом, цвет — в игре).

  python3 tools/sprites/battle_bars.py     # → crates/game/assets/battle/bars/

Рисуется в 4× и уменьшается; в игре режется на 9 частей (край BORDER px не растягивается).
"""
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "crates/game/assets/battle/bars"
S = 4


def rounded(w, h, r, fill, outline=None, width=0):
    im = Image.new("RGBA", (w * S, h * S))
    ImageDraw.Draw(im).rounded_rectangle((0, 0, w * S - 1, h * S - 1), r * S, fill=fill, outline=outline, width=width * S)
    return im


def frame():
    w, h = 48, 20
    im = rounded(w, h, 8, (32, 22, 16, 235), (214, 170, 92, 255), 2)
    # тонкая тёмная линия внутри каймы — глубина
    inner = Image.new("RGBA", im.size)
    ImageDraw.Draw(inner).rounded_rectangle((2 * S, 2 * S, (w - 2) * S - 1, (h - 2) * S - 1), 6 * S, outline=(12, 8, 6, 200), width=S)
    im.alpha_composite(inner)
    im.resize((w, h), Image.LANCZOS).save(OUT / "frame.png")


def fill():
    w, h = 40, 14
    base = rounded(w, h, 6, (255, 255, 255, 255))
    a = np.asarray(base).astype(np.float32) / 255
    y = np.linspace(0, 1, h * S)[:, None]
    # блик сверху, тень снизу: множитель яркости по высоте
    shade = 0.78 + 0.32 * np.exp(-((y - 0.22) / 0.16) ** 2) - 0.18 * np.clip((y - 0.6) / 0.4, 0, 1)
    rgb = np.clip(a[..., :3] * shade[..., None], 0, 1)
    out = np.dstack([rgb, a[..., 3:]])
    Image.fromarray((out * 255).astype(np.uint8), "RGBA").resize((w, h), Image.LANCZOS).save(OUT / "fill.png")


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    frame()
    fill()
    print(f"{OUT.relative_to(ROOT)}: frame.png, fill.png")


if __name__ == "__main__":
    main()
