#!/usr/bin/env python3
"""Лист поз одного героя (белый фон, рисунки рядами) → отдельные рисунки для keypose.py.

  python3 tools/sprites/pose_sheet.py drake attack skill ult / idle hit death victory

Берёт art/2d/<герой>/poses.png и пишет art/2d/<герой>/<поза>.png на одинаковых белых холстах: масштаб
общий, ноги посередине — боец в игре не прыгает вбок при смене позы. Позы перечислены слева направо,
ряды через «/», «-» — лишний рисунок. Рисунок — связное пятно; искры, дым и брошенное оружие отходят к ближайшему.
Нужны Pillow и numpy.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
STEP = 4          # пятна ищем на уменьшенном листе
FADE = 110
MARGIN = 0.07     # поля холста: keypose.py гасит края


def blobs(mask):
    left = set(map(tuple, np.argwhere(mask).tolist()))
    out = []
    while left:
        stack = [left.pop()]
        pts = []
        while stack:
            y, x = stack.pop()
            pts.append((y, x))
            for n in ((y + 1, x), (y - 1, x), (y, x + 1), (y, x - 1)):
                if n in left:
                    left.remove(n)
                    stack.append(n)
        if len(pts) > 3:
            out.append(np.array(pts))
    return sorted(out, key=len, reverse=True)


def distance(a, b):
    a, b = a[:: max(1, len(a) // 400)], b[:: max(1, len(b) // 1500)]
    return np.sqrt(((a[:, None] - b[None]) ** 2).sum(axis=2)).min()


def main():
    hero = sys.argv[1]
    rows = [r.split() for r in " ".join(sys.argv[2:]).split("/")]
    root = ROOT / "art/2d" / hero
    sheet = Image.open(root / "poses.png").convert("RGB")
    rgb = np.asarray(sheet)
    ink = (rgb.min(axis=2) < 238) | (rgb.max(axis=2).astype(int) - rgb.min(axis=2) > 14)
    h, w = (d // STEP * STEP for d in ink.shape)
    small = ink[:h, :w].reshape(h // STEP, STEP, w // STEP, STEP).mean(axis=(1, 3)) > 0.3
    found = blobs(small)
    count = sum(map(len, rows))
    bodies = found[:count]
    print("размеры пятен:", [len(b) for b in found[:count + 3]])
    parts = [[b] for b in bodies]
    for b in found[count:]:
        parts[int(np.argmin([distance(b, body) for body in bodies]))].append(b)
    # Ряды — по ногам, в ряду — слева направо.
    order = sorted(range(count), key=lambda i: bodies[i][:, 0].max())
    named = []
    for r in rows:
        line, order = order[: len(r)], order[len(r):]
        line.sort(key=lambda i: np.median(bodies[i][:, 1]))
        named += [(name, i) for name, i in zip(r, line) if name != "-"]
    cut = []
    for name, i in named:
        m = np.zeros(small.shape, np.uint8)
        pts = np.concatenate(parts[i])
        m[pts[:, 0], pts[:, 1]] = 255
        big = Image.fromarray(m).filter(ImageFilter.MaxFilter(7)).resize((w, h), Image.Resampling.NEAREST)
        # Расширенное пятно не должно захватить соседа.
        other = np.zeros(small.shape, np.uint8)
        for j in range(count):
            if j != i:
                p = np.concatenate(parts[j])
                other[p[:, 0], p[:, 1]] = 255
        near = Image.fromarray(other).filter(ImageFilter.MaxFilter(3)).resize((w, h), Image.Resampling.NEAREST)
        keep = (np.asarray(big) > 0) & ~((np.asarray(near) > 0) & (np.asarray(Image.fromarray(m).resize((w, h), Image.Resampling.NEAREST)) == 0))
        art = np.where(keep[..., None], rgb[:h, :w], 255).astype(np.uint8)
        ys, xs = np.nonzero(keep)
        # Свет и дым, обрезанные краем листа, гаснут плавно.
        k = np.ones((h, w))
        if pts[:, 0].min() == 0:
            k *= np.clip(np.arange(h) / FADE, 0, 1)[:, None]
        if pts[:, 1].max() == small.shape[1] - 1:
            k *= np.clip((w - 1 - np.arange(w)) / FADE, 0, 1)[None, :]
        if k.min() < 1:
            art = (255 - (255 - art.astype(np.float32)) * k[..., None]).astype(np.uint8)
        body = bodies[i] * STEP
        low = body[body[:, 0] > body[:, 0].max() - (body[:, 0].max() - body[:, 0].min()) * 0.35]
        cut.append((name, art, ys.min(), ys.max() + 1, xs.min(), xs.max() + 1, int((low[:, 1].min() + low[:, 1].max()) / 2)))
    half = max(max(cx - x0, x1 - cx) for *_, x0, x1, cx in cut)
    tall = max(y1 - y0 for _, _, y0, y1, *_ in cut)
    cw, ch = round(half * 2 * (1 + 2 * MARGIN)), round(tall * (1 + 2 * MARGIN))
    for name, art, y0, y1, x0, x1, cx in cut:
        page = Image.new("RGB", (cw, ch), (255, 255, 255))
        page.paste(Image.fromarray(art[y0:y1, x0:x1]), (cw // 2 - (cx - x0), ch - round(tall * MARGIN / 2) - (y1 - y0)))
        page.save(root / f"{name}.png")
        print(f"{name}: {x1 - x0}×{y1 - y0}")
    print(f"холст {cw}×{ch}")


if __name__ == "__main__":
    main()
