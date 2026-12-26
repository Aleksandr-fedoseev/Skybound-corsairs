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
from PIL import Image, ImageFilter

sys.path.insert(0, str(Path(__file__).resolve().parent))
from video_frames import BG_COLORS, background, touching  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
W, H = 900, 1600


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("unit")
    ap.add_argument("--bg", choices=list(BG_COLORS), default="green")
    ap.add_argument("--clean", action="store_true",
                    help="стойка уже чисто вырезана (кадр из листа поз): прозрачность как есть, без поджатия края — тонкие древко и цепь остаются")
    a = ap.parse_args()
    folder = ROOT / "art/2d" / a.unit
    src = next(folder / f"idle.{e}" for e in ("png", "jpeg", "jpg") if (folder / f"idle.{e}").exists())
    raw = Image.open(src)
    if a.clean:
        rgba = raw.convert("RGBA")
    elif raw.mode == "RGBA" and raw.getextrema()[3][0] == 0:
        # рисунок уже вырезан: своя прозрачность, срезать 1 px края
        # рисунок уже вырезан, но с белой каймой и белыми просветами (звенья цепи Борга):
        # светлое бесцветное, связанное с прозрачным, и крупные белые просветы — тоже фон
        rgba = raw.copy()
        rgb = np.asarray(raw.convert("RGB")).astype(np.int16)
        solid = np.asarray(raw.getchannel("A")) > 200
        white = (rgb.min(axis=2) > 225) & (rgb.max(axis=2) - rgb.min(axis=2) < 16)
        cut = touching(~solid, white) | background(white & solid)
        alpha = np.where(solid & ~cut, 255, 0).astype(np.uint8)
        rgba.putalpha(Image.fromarray(alpha).filter(ImageFilter.MinFilter(5)))
    else:
        img = raw.convert("RGB")
        rgba = img.convert("RGBA")
        rgb = np.asarray(img).astype(np.int16)
        # фон — только почти чистый белый (связанный с краем, плюс ровные просветы внутри);
        # mask_of из keypose.py строже к рисунку: съедает светлые блики у края (лысина Борга),
        # сквозь них проступит фон, и генератор нарисует зелёные волосы
        pure = (rgb.min(axis=2) > 244) & (rgb.max(axis=2) - rgb.min(axis=2) < 8)
        alpha = np.where(background(pure), 0, 255).astype(np.uint8)
        rgba.putalpha(Image.fromarray(alpha).filter(ImageFilter.MinFilter(3)))
    fig = rgba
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
