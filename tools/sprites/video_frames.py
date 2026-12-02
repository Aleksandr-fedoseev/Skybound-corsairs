#!/usr/bin/env python3
"""Видео бойца на ровном фоне (Veo/Kling из рисованной позы) → кадры клипа для pack_sheets.py.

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

from defringe import choke, white_holes

GREEN_BG = 45     # «цвет фона» пикселя (для зелёного g − max(r, b)), с которого он — фон
GREEN_EDGE = 12   # у края: с этого значения пиксель начинает становиться прозрачным
# Пурпурный фон (min(r, b) − g ≈ 185) — у розовых волос и кожи тени доходят до ~140, поэтому
# пороги выше: иначе в волосах дыры (поза удара Мэй).
MAGENTA_BG, MAGENTA_EDGE = 150, 100
MIX_RB, MIX_FROM = 30, 50  # смесь с пурпурным фоном: |r − b| меньше и «пурпурность» больше этого
PURE_BG = 40      # расстояние до цвета фона (RGB), ближе которого пиксель — фон где угодно
ROOM_RIGHT = 400  # запас холста справа от позы, px
LOOP_MIN, LOOP_MAX = 2.0, 4.5  # цикл стойки: шов ищем между этими секундами
EDGE_FADE = 48    # px у левого и правого края видео, где всё плавно гаснет
# Фон заготовки (video_ref.py): зелёный; пурпурный — у кого есть зелёное (склянка Мэй).
BG_COLORS = {"green": (0, 177, 64), "magenta": (200, 0, 200)}


def video_fps(video: Path) -> float:
    """Кадров в секунду (Gemini — 24, Wan — 16)."""
    r = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries",
                        "stream=r_frame_rate", "-of", "csv=p=0", str(video)],
                       check=True, capture_output=True, text=True).stdout.strip()
    num, _, den = r.partition("/")
    return float(num) / float(den or 1)


def read_frames(video: Path, start: float, end: float | None) -> list[np.ndarray]:
    if video.suffix.lower() in (".png", ".jpg", ".jpeg", ".webp"):
        return [np.asarray(Image.open(video).convert("RGB"))]  # одна поза вместо ролика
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


def touching(seed: np.ndarray, mask: np.ndarray) -> np.ndarray:
    """Часть mask, связанная с seed (рост по 8 соседям, пока растёт), вместе с seed."""
    region = seed.copy()
    while True:
        grown = region.copy()
        grown[1:] |= region[:-1]
        grown[:-1] |= region[1:]
        grown[:, 1:] |= region[:, :-1]
        grown[:, :-1] |= region[:, 1:]
        grown = region | (grown & mask)
        if np.array_equal(grown, region):
            return region
        region = grown


def white_patches(rgb: np.ndarray) -> np.ndarray:
    """Брак генератора: сплошные белые прямоугольники на фоне (попадание Рэна) → цвет фона.
    Белое пятно считается браком, если оно почти заполняет свою рамку и вокруг в основном фон —
    клетки рубашки окружены тканью, тонкие блики клинков рамку не заполняют."""
    f = rgb.astype(np.int16)
    white = f.min(axis=2) >= 240
    green = (f[..., 1] - np.maximum(f[..., 0], f[..., 2])) > GREEN_BG
    border = np.concatenate([rgb[0], rgb[-1], rgb[:, 0], rgb[:, -1]])
    bg_rgb = np.median(border, axis=0).astype(np.uint8)
    out = rgb.copy()
    seen = np.zeros_like(white)
    for y, x in zip(*np.nonzero(white)):
        if seen[y, x]:
            continue
        area = grow(white, seen, [(y, x)])
        if len(area) < 150:
            continue
        ys, xs = map(np.array, zip(*area))
        y0, y1, x0, x1 = ys.min(), ys.max(), xs.min(), xs.max()
        if min(y1 - y0, x1 - x0) < 15 or len(area) < 0.6 * (y1 - y0 + 1) * (x1 - x0 + 1):
            continue
        ring = green[max(y0 - 3, 0):y1 + 4, max(x0 - 3, 0):x1 + 4]
        inner = green[y0:y1 + 1, x0:x1 + 1]
        if (ring.sum() - inner.sum()) < 0.25 * (ring.size - inner.size):
            continue
        out[y0:y1 + 1, x0:x1 + 1][white[y0:y1 + 1, x0:x1 + 1]] = bg_rgb
    return out


def key(rgb: np.ndarray, bg_color: str = "green", despill_all: bool = False, unmix: bool = False) -> np.ndarray:
    """RGB-кадр на ровном фоне → RGBA без фона."""
    f = rgb.astype(np.float32)
    r, g, b = f[..., 0], f[..., 1], f[..., 2]
    if bg_color == "magenta":
        greenness = np.minimum(r, b) - g
    else:
        greenness = g - np.maximum(r, b)
    t_bg, t_edge = (MAGENTA_BG, MAGENTA_EDGE) if bg_color == "magenta" else (GREEN_BG, GREEN_EDGE)
    bg = background(greenness > t_bg)
    # точно цвет фона (по краям кадра) — фон и в мелких просветах между пальцами
    border = np.concatenate([f[0], f[-1], f[:, 0], f[:, -1]])
    bg_rgb = np.median(border, axis=0)
    bg |= np.sqrt(((f - bg_rgb) ** 2).sum(axis=2)) < PURE_BG
    alpha = np.where(bg, 0.0, 1.0)
    # Полупрозрачное поверх фона — край, дым, вспышка: всё слегка «фоновое», связанное с фоном.
    # Замкнутое зелёное внутри фигуры (глаза) с фоном не связано и остаётся как есть.
    band = touching(bg, greenness > t_edge) & ~bg
    soft = 1.0 - np.clip((greenness - t_edge) / (t_bg - t_edge), 0.0, 1.0)
    alpha = np.where(band, soft, alpha)
    if bg_color == "magenta":
        # Полупрозрачное поверх пурпурного (вихрь ульты, свечение): смесь с фоном — r ≈ b, и r, b
        # заметно больше g. У розовых волос r ≫ b, их не трогаем. Смесь получает прозрачность
        # по доле фона, а цвет — без этой доли.
        # и в замкнутых просветах между лентами вихря — не только у края
        mix = (np.abs(r - b) < MIX_RB) & (greenness > MIX_FROM) & ~bg
        a2 = 1.0 - np.clip((greenness - MIX_FROM) / (t_bg - MIX_FROM), 0.0, 1.0)
        alpha = np.where(mix, np.minimum(alpha, a2), alpha)
        keep = np.maximum(alpha, 0.05)
        for ch, c in ((0, r), (1, g), (2, b)):
            pure = np.clip((c - (1.0 - alpha) * bg_rgb[ch]) / keep, 0.0, 255.0)
            if ch == 0:
                r = np.where(mix, pure, r)
            elif ch == 1:
                g = np.where(mix, pure, g)
            else:
                b = np.where(mix, pure, b)
    # без отсвета фона у края
    if bg_color == "magenta":
        cap = g + 6
        r, b = np.where(band, np.minimum(r, cap), r), np.where(band, np.minimum(b, cap), b)
    else:
        g = np.where(band, np.minimum(g, np.maximum(r, b) + 6), g)
    # что упёрлось в край видео (вспышка, дым), гаснет плавно, а не обрывается линией
    h, w = alpha.shape
    ramp = np.clip(np.minimum(np.arange(w), np.arange(w)[::-1]) / EDGE_FADE, 0.0, 1.0)
    alpha = alpha * ramp[None, :]
    if despill_all:
        # у бойца нет своего цвета фона — убрать отсвет со всей фигуры (зелёная макушка Борга)
        if bg_color == "magenta":
            r, b = np.minimum(r, g), np.minimum(b, g)
        else:
            g = np.minimum(g, np.maximum(r, b))
    if unmix and bg_color == "magenta":
        # У бойца нет своего пурпурного (Сора): «пурпурность» min(r, b) − g — доля фона k в
        # смеси с ним. Убрать её из цвета и из непрозрачности — ветер и кайма без сиреневого.
        k = np.clip((np.minimum(r, b) - g) / bg_rgb[[0, 2]].min(), 0.0, 0.95)
        keep = 1.0 - k
        r = np.clip((r - k * bg_rgb[0]) / keep, 0.0, 255.0)
        g = np.clip((g - k * bg_rgb[1]) / keep, 0.0, 255.0)
        b = np.clip((b - k * bg_rgb[2]) / keep, 0.0, 255.0)
        alpha = alpha * keep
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
    ap.add_argument("--bg", choices=list(BG_COLORS), default="green", help="фон видео (как у video_ref.py)")
    ap.add_argument("--despill", action="store_true", help="убрать отсвет фона со всей фигуры (если своего зелёного нет)")
    ap.add_argument("--align", help="клип, по позе которого подгонять (видео начато со стойки — idle)")
    ap.add_argument("--white-holes", action="store_true",
                    help="почти белые пятна внутри фигуры — прозрачные (белые просветы в цепи); не для белой одежды")
    ap.add_argument("--white-patches", action="store_true",
                    help="сплошные белые прямоугольники на фоне (брак видео) — убрать")
    ap.add_argument("--like", type=Path,
                    help="картинка в той же рамке (заготовка ref.png): масштаб и место — по ней, а не по позе")
    ap.add_argument("--room-top", type=int, default=0,
                    help="запас холста сверху, px (крюк над головой); pack_sheets выравнивает по meta top_pad")
    ap.add_argument("--room-left", type=int, default=0,
                    help="запас холста слева, px (смерч вокруг бойца); pack_sheets выравнивает по meta left_pad")
    ap.add_argument("--room-bottom", type=int, default=0,
                    help="запас холста снизу, px (вихрь у ног ниже подошв); координаты не сдвигает")
    ap.add_argument("--unmix", action="store_true",
                    help="пурпурный фон: всё пурпурное — смесь с фоном (у бойца своего пурпурного нет)")
    ap.add_argument("--flip",action="store_true", help="отразить: генератор развернул бойца (сверить по кадрам с позой)")
    a = ap.parse_args()

    raw = read_frames(a.video, a.start, a.end)
    clip_dir = a.folder / "frames" / a.clip
    backup = a.folder / "frames" / f"{a.clip}_key"
    align = a.align or a.clip
    align_key = a.folder / "frames" / f"{align}_key"
    align_dir = align_key if align_key.exists() else a.folder / "frames" / align
    ref = Image.open(align_dir / "0000.png").convert("RGBA")
    if a.flip:
        raw = [np.ascontiguousarray(f[:, ::-1]) for f in raw]
    if a.loop:
        # кадр между LOOP_MIN и LOOP_MAX секундами, больше всего похожий на первый
        small = [np.asarray(Image.fromarray(f).resize((96, 160))).astype(np.float32) for f in raw]
        fps = video_fps(a.video)
        lo = min(len(raw) - 1, round(LOOP_MIN * fps))
        hi = min(len(raw), round(LOOP_MAX * fps))
        diffs = [np.abs(small[i] - small[0]).mean() for i in range(lo, hi)]
        raw = raw[: lo + int(np.argmin(diffs))]
        print(f"цикл: {len(raw)} кадров видео, расхождение {min(diffs):.1f}")
    pick = np.linspace(0, len(raw) - 1, a.frames + (1 if a.loop else 0)).round().astype(int)
    pick = pick[:-1] if a.loop else pick  # последний кадр цикла = первый
    if a.white_patches:
        raw = [white_patches(raw[i]) if i in pick else raw[i] for i in range(len(raw))]
    keyed = [key(raw[i], a.bg, a.despill, a.unmix) for i in pick]

    # подгонка к нынешней позе: высота и низ-центр рамки первого кадра
    rx0, ry0, rx1, ry1 = bbox(np.asarray(ref)[..., 3])
    first = keyed[0]
    if a.like:
        # Поза нарисована в той же рамке, что и заготовка: масштаб и сдвиг — по заготовке
        # (присевшую или сидящую фигуру нельзя тянуть до роста стоящей).
        h, w = raw[0].shape[:2]
        like = np.asarray(Image.open(a.like).convert("RGB").resize((w, h), Image.Resampling.LANCZOS))
        first = key(like, a.bg, a.despill)
    vx0, vy0, vx1, vy1 = bbox(first[..., 3])
    s = (ry1 - ry0) / (vy1 - vy0)
    dx = (rx0 + rx1) / 2 - (vx0 + vx1) / 2 * s
    dy = ry1 - vy1 * s

    if clip_dir.exists() and not backup.exists():
        shutil.copytree(clip_dir, backup)
    clip_dir.mkdir(parents=True, exist_ok=True)
    for p in clip_dir.glob("*.png"):
        p.unlink()
    # холст шире позы вправо — туда летят вспышки и удары (влево нельзя: сдвинутся координаты)
    W, H = ref.size[0] + ROOM_RIGHT + a.room_left, ref.size[1] + a.room_top + a.room_bottom
    dy += a.room_top
    dx += a.room_left
    for i, f in enumerate(keyed):
        im = Image.fromarray(f, "RGBA")
        im = im.resize((round(im.width * s), round(im.height * s)), Image.Resampling.LANCZOS)
        can = Image.new("RGBA", (W, H), (0, 0, 0, 0))
        can.alpha_composite(im, (round(dx), round(dy))) if dx >= 0 and dy >= 0 else can.paste(
            im, (round(dx), round(dy)), im)
        if a.white_holes:
            can = white_holes(can)
        choke(can).save(clip_dir / f"{i:04d}.png")
    meta = {"source": str(a.video)}
    if a.fps:
        meta["fps"] = a.fps
    if a.loop:
        meta["pingpong"] = False
    if a.room_top:
        meta["top_pad"] = a.room_top
    if a.room_left:
        meta["left_pad"] = a.room_left
    (clip_dir / "meta.json").write_text(json.dumps(meta, ensure_ascii=False) + "\n")
    print(f"{clip_dir}: {len(keyed)} кадров, масштаб {s:.3f}")


if __name__ == "__main__":
    main()
