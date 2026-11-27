#!/usr/bin/env python3
"""Видео бойца на зелёном фоне (Veo/Kling из рисованной позы) → кадры клипа для pack_sheets.py.

  python3 tools/sprites/video_frames.py art/2d/kaya/video/idle.mp4 art/2d/kaya idle --frames 14 --loop
  python3 tools/sprites/video_frames.py art/2d/kaya/video/attack.mp4 art/2d/kaya attack --frames 8 --end 1.6

Зелёный фон, связанный с краем кадра, становится прозрачным; у края — мягкая прозрачность и без
зелёного отсвета. Кадры подгоняются к нынешней позе клипа (<папка>/frames/<клип>/0000.png): первый
кадр видео — та же поза, по нему берутся масштаб и сдвиг, ноги остаются на общей линии.
Старая поза сохраняется в <папка>/frames/<клип>_key/. `--loop` — найти кадр, где видео
возвращается к началу (цикл без шва). Дальше: pack_sheets.py --frames <папка>/frames.
Нужны ffmpeg, Pillow и numpy.
"""
import argparse
import json
import shutil
import subprocess
import tempfile
from collections import deque
from pathlib import Path

import numpy as np
from PIL import Image

GREEN_BG = 45     # зелёность (g − max(r, b)), с которой пиксель — фон
GREEN_EDGE = 12   # у края: от этой зелёности пиксель начинает становиться прозрачным
EDGE_BAND = 3     # ширина края в пикселях, где смягчаем


def read_frames(video: Path, start: float, end: float | None) -> list[np.ndarray]:
    with tempfile.TemporaryDirectory() as tmp:
        cmd = ["ffmpeg", "-loglevel", "error", "-ss", str(start), "-i", str(video)]
        if end is not None:
            cmd += ["-t", str(end - start)]
        cmd += [f"{tmp}/%04d.png"]
        subprocess.run(cmd, check=True)
        return [np.asarray(Image.open(p).convert("RGB")) for p in sorted(Path(tmp).glob("*.png"))]


HOLE_MIN = 0.0005  # замкнутое зелёное пятно больше этой доли кадра — просвет фона (между рукой и телом)


def grow(mask: np.ndarray, seen: np.ndarray, seeds) -> list:
    """Залить связную область mask от seeds; вернуть её пиксели."""
    h, w = mask.shape
    q = deque()
    for y, x in seeds:
        if mask[y, x] and not seen[y, x]:
            seen[y, x] = True
            q.append((y, x))
    area = []
    while q:
        y, x = q.popleft()
        area.append((y, x))
        for ny, nx in ((y - 1, x), (y + 1, x), (y, x - 1), (y, x + 1)):
            if 0 <= ny < h and 0 <= nx < w and mask[ny, nx] and not seen[ny, nx]:
                seen[ny, nx] = True
                q.append((ny, nx))
    return area


def background(mask: np.ndarray) -> np.ndarray:
    """Фон: зелёное, связанное с краем кадра, и крупные замкнутые просветы. Мелкое зелёное
    внутри фигуры (глаза, склянка) остаётся."""
    h, w = mask.shape
    seen = np.zeros_like(mask)
    edge = [(y, x) for x in range(w) for y in (0, h - 1)] + [(y, x) for y in range(h) for x in (0, w - 1)]
    grow(mask, seen, edge)
    bg = seen.copy()
    for y, x in zip(*np.nonzero(mask & ~seen)):
        if seen[y, x]:
            continue
        area = grow(mask, seen, [(y, x)])
        if len(area) > HOLE_MIN * h * w:
            ys, xs = zip(*area)
            bg[list(ys), list(xs)] = True
    return bg


def key(rgb: np.ndarray) -> np.ndarray:
    """RGB-кадр на зелёном → RGBA без фона."""
    f = rgb.astype(np.float32)
    r, g, b = f[..., 0], f[..., 1], f[..., 2]
    greenness = g - np.maximum(r, b)
    bg = background(greenness > GREEN_BG)
    alpha = np.where(bg, 0.0, 1.0)
    # край: полоса у фона — прозрачность по зелёности
    near = np.zeros_like(bg)
    for dy in range(-EDGE_BAND, EDGE_BAND + 1):
        for dx in range(-EDGE_BAND, EDGE_BAND + 1):
            near |= np.roll(np.roll(bg, dy, 0), dx, 1)
    band = near & ~bg
    soft = 1.0 - np.clip((greenness - GREEN_EDGE) / (GREEN_BG - GREEN_EDGE), 0.0, 1.0)
    alpha = np.where(band, soft, alpha)
    # без зелёного отсвета у края
    g = np.where(band, np.minimum(g, np.maximum(r, b) + 6), g)
    out = np.dstack([r, g, b, alpha * 255.0])
    out[alpha <= 0.0] = 0.0
    return out.round().astype(np.uint8)


def bbox(a: np.ndarray):
    ys, xs = np.nonzero(a > 64)
    return xs.min(), ys.min(), xs.max(), ys.max()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("video", type=Path)
    ap.add_argument("folder", type=Path, help="папка бойца, например art/2d/kaya")
    ap.add_argument("clip")
    ap.add_argument("--frames", type=int, default=12, help="сколько кадров взять")
    ap.add_argument("--start", type=float, default=0.0)
    ap.add_argument("--end", type=float, help="секунда конца отрезка")
    ap.add_argument("--loop", action="store_true", help="конец — где видео возвращается к началу")
    ap.add_argument("--fps", type=float, help="частота показа в игре (для зацикленных клипов)")
    a = ap.parse_args()

    raw = read_frames(a.video, a.start, a.end)
    if a.loop:
        # кадр после первой секунды, больше всего похожий на первый
        small = [np.asarray(Image.fromarray(f).resize((96, 160))).astype(np.float32) for f in raw]
        lo = min(len(raw) - 1, 24)
        diffs = [np.abs(small[i] - small[0]).mean() for i in range(lo, len(raw))]
        raw = raw[: lo + int(np.argmin(diffs))]
        print(f"цикл: {len(raw)} кадров видео, расхождение {min(diffs):.1f}")
    pick = np.linspace(0, len(raw) - 1, a.frames + (1 if a.loop else 0)).round().astype(int)
    pick = pick[:-1] if a.loop else pick  # последний кадр цикла = первый
    keyed = [key(raw[i]) for i in pick]

    # подгонка к нынешней позе: высота и низ-центр рамки первого кадра
    clip_dir = a.folder / "frames" / a.clip
    ref = Image.open(clip_dir / "0000.png").convert("RGBA")
    rx0, ry0, rx1, ry1 = bbox(np.asarray(ref)[..., 3])
    vx0, vy0, vx1, vy1 = bbox(keyed[0][..., 3])
    s = (ry1 - ry0) / (vy1 - vy0)
    dx = (rx0 + rx1) / 2 - (vx0 + vx1) / 2 * s
    dy = ry1 - vy1 * s

    backup = a.folder / "frames" / f"{a.clip}_key"
    if not backup.exists():
        shutil.copytree(clip_dir, backup)
    for p in clip_dir.glob("*.png"):
        p.unlink()
    W, H = ref.size
    for i, f in enumerate(keyed):
        im = Image.fromarray(f, "RGBA")
        im = im.resize((round(im.width * s), round(im.height * s)), Image.Resampling.LANCZOS)
        can = Image.new("RGBA", (W, H), (0, 0, 0, 0))
        can.alpha_composite(im, (round(dx), round(dy))) if dx >= 0 and dy >= 0 else can.paste(
            im, (round(dx), round(dy)), im)
        can.save(clip_dir / f"{i:04d}.png")
    meta = {"source": str(a.video)}
    if a.fps:
        meta["fps"] = a.fps
    if a.loop:
        meta["pingpong"] = False
    (clip_dir / "meta.json").write_text(json.dumps(meta, ensure_ascii=False) + "\n")
    print(f"{clip_dir}: {len(keyed)} кадров, масштаб {s:.3f}")


if __name__ == "__main__":
    main()
