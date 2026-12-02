#!/usr/bin/env python3
"""Медальоны и ленты карты из деталей «Небесного эфира» (ui/battle/aether).

  python3 tools/sprites/map_ui.py   # → crates/game/assets/map/*.png

node_next — золотое стекло (следующий этап), node_done — зелёное (пройден), node_open — голубое
(конвой), node_locked — серое; node_boss(_locked) — крылатое кольцо с тёмно-красным стеклом;
banner — крылатая полоса под заголовок; to_next — сфера с шевроном вверх.
"""
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "crates/game/assets/ui/battle/aether"
OUT = ROOT / "crates/game/assets/map"


def load(name: str) -> Image.Image:
    return Image.open(SRC / f"{name}.png").convert("RGBA")


def hue_shift(img: Image.Image, degrees: float, sat: float = 1.0) -> Image.Image:
    rgb = img.convert("RGB").convert("HSV")
    h, s, v = [np.asarray(c).astype(np.float32) for c in rgb.split()]
    h = (h + degrees / 360 * 255) % 255
    s = np.clip(s * sat, 0, 255)
    hsv = Image.merge("HSV", [Image.fromarray(c.astype(np.uint8)) for c in (h, s, v)])
    out = hsv.convert("RGB").convert("RGBA")
    out.putalpha(img.getchannel("A"))
    return out


def grey(img: Image.Image, dark: float) -> Image.Image:
    a = np.asarray(img).astype(np.float32)
    lum = a[..., :3] @ np.array([0.3, 0.59, 0.11], np.float32)
    a[..., :3] = (lum * dark)[..., None] * np.array([0.92, 0.95, 1.0], np.float32)
    return Image.fromarray(a.clip(0, 255).astype(np.uint8), "RGBA")


def boss(glass: tuple[int, int, int]) -> Image.Image:
    frame = load("frame")
    a = np.asarray(frame.getchannel("A"))
    w, h = frame.size
    # Внутренний край кольца: по средней вертикали от центра вверх и вниз до непрозрачного.
    cx = w // 2
    col = a[:, cx] > 128
    rows = np.nonzero(col)[0]
    # Кольцо: верх (под кристаллом) и низ; середина между ними — центр стекла.
    gaps = np.nonzero(~col[rows[0] : rows[-1]])[0] + rows[0]
    top, bottom = gaps[0], gaps[-1]
    cy, r = (top + bottom) / 2, (bottom - top) / 2 + 6
    disc = Image.new("RGBA", frame.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(disc)
    for k in range(int(r), 0, -1):
        t = k / r
        c = tuple(int(g * (0.55 + 0.45 * t)) for g in glass)
        d.ellipse([cx - k, cy - k, cx + k, cy + k], fill=c + (235,))
    # Блик сверху слева, как у стеклянных кнопок.
    hl = Image.new("RGBA", frame.size, (0, 0, 0, 0))
    ImageDraw.Draw(hl).ellipse([cx - r * 0.6, cy - r * 0.8, cx + r * 0.1, cy - r * 0.35], fill=(255, 255, 255, 70))
    disc.alpha_composite(hl.filter(ImageFilter.GaussianBlur(6)))
    disc.alpha_composite(frame)
    return disc


def chevron(orb: Image.Image) -> Image.Image:
    out = orb.copy()
    w, h = out.size
    cx, cy, s = w / 2, h / 2 + 4, h * 0.2
    shadow = Image.new("RGBA", out.size, (0, 0, 0, 0))
    pts = [(cx - s, cy + s * 0.45), (cx, cy - s * 0.55), (cx + s, cy + s * 0.45)]
    ImageDraw.Draw(shadow).line(pts, fill=(10, 40, 70, 200), width=int(s * 0.55), joint="curve")
    out.alpha_composite(shadow.filter(ImageFilter.GaussianBlur(3)))
    ImageDraw.Draw(out).line(pts, fill=(255, 255, 255, 255), width=int(s * 0.38), joint="curve")
    return out


def save(img: Image.Image, name: str) -> None:
    img.save(OUT / f"{name}.png", optimize=True)
    print(f"map/{name}.png", img.size)


button, gold = load("button"), load("button_on")
save(gold, "node_next")
save(button, "node_open")
save(hue_shift(button, -45, 1.1), "node_done")
save(grey(button, 0.62), "node_locked")
boss_img = boss((150, 28, 30))
save(boss_img, "node_boss")
save(grey(boss_img, 0.95), "node_boss_locked")
save(load("gauge"), "banner")
save(chevron(load("orb")), "to_next")

# «Ласточка» на карте: рисунок Gemini по концепту в три четверти (art/2d/map/ship/ship_green.png).
import sys  # noqa: E402

sys.path.insert(0, str(Path(__file__).parent))
from video_frames import key  # noqa: E402

ship_src = ROOT / "art/2d/map/ship/ship_green.png"
if ship_src.exists():
    rgba = Image.fromarray(key(np.asarray(Image.open(ship_src).convert("RGB")), "green").astype(np.uint8), "RGBA")
    rgba = rgba.crop(rgba.getchannel("A").point(lambda v: 255 if v > 24 else 0).getbbox())
    rgba.thumbnail((360, 360), Image.LANCZOS)
    save(rgba, "ship")
