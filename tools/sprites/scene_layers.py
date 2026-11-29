#!/usr/bin/env python3
"""Слои фона сцены боя для движения: небо, корабли (качаются с бойцами), передние перила.

  python3 tools/sprites/scene_layers.py 1-1

Берёт рисунок art/2d/bg/scene/<этап>.png и из art/2d/bg/scene/layers/<этап>/ ответы Gemini
(webctl gemini-image с этим рисунком): sky.png — то же небо без кораблей; ships.png и ours.png —
корабли (с перилами) на пурпурном. Пиксели слоёв — из самого рисунка, Gemini даёт только маски.
Пишет crates/game/assets/battle/scene/<этап>/{sky.jpg,ships.png,front.png}.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
# Верх передних перил на этапе (кадр 540×960): ниже линии — передний план.
_RAIL_11 = [(0, 742), (100, 752), (200, 772), (300, 795), (370, 825), (420, 865), (480, 925), (540, 960)]
FRONT_LINE = {"1-1": _RAIL_11, "1-2": _RAIL_11}  # 1-2 — правка 1-1: корабль и перила те же


# Низ вражеского корабля (доля высоты): ниже Gemini оставляет в его маске небо с облаками,
# и оно качалось вместе с кораблями. Там только наш корабль и перила (ours.png).
ENEMY_BOTTOM = 0.70
PAD = 0.03  # → grow 1.06 у слоёв ships и front в battlefield.json


def not_magenta(path: Path) -> np.ndarray:
    a = np.asarray(Image.open(path).convert("RGB")).astype(np.int16)
    return ~((a[..., 0] > 180) & (a[..., 1] < 90) & (a[..., 2] > 180))


def main():
    stage = sys.argv[1] if len(sys.argv) > 1 else "1-1"
    src = ROOT / "art/2d/bg/scene" / f"{stage}.png"
    gem = ROOT / "art/2d/bg/scene/layers" / stage
    out = ROOT / "crates/game/assets/battle/scene" / stage
    out.mkdir(parents=True, exist_ok=True)
    pic = Image.open(src).convert("RGB")
    w, h = pic.size
    k = w / 540
    enemy = not_magenta(gem / "ships.png")
    enemy[round(h * ENEMY_BOTTOM):] = False
    ships = enemy | not_magenta(gem / "ours.png")
    pts = FRONT_LINE[stage]
    line = np.interp(np.arange(w) / k, [p[0] for p in pts], [p[1] for p in pts]) * k - 8 * k
    front = ships & (np.arange(h)[:, None] > line[None, :])
    ships &= ~front
    for mask, name in [(ships, "ships.png"), (front, "front.png")]:
        alpha = np.asarray(Image.fromarray((mask * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(1.2))).copy()
        # Размытие гасит прозрачность у края кадра — там при качке просвечивало небо.
        e = 6
        alpha[-e:] = np.maximum(alpha[-e:], (mask[-e:] * 255).astype(np.uint8))
        alpha[:, :e] = np.maximum(alpha[:, :e], (mask[:, :e] * 255).astype(np.uint8))
        alpha[:, -e:] = np.maximum(alpha[:, -e:], (mask[:, -e:] * 255).astype(np.uint8))
        alpha = Image.fromarray(alpha)
        im = pic.copy()
        im.putalpha(alpha)
        im = im.resize((1080, 1920), Image.LANCZOS)
        # Запас по краям (PAD с каждой стороны) — продолжение крайних пикселей: при качке край
        # слоя не уходит в кадр. В игре слой растянут на 1 + 2·PAD (grow) — масштаб тот же.
        px = np.asarray(im)
        py_, px_ = round(1920 * PAD), round(1080 * PAD)
        px = np.pad(px, ((py_, py_), (px_, px_), (0, 0)), mode="edge")
        Image.fromarray(px, "RGBA").save(out / name, optimize=True)
    Image.open(gem / "sky.png").convert("RGB").resize((1080, 1920), Image.LANCZOS).save(out / "sky.jpg", quality=90)
    print(f"{out.relative_to(ROOT)}: sky.jpg, ships.png, front.png")


if __name__ == "__main__":
    main()
