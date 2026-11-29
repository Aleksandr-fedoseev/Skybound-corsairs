#!/usr/bin/env python3
"""Детали интерфейса боя «Небесный эфир» и герб: листы Gemini на зелёном → прозрачные PNG.

  python3 tools/sprites/aether_ui.py

Берёт art/2d/ui/concepts/aether_parts.png и emblem_green.png. Детали на листе разделены пустыми
полосами: сначала ряды, в ряду — детали слева направо (порядок — PARTS). Пишет
crates/game/assets/ui/battle/aether/*.png, ui/emblem.png и иконку crates/game/icon/app_icon.png.
"""
from pathlib import Path

import numpy as np
from PIL import Image

from video_frames import key

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "art/2d/ui/concepts"
OUT = ROOT / "crates/game/assets/ui/battle/aether"
# Ряды листа слева направо. Кристаллы — без снятия зелёного отсвета (зелёный кристал ветра).
PARTS = [
    ["frame", "frame_ready"],
    ["crystal_powder", "crystal_mist", "crystal_wind", "crystal_steel", "crystal_lightning"],
    ["hp_bar", "orb"],
    ["gauge"],
    ["button", "button2", "button3", "energy_bar"],
]
# Золотая рамка с листа залита светом внутри — готовую ульту игра красит обычную рамку в золото.
KEEP = {"frame", "hp_bar", "orb", "gauge", "button", "energy_bar"}
# Зелёный кристалл ветра уходит вместе с зелёным фоном — его делаем из синего (туман).
CRYSTALS = {"crystal_powder", "crystal_mist", "crystal_steel", "crystal_lightning"}
WIND_HUE_SHIFT = -70  # градусов: синий → зелёный
GOLD_HUE_SHIFT = -140  # голубое стекло кнопки → золотое (кнопка включена)
MAX_SIDE = 512  # детали крупнее на экран не попадут


def runs(mask: np.ndarray, gap: int) -> list[tuple[int, int]]:
    """Отрезки True в 1D, слитые через промежутки короче gap."""
    out = []
    idx = np.nonzero(mask)[0]
    if len(idx) == 0:
        return out
    start = prev = idx[0]
    for i in idx[1:]:
        if i - prev > gap:
            out.append((start, prev + 1))
            start = i
        prev = i
    out.append((start, prev + 1))
    return out


def save(im: Image.Image, path: Path):
    if max(im.size) > MAX_SIDE:
        k = MAX_SIDE / max(im.size)
        im = im.resize((round(im.width * k), round(im.height * k)), Image.LANCZOS)
    path.parent.mkdir(parents=True, exist_ok=True)
    im.save(path, optimize=True)
    print(f"{path.relative_to(ROOT)} {im.size[0]}×{im.size[1]}")


def parts():
    rgb = np.asarray(Image.open(SRC / "aether_parts.png").convert("RGB"))
    clean = key(rgb, "green", despill_all=True)
    raw = key(rgb, "green", despill_all=False)
    solid = clean[..., 3] > 40
    rows = [r for r in runs(solid.any(axis=1), 12) if r[1] - r[0] > 20]
    if len(rows) != len(PARTS):
        raise SystemExit(f"рядов {len(rows)}, ожидалось {len(PARTS)}")
    for (y0, y1), names in zip(rows, PARTS):
        cols = [c for c in runs(solid[y0:y1].any(axis=0), 12) if c[1] - c[0] > 20]
        if len(cols) != len(names):
            raise SystemExit(f"ряд {names}: деталей {len(cols)}")
        for (x0, x1), name in zip(cols, names):
            if name not in KEEP and name not in CRYSTALS:
                continue
            src = raw if name.startswith("crystal") else clean
            im = Image.fromarray(src[y0:y1, x0:x1], "RGBA")
            save(im.crop(im.getbbox()), OUT / f"{name}.png")
    wind()
    hue(OUT / "button.png", GOLD_HUE_SHIFT, OUT / "button_on.png")


def hue(src: Path, shift: int, out: Path):
    im = Image.open(src)
    hsv = np.asarray(im.convert("RGB").convert("HSV")).astype(np.int16)
    hsv[..., 0] = (hsv[..., 0] + round(shift * 256 / 360)) % 256
    rgb = Image.fromarray(hsv.astype(np.uint8), "HSV").convert("RGB")
    rgb.putalpha(im.getchannel("A"))
    save(rgb, out)


def wind():
    im = Image.open(OUT / "crystal_mist.png")
    hsv = np.asarray(im.convert("RGB").convert("HSV")).astype(np.int16)
    hsv[..., 0] = (hsv[..., 0] + round(WIND_HUE_SHIFT * 256 / 360)) % 256
    rgb = Image.fromarray(hsv.astype(np.uint8), "HSV").convert("RGB")
    rgb.putalpha(im.getchannel("A"))
    save(rgb, OUT / "crystal_wind.png")


def emblem():
    rgb = np.asarray(Image.open(SRC / "emblem_green.png").convert("RGB"))
    im = Image.fromarray(key(rgb, "green", despill_all=True), "RGBA")
    im = im.crop(im.getbbox())
    save(im, ROOT / "crates/game/assets/ui/emblem.png")
    # Иконка: герб на небесной подложке со скруглёнными углами (магазины скругляют сами — квадрат).
    n = 1024
    t = np.linspace(0, 1, n)[:, None]
    top, bottom = np.array([86, 160, 222]), np.array([22, 44, 92])
    bg = (top * (1 - t) + bottom * t)[:, None, :].repeat(n, axis=1)
    yy, xx = np.mgrid[0:n, 0:n]
    glow = np.clip(1 - np.hypot(xx - n / 2, yy - n * 0.45) / (n * 0.55), 0, 1)[..., None]
    bg = np.clip(bg + glow * np.array([90, 80, 40]), 0, 255).astype(np.uint8)
    icon = Image.fromarray(bg, "RGB").convert("RGBA")
    k = n * 0.86 / max(im.size)
    e = im.resize((round(im.width * k), round(im.height * k)), Image.LANCZOS)
    icon.alpha_composite(e, ((n - e.width) // 2, (n - e.height) // 2))
    out = ROOT / "crates/game/icon/app_icon.png"
    out.parent.mkdir(parents=True, exist_ok=True)
    icon.convert("RGB").save(out, optimize=True)
    print(f"{out.relative_to(ROOT)} {n}×{n}")


if __name__ == "__main__":
    parts()
    emblem()
