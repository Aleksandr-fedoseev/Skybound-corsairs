#!/usr/bin/env python3
"""Стирает нарисованные крылья мельниц с панорамы неба: в игре их заменяют вращающиеся спрайты.

1. Маска крыльев — толстые линии от втулки к концам (координаты в px панорамы).
2. Заливка маски цветом окрестности (диффузия), затем мягкая перерисовка окна в ComfyUI
   (Flux 2 Klein, увеличенное ×4 окно), вклейка по маске с мягким краем.

    python3 tools/comfy/mills.py art/2d/sky/pano_ring.png --denoise 0.6 --seed 3
"""
from __future__ import annotations

import argparse
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

sys.path.insert(0, str(Path(__file__).parent))
import sky_pano  # noqa: E402
from generate import DEFAULT_URL, run  # noqa: E402

MILLS = [  # втулка, концы крыльев, толщина линии
    ((815, 425), [(790, 403), (788, 408), (834, 396), (839, 404), (798, 460), (848, 455)], 15),
    ((764, 438), [(751, 425), (777, 428), (749, 453)], 8),
    ((721, 459), [(709, 444), (705, 448), (734, 446), (705, 477), (728, 480)], 8),
]
# Силуэты, которые восстанавливаются из исходника: дыры от крыльев внутри заливаются цветом
# только этого же силуэта (колпак и верх башни большой мельницы лежали под крыльями).
KEEP = [
    [(812, 432), (816, 421), (824, 416), (832, 419), (839, 432), (842, 446), (841, 458), (811, 458)],
]
BOX = (688, 384, 864, 504)   # окно перерисовки (кратно 16 после ×4)
K = 4

PROMPT = (
    "Painterly anime background art, a tiny village on a floating grass island at sunrise: "
    "stone and wooden mill towers with conical roofs and no sails, thatched cottages, warm peach "
    "and pink sky with soft clouds behind. Hand painted brush texture, soft light."
)


def mask(size) -> Image.Image:
    m = Image.new("L", size, 0)
    d = ImageDraw.Draw(m)
    for hub, tips, w in MILLS:
        for t in tips:
            d.line([hub, t], fill=255, width=w)
            d.ellipse([t[0] - w / 2, t[1] - w / 2, t[0] + w / 2, t[1] + w / 2], fill=255)
        d.ellipse([hub[0] - w / 2, hub[1] - w / 2, hub[0] + w / 2, hub[1] + w / 2], fill=255)
    return m.filter(ImageFilter.MaxFilter(5))


def diffuse_fill(img: np.ndarray, hole: np.ndarray, iters: int = 400) -> np.ndarray:
    """Заливает дыру цветом краёв: размытие с повторной вклейкой известных пикселей."""
    out = img.astype(np.float32).copy()
    known = ~hole
    out[hole] = out[known].mean(axis=0)
    for _ in range(iters):
        p = np.pad(out, ((1, 1), (1, 1), (0, 0)), mode="edge")
        blur = (p[:-2, 1:-1] + p[2:, 1:-1] + p[1:-1, :-2] + p[1:-1, 2:]) / 4
        out[hole] = blur[hole]
    return out


def fill_inside(img: np.ndarray, hole: np.ndarray, inside: np.ndarray, iters: int = 300) -> np.ndarray:
    """Как diffuse_fill, но соседи берутся только внутри силуэта."""
    out = img.astype(np.float32).copy()
    w = inside.astype(np.float32)[..., None]
    todo = hole & inside
    for _ in range(iters):
        p = np.pad(out * w, ((1, 1), (1, 1), (0, 0)))
        q = np.pad(w, ((1, 1), (1, 1), (0, 0)))
        s = p[:-2, 1:-1] + p[2:, 1:-1] + p[1:-1, :-2] + p[1:-1, 2:]
        n = q[:-2, 1:-1] + q[2:, 1:-1] + q[1:-1, :-2] + q[1:-1, 2:]
        out[todo] = (s / np.maximum(n, 1e-6))[todo]
    return out


def main() -> int:
    p = argparse.ArgumentParser()
    p.add_argument("src", type=Path)
    p.add_argument("--out", type=Path)
    p.add_argument("--denoise", type=float, default=0.6)
    p.add_argument("--seed", type=int, default=1)
    p.add_argument("--steps", type=int, default=30)
    p.add_argument("--cfg", type=float, default=4.0)
    p.add_argument("--no-comfy", action="store_true", help="только заливка, без перерисовки")
    p.add_argument("--url", default=DEFAULT_URL)
    a = p.parse_args()

    im = Image.open(a.src).convert("RGB")
    m = mask(im.size)
    hole = np.asarray(m) > 0
    filled = Image.fromarray(diffuse_fill(np.asarray(im), hole).clip(0, 255).astype(np.uint8))
    for poly in KEEP:
        inside = Image.new("L", im.size, 0)
        ImageDraw.Draw(inside).polygon(poly, fill=255)
        rebuilt = Image.fromarray(fill_inside(np.asarray(im), hole, np.asarray(inside) > 0).clip(0, 255).astype(np.uint8))
        filled = Image.composite(rebuilt, filled, inside.filter(ImageFilter.GaussianBlur(0.7)))
        # Силуэт тоже перерисовывается — модель придаёт ему форму.
        m = Image.fromarray(np.maximum(np.asarray(m), np.asarray(inside)))
    result = filled
    if not a.no_comfy:
        w, h = (BOX[2] - BOX[0]) * K, (BOX[3] - BOX[1]) * K
        work = sky_pano.OUT / "_mills"
        work.mkdir(parents=True, exist_ok=True)
        filled.crop(BOX).resize((w, h), Image.Resampling.LANCZOS).save(work / "win.png")
        soft = m.filter(ImageFilter.MaxFilter(5)).crop(BOX).resize((w, h), Image.Resampling.BILINEAR)
        soft.filter(ImageFilter.GaussianBlur(6)).convert("RGB").save(work / "mask.png")
        wf = sky_pano.seam_wf(sky_pano.upload(a.url, work / "win.png"), sky_pano.upload(a.url, work / "mask.png"),
                              a.seed, w, h, a.steps, a.cfg, a.denoise)
        wf["4"]["inputs"]["text"] = PROMPT
        (work / "out.png").write_bytes(run(a.url, wf, 900)[0])
        painted = Image.open(work / "out.png").convert("RGB").resize(
            (BOX[2] - BOX[0], BOX[3] - BOX[1]), Image.Resampling.LANCZOS)
        layer = filled.copy()
        layer.paste(painted, BOX[:2])
        # Вклейка только по маске (чуть шире, мягкий край): остальное — исходные пиксели.
        blend = m.filter(ImageFilter.MaxFilter(3)).filter(ImageFilter.GaussianBlur(1.2))
        result = Image.composite(layer, im, blend)
    out = a.out or a.src.with_name(a.src.stem + "_nomills.png")
    result.save(out)
    print(out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
