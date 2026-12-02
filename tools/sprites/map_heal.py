#!/usr/bin/env python3
"""Лечение горизонтальных швов внутри фона главы карты (стыки, оставшиеся от сборки высокой карты).

Вокруг шва берётся окно 1080×1920 (9:16), полоса ±HOLE px по линии стирается, Gemini дорисовывает
только её (webctl gemini-image), и в фон вклеивается лишь эта полоса с мягкими краями — остальная
картинка не меняется. Исходник сохраняется в art/2d/map/heal/<фон>_orig.jpg.

    python3 tools/sprites/map_heal.py world 846 1991:30  # фон map/world.jpg; :30 — полоса уже (шов
                                                         # через остров: только соединить края)
    python3 tools/sprites/map_heal.py --find world city  # где похоже на шов (строки по убыванию)
"""
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
MAP = ROOT / "crates/game/assets/map"
WORK = ROOT / "art/2d/map/heal"
W, H = 1080, 1920
HOLE = 60  # px по обе стороны линии шва, которые дорисовывает Gemini
FEATHER = 30  # px мягкого края вклейки за пределами полосы
PROMPT = (
    "This painted 2D fantasy game map (anime illustration style) has one thin horizontal band of "
    "flat blurry color across its full width near the middle of the height. That band is a "
    "damaged area: repaint ONLY that band so the painting continues naturally through it, "
    "connecting the clouds, sky, water, rocks and islands above and below, with no visible line "
    "or edge. Do not change anything outside the band: same composition, same colors and style, "
    "same size and portrait 9:16 format. No text."
)


def find(name: str, window: int = 12, top: int = 6) -> list[tuple[float, int]]:
    """Строки, где цвет меняется в одну сторону сразу по всей ширине (признак шва сборки)."""
    a = np.asarray(Image.open(MAP / f"{name}.jpg").convert("RGB")).astype(float)
    a = a.reshape(a.shape[0], a.shape[1] // 8, 8, 3).mean(2)
    c = np.cumsum(np.vstack([np.zeros((1,) + a.shape[1:]), a]), 0)
    scores = []
    for r in range(window, a.shape[0] - window):
        d = (c[r + window] - c[r]) / window - (c[r] - c[r - window]) / window
        med = np.abs(np.median(d, 0))
        scores.append((float((med * med / (np.abs(d).mean(0) + 1e-3)).max()), r))
    out: list[tuple[float, int]] = []
    for v, r in sorted(scores, reverse=True):
        if all(abs(r - o[1]) > 40 for o in out):
            out.append((round(v, 1), r))
        if len(out) == top:
            break
    return out


def heal(name: str, row: int, hole: int = HOLE) -> None:
    src = MAP / f"{name}.jpg"
    img = Image.open(src).convert("RGB")
    orig = WORK / f"{name}_orig.jpg"
    if not orig.exists():
        img.save(orig, quality=95)
    a = np.asarray(img).astype(float)
    top = int(np.clip(row - H // 2, 0, a.shape[0] - H))
    win = a[top : top + H].copy()
    b = row - top
    t = np.linspace(0, 1, 2 * hole)[:, None, None]
    up, dn = win[b - hole - 4 : b - hole].mean((0, 1)), win[b + hole : b + hole + 4].mean((0, 1))
    win[b - hole : b + hole] = up * (1 - t) + dn * t
    holes, prompt, healed = (WORK / f"{name}_{row}_{hole}{s}" for s in ("_holes.png", ".txt", "_heal.png"))
    Image.fromarray(win.astype(np.uint8)).save(holes)
    prompt.write_text(PROMPT)
    if not healed.exists():
        subprocess.run(
            [str(ROOT / "target/release/webctl"), "gemini-image", str(healed), str(prompt), str(holes)],
            check=True,
        )
    fix = np.asarray(Image.open(healed).convert("RGB").resize((W, H), Image.LANCZOS)).astype(float)
    # Gemini иногда возвращает полосу недорисованной — тогда не вклеивать.
    if fix[b - hole // 2 : b + hole // 2].std(1).mean() < 6:
        healed.unlink()
        sys.exit(f"{name} {row}: Gemini не дорисовал полосу — повторить")
    # Вклеить полосу ±HOLE и мягкий край FEATHER за ней.
    rows = np.arange(H)
    dist = np.abs(rows - b) - hole
    w = np.clip(1 - dist / FEATHER, 0, 1)
    w = (w * w * (3 - 2 * w))[:, None, None]
    a[top : top + H] = a[top : top + H] * (1 - w) + fix * w
    Image.fromarray(a.clip(0, 255).astype(np.uint8)).save(src, quality=92)
    print(f"{src.relative_to(ROOT)}: шов {row} вылечен")


if __name__ == "__main__":
    WORK.mkdir(parents=True, exist_ok=True)
    if sys.argv[1] == "--find":
        for name in sys.argv[2:]:
            print(name, find(name))
    else:
        # Лечение всегда с исходника: повторный запуск не накладывает полосы дважды.
        orig = WORK / f"{sys.argv[1]}_orig.jpg"
        if orig.exists():
            Image.open(orig).save(MAP / f"{sys.argv[1]}.jpg", quality=92)
        for spec in sys.argv[2:]:
            row, _, hole = spec.partition(":")
            heal(sys.argv[1], int(row), int(hole or HOLE))
