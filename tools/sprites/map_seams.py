#!/usr/bin/env python3
"""Швы между главами карты: середина картинки-перехода Gemini с прозрачными краями.

Заготовка (art/2d/map/seams/sNN_in.png, 1080×1920): сверху — низ следующей главы (K px),
снизу — верх текущей (K px), посередине — пустая полоса; Gemini её дорисовывает (sNN_out.png).
Отсюда берётся полоса + OVERLAP px с каждой стороны, края плавно уходят в прозрачность:
в игре шов лежит поверх глав и прячет стык. Gemini оставляет резкую границу там, где его дорисовка
встречает край главы: обе размываются, а более резкую в игре прикрывает полоса облаков — какую,
скрипт пишет в data/map.json (`clouds`: "upper" — у низа верхней главы, "lower" — у верха нижней).

    python3 tools/sprites/map_seams.py --make-in      # заготовки sNN_in.png для Gemini из фонов глав
    python3 tools/sprites/map_seams.py --make-holes   # sNN_holes.png: стыки стёрты узкими полосами
    python3 tools/sprites/map_seams.py                # → crates/game/assets/map/seam_NN.png

Стыки лечатся второй просьбой к Gemini: в sNN_holes.png полосы ±HOLE px по линиям стыков стёрты,
Gemini дорисовывает только их (sNN_heal.png) — облака и скалы сходятся без линии. Осталась линия —
полосы по ней и ещё раз (sNN_heal2.png). Берётся самое свежее: heal2, heal, out.
"""
import json
import re
import sys
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
K = 640  # px главы сверху и снизу в заготовке
OVERLAP = 160  # px на главу, где шов растворяется
# Размытие границы: (px по обе стороны, радиус) — под облаками и на открытом крае.
# Вылеченный стык почти не размывается: сильное размытие тянет деревья и скалы в полосы.
UNDER_CLOUDS = (70, 28)
OPEN = (24, 8)
HOLE = 70  # px по обе стороны линии стыка, которые стираются для лечения
W, H = 1080, 1920


def soften(a: np.ndarray, b: int, mix: int, blur: int) -> None:
    """Около резкой границы в строке b картинка размывается по вертикали — сильнее всего на ней."""
    MIX, BLUR = mix, blur
    lo, hi = b - MIX - BLUR, b + MIX + BLUR
    strip = a[lo:hi]
    kernel = np.ones(2 * BLUR + 1, np.float32) / (2 * BLUR + 1)
    blurred = np.apply_along_axis(lambda c: np.convolve(c, kernel, mode="same"), 0, strip)
    rows = np.arange(lo, hi)
    w = np.clip(1 - np.abs(rows - b) / MIX, 0, 1)
    w = (w * w * (3 - 2 * w))[:, None, None]
    keep = (np.abs(rows - b) < MIX)[:, None, None]
    a[lo:hi] = np.where(keep, strip * (1 - w) + blurred * w, strip)


MAP = ROOT / "crates/game/assets"
CHAPTERS = [c["background"] for c in json.loads((ROOT / "data/map.json").read_text())["chapters"]]
SEAMS = [f"s{i + 1}{i + 2}" for i in range(len(CHAPTERS) - 1)]


def sharpness(a: np.ndarray, b: int) -> tuple[float, int]:
    """Самая резкая строка около стыка b (после лечения граница может сместиться к краю
    дорисованной полосы): во сколько раз скачок через неё больше обычной разницы строк рядом."""
    def at(r: int) -> float:
        jump = np.abs(a[r + 2] - a[r - 3]).mean()
        near = [np.abs(a[q + 5] - a[q]).mean() for q in [*range(r - 60, r - 10, 5), *range(r + 10, r + 60, 5)]]
        return jump / np.mean(near)

    return max((at(r), r) for r in range(b - HOLE - 10, b + HOLE + 11, 2))


def make_in(lower: str, upper: str, out: Path) -> None:
    """Заготовка: сверху низ верхней главы, снизу верх нижней, середина — градиент между ними."""
    lo = Image.open(MAP / lower).convert("RGB")
    lo = lo.resize((W, lo.height * W // lo.width))
    up = Image.open(MAP / upper).convert("RGB")
    up = up.resize((W, up.height * W // up.width))
    top = np.asarray(up.crop((0, up.height - K, W, up.height))).astype(float)
    bot = np.asarray(lo.crop((0, 0, W, K))).astype(float)
    gap = H - 2 * K
    t = np.linspace(0, 1, gap)[:, None, None]
    mid = np.broadcast_to(top[-8:].mean((0, 1)) * (1 - t) + bot[:8].mean((0, 1)) * t, (gap, W, 3))
    Image.fromarray(np.concatenate([top, mid, bot]).clip(0, 255).astype(np.uint8)).save(out)
    print(out.relative_to(ROOT))


def make_holes(src: Path, out: Path) -> None:
    a = np.asarray(Image.open(src).convert("RGB").resize((W, H), Image.LANCZOS)).astype(float)
    t = np.linspace(0, 1, 2 * HOLE)[:, None, None]
    for b in (K, H - K):
        top, bot = a[b - HOLE - 4 : b - HOLE].mean((0, 1)), a[b + HOLE : b + HOLE + 4].mean((0, 1))
        a[b - HOLE : b + HOLE] = top * (1 - t) + bot * t
    Image.fromarray(a.clip(0, 255).astype(np.uint8)).save(out)
    print(out.relative_to(ROOT))


if "--make-holes" in sys.argv:
    for name in SEAMS:
        src = ROOT / f"art/2d/map/seams/{name}_out.png"
        out = ROOT / f"art/2d/map/seams/{name}_holes.png"
        if src.exists() and not out.exists():
            make_holes(src, out)
    sys.exit()

if "--make-in" in sys.argv:
    for i, name in enumerate(SEAMS):
        out = ROOT / f"art/2d/map/seams/{name}_in.png"
        if not out.exists():
            make_in(CHAPTERS[i], CHAPTERS[i + 1], out)
    sys.exit()

sides = {}
for name in SEAMS:
    if not (ROOT / f"art/2d/map/seams/{name}_out.png").exists():
        continue
    # Самое свежее лечение: повторное (heal2 — полосы по оставшимся линиям), первое, без лечения.
    tries = [ROOT / f"art/2d/map/seams/{name}_{k}.png" for k in ("heal2", "heal", "out")]
    source = next(p for p in tries if p.exists())
    out = Image.open(source).convert("RGB").resize((W, H), Image.LANCZOS)
    a = np.asarray(out).astype(np.float32).copy()
    raw = a.copy()
    (up_k, up_row), (lo_k, lo_row) = sharpness(raw, K), sharpness(raw, H - K)
    upper = up_k >= lo_k
    sides[name] = "upper" if upper else "lower"
    print(name, "резкость стыков: верх %.1f, низ %.1f" % (up_k, lo_k))
    soften(a, up_row, *(UNDER_CLOUDS if upper else OPEN))
    soften(a, lo_row, *(OPEN if upper else UNDER_CLOUDS))
    band = a[K - OVERLAP : H - K + OVERLAP]
    # Переход в главу кончается до вылеченной полосы: Gemini перерисовал около неё и край главы,
    # и смесь двух версий острова там двоится.
    alpha = np.ones(band.shape[0], np.float32)
    fade = OVERLAP - HOLE - 10
    ramp = np.linspace(0.0, 1.0, fade)
    ramp = ramp * ramp * (3 - 2 * ramp)  # мягкий вход
    alpha[:fade] = ramp
    alpha[-fade:] = ramp[::-1]
    rgba = np.dstack([band, np.broadcast_to(alpha[:, None] * 255, band.shape[:2])])
    dst = ROOT / f"crates/game/assets/map/seam_{name[1:]}.png"
    Image.fromarray(rgba.clip(0, 255).astype(np.uint8), "RGBA").save(dst, optimize=True)
    # Насколько Gemini сохранил края заготовки (средняя разница, 0–255).
    src = np.asarray(Image.open(ROOT / f"art/2d/map/seams/{name}_in.png").convert("RGB")).astype(np.float32)
    drift = np.abs(src[:K] - raw[:K]).mean(), np.abs(src[-K:] - raw[-K:]).mean()
    print(dst.relative_to(ROOT), band.shape[1], "×", band.shape[0], "разница краёв %.1f / %.1f" % drift, "облака:", sides[name])

# Какой край шва прикрыть облаками — в data/map.json.
text = (ROOT / "data/map.json").read_text()
for name, side in sides.items():
    text = re.sub(
        rf'(\{{ "image": "map/seam_{name[1:]}.png", [^}}]*?)(, "clouds": "\w+")? \}}',
        rf'\1, "clouds": "{side}" }}',
        text,
    )
(ROOT / "data/map.json").write_text(text)
