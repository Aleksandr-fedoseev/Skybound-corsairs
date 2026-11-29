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


HOLE_LIGHT = 215   # светлое бесцветное пятно внутри фигуры…
HOLE_WHITE = 230   # …в среднем почти белое…
HOLE_RIM = 120     # …в тёмной обводке (звенья цепи) — просвет; блик на металле окружён светлым
HOLE_MIN_PX = 20   # мелкие пятна не трогаем


def white_holes(img: Image.Image) -> Image.Image:
    """Почти белые бесцветные пятна внутри фигуры (просветы в цепи у Борга) — прозрачные."""
    rgba = np.asarray(img.convert("RGBA")).copy()
    rgb = rgba[..., :3].astype(np.int16)
    lo = rgb.min(axis=2)
    light = (rgba[..., 3] > 0) & (lo >= HOLE_LIGHT) & (rgb.max(axis=2) - lo < 24)
    h, w = light.shape
    seen = np.zeros_like(light)
    for y0, x0 in zip(*np.nonzero(light)):
        if seen[y0, x0]:
            continue
        stack, pts = [(y0, x0)], []
        seen[y0, x0] = True
        while stack:
            y, x = stack.pop()
            pts.append((y, x))
            for ny, nx in ((y + 1, x), (y - 1, x), (y, x + 1), (y, x - 1)):
                if 0 <= ny < h and 0 <= nx < w and light[ny, nx] and not seen[ny, nx]:
                    seen[ny, nx] = True
                    stack.append((ny, nx))
        ys, xs = np.array(pts).T
        if len(pts) < HOLE_MIN_PX or lo[ys, xs].mean() < HOLE_WHITE:
            continue
        # обводка пятна: кольцо в 2 px вокруг него
        y_lo, y_hi, x_lo, x_hi = max(ys.min() - 2, 0), ys.max() + 3, max(xs.min() - 2, 0), xs.max() + 3
        blob = np.zeros((y_hi - y_lo, x_hi - x_lo), np.uint8)
        blob[ys - y_lo, xs - x_lo] = 255
        ring = (np.asarray(Image.fromarray(blob).filter(ImageFilter.MaxFilter(5))) > 0) & (blob == 0)
        if lo[y_lo:y_hi, x_lo:x_hi][ring].mean() <= HOLE_RIM:
            rgba[ys, xs, 3] = 0
    return Image.fromarray(rgba, "RGBA")


def choke(img: Image.Image, darken: float = 0.7) -> Image.Image:
    """Край силуэта: поджать на пиксель и затемнить — светлый ореол от фона становится контуром."""
    rgba = np.asarray(img.convert("RGBA")).astype(np.float32)
    alpha = Image.fromarray(rgba[..., 3].astype(np.uint8), "L")
    inner = np.asarray(alpha.filter(ImageFilter.MinFilter(3)).filter(ImageFilter.GaussianBlur(0.6))).astype(np.float32)
    a = np.minimum(rgba[..., 3], inner)
    # полоса у края — 2 px: темнее, как линия рисунка
    edge = np.asarray(alpha.filter(ImageFilter.MinFilter(5))) < 128
    k = np.where(edge & (a > 0), darken, 1.0)[..., None]
    rgb = rgba[..., :3] * k
    return Image.fromarray(np.dstack([rgb, a]).round().astype(np.uint8), "RGBA")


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
