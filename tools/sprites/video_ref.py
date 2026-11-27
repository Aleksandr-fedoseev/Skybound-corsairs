#!/usr/bin/env python3
"""Заготовка для видео бойца: его стойка на ровном фоне 9:16 (для Veo/Kling).

  python3 tools/sprites/video_ref.py kaya                 # → art/2d/kaya/video/ref.png, зелёный фон
  python3 tools/sprites/video_ref.py mei --bg magenta     # у кого есть зелёное (склянка Мэй)

Стойка берётся из art/2d/<боец>/idle.(png|jpeg) — рисунок на белом. Белые просветы внутри фигуры
(между рукой и телом) тоже становятся фоном, иначе генератор дорисует на их месте тряпку.
Видео потом режет video_frames.py с тем же --bg.
"""
import argparse
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
from defringe import defringe  # noqa: E402
from keypose import load, mask_of  # noqa: E402
from video_frames import BG_COLORS, background  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
W, H = 900, 1600


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("unit")
    ap.add_argument("--bg", choices=list(BG_COLORS), default="green")
    a = ap.parse_args()
    folder = ROOT / "art/2d" / a.unit
    img = load(folder, "idle")
    rgba = img.convert("RGBA")
    alpha = np.asarray(mask_of(img)).copy()
    rgb = np.asarray(img).astype(np.int16)
    # просвет фона — ровное почти чистое белое; одежда белая, но с тенями — её не трогаем
    pure = (rgb.min(axis=2) > 247) & (rgb.max(axis=2) - rgb.min(axis=2) < 6)
    holes = background(pure)
    alpha[holes] = 0
    rgba.putalpha(Image.fromarray(alpha))
    fig = defringe(rgba)
    fig = fig.crop(fig.getbbox())
    s = min(H * 0.78 / fig.height, W * 0.8 / fig.width)
    fig = fig.resize((round(fig.width * s), round(fig.height * s)), Image.Resampling.LANCZOS)
    can = Image.new("RGBA", (W, H), BG_COLORS[a.bg] + (255,))
    can.alpha_composite(fig, ((W - fig.width) // 2, H - fig.height - int(H * 0.1)))
    out = folder / "video" / "ref.png"
    out.parent.mkdir(exist_ok=True)
    can.convert("RGB").save(out)
    print(out.relative_to(ROOT))


if __name__ == "__main__":
    main()
