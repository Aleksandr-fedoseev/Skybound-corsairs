#!/usr/bin/env python3
"""Интерфейс боя: детали из листа Meshy (art/2d/ui/battle_kit.png, пурпурный фон) и карточки героев.

  python3 tools/sprites/battle_ui.py      # → crates/game/assets/ui/battle/
  python3 tools/sprites/battle_ui.py drake iva   # только карточки этих героев

Пурпур уходит в прозрачность по «пурпурности» пикселя (min(R,B) − G), из полупрозрачных краёв и
свечения пурпур вычитается — без розового ореола. Карточка героя — верх фигуры из первого кадра
стойки (art/2d/<герой>/frames/idle/0000.png).
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image

from heads import HEAD_X, head_top
from painted_frames import cutout

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "crates/game/assets/ui/battle"
# Детали в листе 1376×768: имя → (x0, y0, x1, y1)
PARTS = {
    "card_frame": (30, 36, 384, 496),
    "card_frame_ready": (420, 22, 808, 506),
    "ribbon": (806, 50, 1362, 306),
    "gauge": (26, 538, 706, 724),
    "gem": (732, 556, 906, 724),
    "nameplate": (926, 538, 1344, 724),
}
HEROES = ["borg", "ren", "kaya", "mei", "lira", "sora", "tess", "drake", "iva", "vik", "yuna", "zara", "taras"]
MAGENTA = np.array([255.0, 0.0, 255.0])


def unkey(rgb: np.ndarray) -> Image.Image:
    m = np.minimum(rgb[..., 0], rgb[..., 2]) - rgb[..., 1]
    a = np.clip(1 - (m - 40) / 170, 0, 1)
    fg = np.clip((rgb - (1 - a[..., None]) * MAGENTA) / np.maximum(a[..., None], 1e-3), 0, 255)
    im = Image.fromarray(np.dstack([fg, a * 255]).round().astype(np.uint8), "RGBA")
    return im.crop(im.getbbox())


def card(hero: str):
    design = ROOT / "art/2d" / hero / "design.png"   # парадный образ лучше боевой стойки
    src = ROOT / "art/2d" / hero / "frames/idle/0000.png"
    if design.exists():
        im = cutout(design)
    elif src.exists():
        im = Image.open(src).convert("RGBA")
    else:
        return
    box = im.getbbox()
    head = None
    if design.exists() and hero in HEAD_X:
        x = HEAD_X[hero] * im.width
        y = head_top(np.asarray(im)[..., 3], x)
        head = round(x) - box[0]
        box = (box[0], max(y - 12, 0), box[2], box[3])
    im = im.crop(box)
    # голова и грудь: верхние 42% роста, по ширине — вокруг центра головы
    h = int(im.height * 0.42)
    top = np.asarray(im.crop((0, 0, im.width, max(h // 3, 1))))[..., 3]
    xs = np.nonzero(top.max(axis=0) > 40)[0]
    cx = head if head is not None else int(xs.mean()) if len(xs) else im.width // 2
    w = int(h * 0.82)
    box = (cx - w // 2, 0, cx + w // 2, h)
    out = Image.new("RGBA", (w, h))
    out.alpha_composite(im.crop(box))
    out.resize((200, int(200 * h / w)), Image.LANCZOS).save(OUT / f"card_{hero}.png", optimize=True)
    print("card", hero)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    if sys.argv[1:]:
        for hero in sys.argv[1:]:
            card(hero)
        return
    sheet = np.asarray(Image.open(ROOT / "art/2d/ui/battle_kit.png").convert("RGB")).astype(np.float32)
    for name, (x0, y0, x1, y1) in PARTS.items():
        im = unkey(sheet[y0:y1, x0:x1])
        if name == "card_frame_ready":
            # свечение смешано с пурпуром — полупрозрачное перекрашиваем в тёплое золото
            px = np.asarray(im).astype(np.float32)
            soft = px[..., 3] < 200
            px[soft, :3] = [255, 214, 120]
            im = Image.fromarray(px.astype(np.uint8), "RGBA")
        im.save(OUT / f"{name}.png", optimize=True)
        print(name, im.size)
    for hero in HEROES:
        card(hero)


if __name__ == "__main__":
    main()
