#!/usr/bin/env python3
"""Карты глав 4–6: рисунок Gemini 9:16 (art/2d/map/<имя>.png) → crates/game/assets/map/<имя>.jpg.

    GEMINI_RATIO=9:16 target/release/webctl gemini-image art/2d/map/haven.png art/2d/map/haven.txt
    python3 tools/sprites/map_chapters.py [имя …]

Ширина 1080 (полотно 540 ×2). Снизу карту закрывает гряда, сверху последней главы — заголовок: там, где
рисунку не хватает неба, холст наращивается (в data/map.json — новая высота и сдвиг этапов).
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter, ImageOps

ROOT = Path(__file__).resolve().parents[2]
MAPS = ROOT / "crates/game/assets/map"
BOTTOM = {"nest": 180}   # отражённое небо под гряду
TOP = {"heart": 240}     # небо и облака над Сердцем
SKY = (21, 57, 92)
# Облака над Сердцем: (рисунок, x, y, ширина).
CLOUDS = [("cloud_4", -260, 60, 900), ("cloud_4", 520, 90, 820), ("cloud_1", -120, 120, 420), ("cloud_2", 790, 130, 400)]


def build(name):
    im = Image.open(ROOT / f"art/2d/map/{name}.png").convert("RGB")
    im = im.resize((1080, round(im.height * 1080 / im.width)), Image.LANCZOS)
    cut = (im.height - 1920) // 2
    im = im.crop((0, cut, 1080, cut + 1920))
    if pad := BOTTOM.get(name):
        out = Image.new("RGB", (1080, 1920 + pad))
        out.paste(im, (0, 0))
        out.paste(ImageOps.flip(im.crop((0, 1920 - pad, 1080, 1920))), (0, 1920))
        im = out
    if pad := TOP.get(name):
        out = Image.new("RGB", (1080, im.height + pad), SKY)
        out.paste(im, (0, pad))
        a, b = (np.asarray(x).astype(float) for x in (out, out.filter(ImageFilter.GaussianBlur(14))))
        w = np.clip(1 - np.abs(np.arange(out.height) - pad) / 26, 0, 1)[:, None, None]
        im = Image.fromarray((a * (1 - w) + b * w).astype(np.uint8))
        for cloud, x, y, width in CLOUDS:
            c = Image.open(MAPS / f"{cloud}.png").convert("RGBA")
            c = np.asarray(c.resize((width, c.height * width // c.width), Image.LANCZOS)).astype(float)
            light = c[..., :3].mean(2, keepdims=True) / 255
            c[..., :3] = np.array([58, 108, 138]) * (1 - light) + np.array([176, 212, 224]) * light
            c = Image.fromarray(c.clip(0, 255).astype(np.uint8))
            im.paste(c, (x, y), c)
    im.save(MAPS / f"{name}.jpg", quality=88, optimize=True)
    print(name, im.size, "высота в map.json:", im.height // 2)


for name in sys.argv[1:] or ["haven", "nest", "heart"]:
    build(name)
