#!/usr/bin/env python3
"""Сцены боя глав 2–6: своё небо (Gemini) и корабли сцен 1-1 и 1-2 в новой окраске и свете.

    GEMINI_RATIO=9:16 target/release/webctl gemini-image art/2d/bg/scene/sky_4.png art/2d/bg/scene/sky_4.txt
    python3 tools/sprites/scene_variants.py [сцена …]

Геометрия палуб прежняя — места бойцов в data/battlefield.json те же. Вражеский корабль — то, что есть
в слое кораблей 1-1 и чего нет в 1-2. Пишет crates/game/assets/battle/scene/<сцена>/{sky.jpg,ships.png,front.png}.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
SCENE = ROOT / "crates/game/assets/battle/scene"
SKY = ROOT / "art/2d/bg/scene"
# сцена: (небо, увеличение неба от нижнего края, корабли из сцены, окраска врага, свет)
SCENES = {
    "city": ("sky_2", 1.05, None, None, None),          # днём корабли и перила — прямо из 1-1
    "city_dusk": ("sky_2n", 1.05, "1-1", None, "dusk"),
    "city_storm": (None, 1.0, "1-2", None, "dusk_wet"),  # небо — из city_dusk
    "under": ("sky_3", 1.0, "1-2", None, "deep"),
    "under_wreck": (None, 1.0, "1-1", "rust", "deep_day"),   # небо — из under
    "under_navy": (None, 1.0, "1-1", None, "deep_day"),      # небо — из under, перила — из under_wreck
    "kraken": ("sky_3b", 1.0, "1-2", None, "deep"),
    "haven_clan": ("sky_4", 1.1, "1-1", "clan", "sunset"),
    "haven_navy": (None, 1.0, "1-1", None, "sunset"),   # небо и перила — из haven_clan
    "nest": ("sky_5", 1.0, "1-2", None, "storm"),
    "heart": ("sky_6", 1.0, "1-2", None, "heart"),
    "heart_fleet": ("sky_6", 1.0, "1-1", "vale", "heart_day"),
}
# Какие слои писать, если не оба: остальное берётся из соседней сцены (data/battlefield.json).
LAYERS = {"city": (), "under_navy": ("ships",), "haven_navy": ("ships",)}
# Окраска вражеского корабля: (тень, свет) для белого корпуса, синих полос, палубы.
PAINT = {
    "rust": {"hull": ((34, 26, 24), (150, 96, 66)), "navy": ((16, 44, 42), (70, 138, 122)), "deck": ((44, 40, 36), (186, 162, 130))},
    "clan": {"hull": ((46, 22, 18), (150, 84, 58)), "navy": ((60, 10, 12), (186, 44, 34)), "deck": ((40, 24, 18), (168, 112, 74))},
    "vale": {"hull": ((14, 14, 22), (74, 72, 88)), "navy": ((40, 10, 20), (128, 34, 46)), "deck": ((30, 18, 18), (138, 88, 66))},
}
# Верх дальнего борта нашего корабля в слое 1-1 (px).
OUR_RAIL = [(0, 840), (237, 846), (412, 874), (482, 930), (512, 972), (642, 1056), (732, 1101),
            (757, 1086), (822, 1114), (870, 1166), (905, 1207), (920, 1272), (930, 1380)]
# Трап с крючьями — некрашеное дерево.
GANGWAY = [(560, 1030), (632, 1070), (672, 1050), (772, 905), (692, 888)]
# Свет сцены: множитель, добавка в тенях, насыщенность.
LIGHT = {
    "dusk": ((0.72, 0.68, 0.94), (10, 6, 24), 0.9),
    "dusk_wet": ((1.06, 1.0, 1.1), (8, 2, 10), 1.05),
    "deep": ((0.80, 1.14, 1.0), (0, 8, 6), 0.95),
    "deep_day": ((0.70, 0.88, 0.98), (4, 22, 30), 0.72),
    "sunset": ((1.06, 0.88, 0.76), (16, 4, 14), 1.0),
    "storm": ((1.04, 0.94, 1.12), (6, 0, 12), 1.1),
    "heart": ((0.86, 1.12, 1.06), (0, 8, 10), 0.95),
    "heart_day": ((0.74, 0.78, 0.88), (4, 10, 26), 0.85),
}


def soft(mask, r=1.2):
    return np.asarray(Image.fromarray((mask * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(r))) / 255.0


def enemy_mask():
    px = np.asarray(Image.open(SCENE / "1-1/ships.png").convert("RGBA")).astype(float)
    a = px[..., 3] > 40
    b = np.asarray(Image.open(SCENE / "1-2/ships.png").convert("RGBA"))[..., 3] > 40
    m = Image.fromarray(((a & ~b) * 255).astype(np.uint8))
    m = np.asarray(m.filter(ImageFilter.MinFilter(5)).filter(ImageFilter.MaxFilter(7))) > 0
    # За перилами нашего корабля (в 1-2 они выше) виден белый и синий борт врага: наш — только дерево и зелень.
    near = np.asarray(Image.fromarray((m * 255).astype(np.uint8)).resize((143, 255)).filter(ImageFilter.MaxFilter(15)).resize(m.shape[::-1])) > 0
    yy, xx = np.mgrid[0 : m.shape[0], 0 : m.shape[1]]
    beside = (xx > 340) & (yy > 780) & (yy < 1380)
    cold = px[..., 2] > px[..., 0] - 12
    m |= a & b & near & beside & cold
    # Ниже дальнего борта нашего корабля врага нет.
    line = np.interp(np.arange(m.shape[1]), *zip(*OUR_RAIL), right=m.shape[0])
    plank = Image.new("L", m.shape[::-1])
    ImageDraw.Draw(plank).polygon(GANGWAY, fill=255)
    return m & (yy < line[None, :] - 3) & (np.asarray(plank) == 0)


def repaint(rgb, enemy, paint):
    lum = rgb @ np.array([0.3, 0.59, 0.11]) / 255
    # Что где — по чуть размытому рисунку: без крапа на границе порогов.
    blur = Image.fromarray(rgb.round().astype(np.uint8)).filter(ImageFilter.MedianFilter(7))
    flat = np.asarray(blur.filter(ImageFilter.GaussianBlur(2))).astype(float)
    hi, lo = flat.max(2), flat.min(2)
    sat = (hi - lo) / np.maximum(hi, 1)
    r, b, tone = flat[..., 0], flat[..., 2], flat @ np.array([0.3, 0.59, 0.11]) / 255
    navy = enemy & (b > r - 2) & (tone < 0.39)
    hull = enemy & ~navy & ((sat < 0.36) | (b > r - 4)) & (tone > 0.22)
    deck = enemy & ~navy & ~hull & (sat > 0.3) & (lum < 0.72)
    for mask, key, span in ((hull, "hull", (0.25, 0.88)), (navy, "navy", (0.08, 0.42)), (deck, "deck", (0.1, 0.66))):
        t = np.clip((lum - span[0]) / (span[1] - span[0]), 0, 1)[..., None]
        dark, light = (np.array(c, float) for c in paint[key])
        w = soft(mask)[..., None] * enemy[..., None]
        rgb = rgb * (1 - w) + (dark + (light - dark) * t) * w
    return rgb


def lit(rgb, light):
    mul, add, sat = LIGHT[light]
    lum = (rgb @ np.array([0.3, 0.59, 0.11]))[..., None]
    out = (lum + (rgb - lum) * sat) * np.array(mul) + np.array(add) * (1 - lum / 255)
    # Фонари и окна остаются тёплыми.
    lamp = np.clip((rgb[..., 0] - rgb[..., 2] - 90) / 60, 0, 1) * np.clip((rgb[..., 0] - 190) / 40, 0, 1)
    if light in ("storm", "heart", "dusk_wet", "deep"):
        out = out * (1 - lamp[..., None]) + rgb * lamp[..., None]
    return out.clip(0, 255)


def main():
    enemy = enemy_mask()
    for name in sys.argv[1:] or SCENES:
        sky, zoom, base, paint, light = SCENES[name]
        out = SCENE / name
        out.mkdir(exist_ok=True)
        if sky:
            im = Image.open(SKY / f"{sky}.png").convert("RGB")
            w, h = im.width / zoom, im.height / zoom
            x = (im.width - w) / 2
            im.resize((1080, 1920), Image.LANCZOS, box=(x, im.height - h, x + w, im.height)).save(out / "sky.jpg", quality=90)
        for layer in LAYERS.get(name, ("ships", "front")):
            px = np.asarray(Image.open(SCENE / base / f"{layer}.png").convert("RGBA")).astype(float)
            rgb = px[..., :3]
            if layer == "ships" and paint:
                rgb = repaint(rgb, enemy, PAINT[paint])
            res = np.dstack([lit(rgb, light), px[..., 3]]).round().astype(np.uint8)
            Image.fromarray(res, "RGBA").save(out / f"{layer}.png", optimize=True)
        print(out.relative_to(ROOT))


if __name__ == "__main__":
    main()
