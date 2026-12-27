#!/usr/bin/env python3
"""Картинки эффектов Мэй: лист, клуб едкого пара (белый, красится в игре), летящая склянка.

  python3 tools/sprites/healing_fx.py  → crates/game/assets/fx/vfx/{leaf,mist,flask}.png
"""
import math
import random
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "crates/game/assets/fx/vfx"
K = 4  # рисуем вчетверо крупнее и уменьшаем


def leaf():
    w, h = 96 * K, 48 * K
    im = Image.new("RGBA", (w, h))
    d = ImageDraw.Draw(im)
    edge = lambda side, fat: [(w * (0.06 + 0.86 * t), h / 2 + side * h * fat * math.sin(math.pi * t ** 0.8) - h * 0.10 * math.sin(math.pi * t)) for t in (i / 40 for i in range(41))]
    d.polygon(edge(-1, 0.42) + edge(1, 0.42)[::-1], fill=(24, 92, 70, 255))
    d.polygon(edge(-1, 0.35) + edge(1, 0.35)[::-1], fill=(74, 196, 118, 255))
    d.polygon(edge(-1, 0.35) + edge(0, 0)[::-1], fill=(150, 236, 150, 255))
    d.line(edge(0, 0), fill=(24, 110, 78, 255), width=2 * K)
    im.resize((96, 48), Image.Resampling.LANCZOS).save(OUT / "leaf.png")


def mist():
    n = 192 * K // 2
    rnd = random.Random(7)
    puffs = [(0.5, 0.52, 0.27)] + [(0.5 + 0.25 * math.cos(a), 0.52 + 0.20 * math.sin(a), 0.13 + 0.06 * rnd.random()) for a in (i * math.tau / 9 for i in range(9))]
    body, light = Image.new("L", (n, n)), Image.new("L", (n, n))
    for x, y, r in puffs:
        ImageDraw.Draw(body).ellipse([(x - r) * n, (y - r) * n, (x + r) * n, (y + r) * n], fill=255)
    for x, y, r in puffs:
        ImageDraw.Draw(light).ellipse([(x - r * 0.8) * n, (y - r * 0.95) * n, (x + r * 0.7) * n, (y + r * 0.45) * n], fill=255)
    body, light = body.filter(ImageFilter.GaussianBlur(n * 0.022)), light.filter(ImageFilter.GaussianBlur(n * 0.03))
    tone = light.point(lambda v: 165 + v * 90 // 255)
    im = Image.merge("RGBA", (tone, tone, tone, body.point(lambda v: v * 215 // 255)))
    im.resize((192, 192), Image.Resampling.LANCZOS).save(OUT / "mist.png")


def flask():
    im = Image.open(ROOT / "art/2d/mei/puppet/flask.png")
    im = im.crop(im.getbbox())
    im.thumbnail((160, 160), Image.Resampling.LANCZOS)
    im.save(OUT / "flask.png")
    print("flask", im.size)


leaf(), mist(), flask()
