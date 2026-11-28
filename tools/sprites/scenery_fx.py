#!/usr/bin/env python3
"""Текстуры эффектов живого фона: пылинка, порыв ветра, чайка, лучи заката.

  python3 tools/sprites/scenery_fx.py      # → crates/game/assets/battle/scene/fx/

Лучи — от солнца в точке SUN (кадр 540×960) веером вниз-влево, мягкие, тёплые.
"""
import math
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "crates/game/assets/battle/scene/fx"
SUN = (560, 250)  # чуть правее кадра, за вражеским кораблём


def mote():
    n = 32
    y, x = np.mgrid[0:n, 0:n] - (n - 1) / 2
    a = np.clip(1 - np.hypot(x, y) / (n / 2), 0, 1) ** 2
    rgba = np.dstack([np.ones_like(a), np.ones_like(a), np.ones_like(a), a])
    Image.fromarray((rgba * 255).astype(np.uint8), "RGBA").save(OUT / "mote.png")


def streak():
    w, h = 256, 12
    x = np.linspace(0, 1, w)[None, :]
    y = np.linspace(-1, 1, h)[:, None]
    # хвост слева тает, голова справа ярче
    a = (x ** 1.5) * np.clip(1 - (1 - x) * 0.2, 0, 1) * np.exp(-(y * 2.2) ** 2)
    rgba = np.dstack([np.ones((h, w)), np.ones((h, w)), np.ones((h, w)), a])
    Image.fromarray((rgba * 255).astype(np.uint8), "RGBA").save(OUT / "streak.png")


def bird():
    """Чайка спереди: крылья галочкой; взмах — сжатие по вертикали в игре."""
    s = 4
    w, h = 64 * s, 28 * s
    im = Image.new("RGBA", (w, h))
    d = ImageDraw.Draw(im)
    c = (58, 52, 60, 255)
    body = (w // 2, h // 2 + 4 * s)
    for side in (-1, 1):
        pts = [body, (w // 2 + side * 14 * s, 4 * s), (w // 2 + side * 30 * s, 10 * s)]
        d.line(pts, fill=c, width=3 * s, joint="curve")
    d.ellipse((body[0] - 3 * s, body[1] - 3 * s, body[0] + 3 * s, body[1] + 3 * s), fill=c)
    im.resize((64, 28), Image.LANCZOS).save(OUT / "bird.png")


def rays():
    w, h = 540, 960
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    dx, dy = xx - SUN[0], yy - SUN[1]
    ang = np.arctan2(dy, dx)
    dist = np.hypot(dx, dy)
    a = np.zeros((h, w), np.float32)
    rng = np.random.default_rng(7)
    # веер лучей в сторону сцены (вниз-влево)
    for _ in range(9):
        center = math.radians(rng.uniform(115, 200))
        width = math.radians(rng.uniform(2.5, 7))
        k = rng.uniform(0.5, 1.0)
        diff = np.angle(np.exp(1j * (ang - center)))
        a += k * np.exp(-(diff / width) ** 2)
    a *= np.exp(-dist / 700) * np.clip(dist / 60, 0, 1)
    glow = np.exp(-(dist / 160) ** 2) * 0.8
    a = np.clip(a * 0.55 + glow, 0, 1)
    col = np.dstack([np.full_like(a, 1.0), np.full_like(a, 0.86), np.full_like(a, 0.62)])
    rgba = np.dstack([col, a])
    im = Image.fromarray((rgba * 255).astype(np.uint8), "RGBA").filter(ImageFilter.GaussianBlur(3))
    im.save(OUT / "rays.png", optimize=True)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    mote()
    streak()
    bird()
    rays()
    print(f"{OUT.relative_to(ROOT)}: mote, streak, bird, rays")


if __name__ == "__main__":
    main()
