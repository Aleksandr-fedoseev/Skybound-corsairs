#!/usr/bin/env python3
"""Убрать белую кайму у бойцов, вырезанных с белого фона.

  python3 tools/sprites/defringe.py crates/game/assets/units/mei.png [ещё листы…]
  python3 tools/sprites/defringe.py --all          # все листы в crates/game/assets/units/

Переходные пиксели между белым фоном и контуром рисунка остались непрозрачными и светлыми — на
тёмной палубе это светлая обводка, «вырезано в фотошопе». У края (полоса BAND пикселей) светлым
бесцветным пикселям даём прозрачность по их «белизне» и вычитаем подмешанный белый из цвета.
Белые детали внутри фигуры (одежда Мэй, мундиры) не трогаем: они дальше полосы от края.
Нужны Pillow и numpy.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

UNITS = Path(__file__).resolve().parents[2] / "crates/game/assets/units"
BAND = 3            # пикселей от прозрачного края
WHITE_FROM = 150    # минимум RGB, с которого пиксель считается подмешанным белым…
WHITE_FULL = 246    # …и с которого он — чистый фон
MAX_CHROMA = 40     # насыщенные пиксели (рыжие волосы, зелёная склянка) не трогаем


def band_mask(alpha: np.ndarray) -> np.ndarray:
    """Пиксели фигуры не дальше BAND от прозрачного."""
    outside = Image.fromarray(((alpha < 8) * 255).astype(np.uint8), "L")
    grown = outside.filter(ImageFilter.MaxFilter(2 * BAND + 1))
    return (np.asarray(grown) > 0) & (alpha >= 8)


def defringe(img: Image.Image) -> Image.Image:
    rgba = np.asarray(img.convert("RGBA")).astype(np.float32)
    rgb, alpha = rgba[..., :3], rgba[..., 3]
    near = band_mask(alpha)
    lo = rgb.min(axis=2)
    chroma = rgb.max(axis=2) - lo
    whiteish = near & (lo > WHITE_FROM) & (chroma < MAX_CHROMA)
    # доля белого фона в пикселе: 0 у WHITE_FROM, 1 у WHITE_FULL
    t = np.clip((lo - WHITE_FROM) / (WHITE_FULL - WHITE_FROM), 0.0, 1.0)
    keep = np.where(whiteish, 1.0 - t, 1.0)
    # цвет без белого: c = a·fg + (1−a)·255  →  fg = (c − (1−a)·255) / a
    a = np.clip(keep, 0.15, 1.0)[..., None]
    fg = np.clip((rgb - (1.0 - a) * 255.0) / a, 0.0, 255.0)
    rgb = np.where(whiteish[..., None], fg, rgb)
    alpha = alpha * keep
    rgb = np.where((alpha < 1.0)[..., None], 0.0, rgb)  # прозрачное — чёрное, как было
    out = np.dstack([rgb, alpha]).round().astype(np.uint8)
    return Image.fromarray(out, "RGBA")


def main():
    args = sys.argv[1:]
    paths = sorted(UNITS.glob("*.png")) if args == ["--all"] else [Path(p) for p in args]
    if not paths:
        raise SystemExit(__doc__)
    for p in paths:
        img = Image.open(p)
        out = defringe(img)
        out.save(p)
        print(p.name)


if __name__ == "__main__":
    main()
