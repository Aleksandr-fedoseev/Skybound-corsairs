#!/usr/bin/env python3
"""Ключевые позы бойца (рисунки на белом фоне, например из Gemini) → кадры для pack_sheets.py.

  python3 tools/sprites/keypose.py art/2d/kaya idle attack skill hit
  python3 tools/sprites/keypose.py art/2d/ren idle@1.25 attack@1.25 skill hit   # поза@масштаб

Масштаб — если Gemini нарисовал позу мельче или крупнее остальных (голова другого размера).

Берёт <папка>/<клип>.jpeg|png, делает фон прозрачным (белое, связанное с краем кадра; вспышки и
дым, отдельные от тела, остаются), выравнивает ноги всех поз на одну линию и кладёт по кадру в
<папка>/frames/<клип>/0000.png на общем холсте — масштаб у всех поз одинаковый. Нужны Pillow и numpy.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

from heads import CHAIN, GAPS, GLASS, WHITE

FOOT_MARGIN = 24   # ноги — на столько пикселей выше нижнего края холста
EDGE_FADE = 0.04   # эффекты, упёртые в край рисунка (дым, вихрь), гаснут на этой доле ширины


def load(root, clip):
    for ext in ("png", "jpeg", "jpg"):
        p = root / f"{clip}.{ext}"
        if p.exists():
            return Image.open(p).convert("RGB")
    raise SystemExit(f"нет картинки {clip} в {root}")


def disc_max(x, n):
    """Наибольшее в круге радиуса n."""
    pad = np.pad(x, n, mode="edge")
    h, w = x.shape
    out = np.full(x.shape, -np.inf)
    for dy in range(-n, n + 1):
        for dx in range(-n, n + 1):
            if dx * dx + dy * dy <= n * n + 1:
                out = np.maximum(out, pad[n + dy:n + dy + h, n + dx:n + dx + w])
    return out


def glow_of(img, hero):
    """Свечение, дым и вспышки вокруг тела: (где они и белый фон, слой с настоящей прозрачностью).

    Свет нарисован поверх белого: от края листа идём по светлому, пока не упрёмся в тёмный контур
    фигуры, и вычитаем белый. Белая сердцевина молнии остаётся: прозрачность узких провалов — по соседям.
    """
    rgb = np.asarray(img).astype(np.float32)
    lo, hi = rgb.min(axis=2), rgb.max(axis=2)
    chroma = hi - lo
    if hero in WHITE:
        light = ((hi >= 245) & (chroma > 30) & (lo > 95)) | ((chroma < 14) & (lo > 236))
    else:
        light = ((hi >= 238) & (lo > 95)) | ((chroma < 34) & (lo > 168))
    # Сужаем проход на пиксель: сквозь щели в контуре внутрь фигуры не протекает.
    work = Image.fromarray(light.astype(np.uint8) * 255, "L").filter(ImageFilter.MinFilter(3))
    ImageDraw.floodfill(work, (0, 0), 128)
    region = np.asarray(Image.fromarray((np.asarray(work) == 128).astype(np.uint8) * 255, "L").filter(ImageFilter.MaxFilter(3))) > 0
    region &= light
    gray = np.clip(1 - chroma / 40, 0, 1)
    # Плотнее, чем строгое вычитание белого: свет остаётся светлым, а не тёмно-синим.
    a = np.where(region, np.clip((250 - lo) / 120, 0, 1), 0)

    def spread(x, size, kind):
        return np.asarray(Image.fromarray((np.clip(x, 0, 1) * 255).astype(np.uint8), "L").filter(kind(size))) / 255.0

    # Сглаженный край самой фигуры — не свет: у контура берём не больше, чем светит рядом.
    near = spread((~region).astype(np.float32), 7, ImageFilter.MaxFilter) > 0.5
    far = np.where(near, 0, a)
    # Белая сердцевина вспышки и молнии: провал уже 1/20 холста заполняется по соседям (на 1/4 размера).
    quarter = Image.fromarray((far * 255).astype(np.uint8), "L").resize((img.width // 4, img.height // 4), Image.Resampling.BOX)
    k = max(5, (img.width // 80) | 1)

    def filled(k):
        # Круглое пятно, а не квадрат: у света нет прямых краёв.
        x = np.asarray(quarter.resize((quarter.width // 2, quarter.height // 2), Image.Resampling.BOX)) / 255.0
        n = max(1, round(k / 4))
        closed = -disc_max(-disc_max(x, n), n)
        soft = Image.fromarray((closed * 255).astype(np.uint8), "L").filter(ImageFilter.GaussianBlur(k / 8))
        closed = Image.fromarray((closed * 255).astype(np.uint8), "L")
        # Размытие не выходит за край света: дымки вокруг нет.
        return np.minimum(*(np.asarray(q.resize(img.size, Image.Resampling.BICUBIC)) / 255.0 for q in (closed, soft)))

    # Чуть тёплая сердцевина вспышки — шире; чисто белое внутри кольца остаётся фоном.
    core = np.where((chroma > 6) & (lo > 150), np.maximum(filled(k), filled(31)), filled(k))
    core = np.where(core > 0.12, np.clip(core * 1.35, 0, 1), 0)
    a = np.where(near, np.minimum(a, spread(far, 9, ImageFilter.MaxFilter)), np.maximum(a, core))
    a = np.where(region, a, 0)
    fg = np.clip((rgb - (1 - a[..., None]) * 255) / np.maximum(a[..., None], 1e-3), 0, 255)
    # Дым на белом нарисован серым — на тёмной палубе он светлый.
    fg += (np.array([232.0, 236, 242]) - fg) * (gray * 0.6)[..., None]
    # Под краем фигуры рядом со светом — её же цвет: чистка края не даёт тёмного шва между ними.
    under = ~region & (spread(np.where(a > 0.25, 1.0, 0.0), 11, ImageFilter.MaxFilter) > 0.5)
    fg = np.where(under[..., None], rgb, fg)
    a = np.where(under, 1.0, np.where(a < 0.02, 0, a))
    return region, Image.fromarray(np.dstack([fg, a * 255]).round().astype(np.uint8), "RGBA")


def dark_gaps(rgb, outside, hero):
    """Просветы на листе поз: белые пятна в тёмной обводке. Глаза мельче самого малого просвета."""
    lo, hi = rgb.min(axis=2), rgb.max(axis=2)
    pure = (lo >= 243) & (hi - lo < 10) & ~outside
    spots = Image.fromarray(pure.astype(np.uint8) * 255, "L").filter(ImageFilter.MinFilter(3)).filter(ImageFilter.MaxFilter(5))
    lit = (hi > 215) & (hi - lo > 28)
    left = set(map(tuple, np.argwhere(np.asarray(spots) > 0).tolist()))
    out = np.zeros(outside.shape, bool)
    while left:
        stack = [left.pop()]
        blob = []
        while stack:
            y, x = stack.pop()
            blob.append((y, x))
            for n in ((y + 1, x), (y - 1, x), (y, x + 1), (y, x - 1)):
                if n in left:
                    left.remove(n)
                    stack.append(n)
        if len(blob) < (26 if hero in CHAIN else 60):
            continue
        ys, xs = np.array(blob).T
        y0, x0 = max(ys.min() - 4, 0), max(xs.min() - 4, 0)
        box = np.zeros((ys.max() + 5 - y0, xs.max() + 5 - x0), np.uint8)
        box[ys - y0, xs - x0] = 255
        ring = (np.asarray(Image.fromarray(box).filter(ImageFilter.MaxFilter(7))) > 0) & (box == 0)
        near = (slice(y0, y0 + box.shape[0]), slice(x0, x0 + box.shape[1]))
        ring = ring[: lo[near].shape[0], : lo[near].shape[1]]
        # Между цепью и молнией просвет окружён светом, а не контуром — узнаём по размеру.
        big = hero in CHAIN and len(blob) > 400
        if big or ((hero not in GLASS or lit[near][ring].mean() < 0.15) and lo[near][ring].mean() < 150):
            out[ys, xs] = True
    return out


def small_gaps(rgb, outside):
    """Мелкие просветы: чисто белые пятна заметной площади (блики в волосах меньше)."""
    pure = (rgb.min(axis=2) >= 248) & (rgb.max(axis=2) - rgb.min(axis=2) < 6)
    spots = Image.fromarray(pure.astype(np.uint8) * 255, "L").filter(ImageFilter.MinFilter(5)).filter(ImageFilter.MaxFilter(7))
    left = set(map(tuple, np.argwhere((np.asarray(spots) > 0) & ~outside).tolist()))
    out = np.zeros(outside.shape, bool)
    while left:
        stack = [left.pop()]
        blob = []
        while stack:
            y, x = stack.pop()
            blob.append((y, x))
            for n in ((y + 1, x), (y - 1, x), (y, x + 1), (y, x - 1)):
                if n in left:
                    left.remove(n)
                    stack.append(n)
        if len(blob) >= out.size * 1.6e-4:
            ys, xs = np.array(blob).T
            out[ys, xs] = True
    return out


def mask_of(img, gaps=False, glow=None, hero=""):
    rgb = np.asarray(img).astype(np.int16)
    whiteish = (rgb.min(axis=2) > 232) & (rgb.max(axis=2) - rgb.min(axis=2) < 14)
    work = Image.fromarray(whiteish.astype(np.uint8) * 255, "L").copy()
    h, w = whiteish.shape
    arr = np.asarray(work)
    seeds = [(x, 0) for x in range(0, w, 4)] + [(x, h - 1) for x in range(0, w, 4)]
    seeds += [(0, y) for y in range(0, h, 4)] + [(w - 1, y) for y in range(0, h, 4)]
    for x, y in seeds:
        if arr[y, x] == 255:
            ImageDraw.floodfill(work, (x, y), 128)
            arr = np.asarray(work)
    outside = arr == 128
    if glow is not None:
        outside = outside | glow
    # Замкнутые куски фона (внутри вихря, между рукой и телом): крупные области чисто белого.
    # Порог строже, чем у фона у края, и только крупные пятна — светлая одежда не страдает.
    pure = (rgb.min(axis=2) > 246) & (rgb.max(axis=2) - rgb.min(axis=2) < 8)
    k = max(9, (w // 60) | 1)
    islands = np.asarray(
        Image.fromarray(pure.astype(np.uint8) * 255, "L")
        .filter(ImageFilter.MinFilter(k)).filter(ImageFilter.MaxFilter(k))
    ) > 0
    if glow is not None:
        outside |= dark_gaps(rgb, outside, hero) if gaps else islands
    else:
        outside |= islands
        if gaps:
            outside |= small_gaps(rgb, outside)
    alpha = Image.fromarray((~outside).astype(np.uint8) * 255, "L")
    # Убрать пыль, смягчить край на пиксель.
    alpha = alpha.filter(ImageFilter.MinFilter(3)).filter(ImageFilter.MaxFilter(3))
    alpha = np.asarray(alpha.filter(ImageFilter.GaussianBlur(0.7))).astype(np.float32)
    # Плавно гасить у левого, правого и верхнего края: обрезанный кадром дым не даёт прямой линии.
    n = max(2, int(w * EDGE_FADE))
    ramp = np.clip(np.arange(w) / n, 0, 1) * np.clip((w - 1 - np.arange(w)) / n, 0, 1)
    top = np.clip(np.arange(h) / n, 0, 1)
    alpha *= ramp[None, :] * top[:, None]
    return Image.fromarray(alpha.astype(np.uint8), "L")


def main():
    root = Path(sys.argv[1])
    clips = [c.split("@")[0] for c in sys.argv[2:]]
    scales = {c.split("@")[0]: float(c.split("@")[1]) if "@" in c else 1.0 for c in sys.argv[2:]}
    out = []
    size = None
    wide = max(1.0, *scales.values())   # увеличенная поза шире: холст растёт, чтобы вспышку не срезало
    for clip in clips:
        img = load(root, clip)
        # Позы, нарисованные в другом размере (тот же кадр 3:4), — к размеру первой: рост одинаковый.
        size = size or img.size
        if img.size != size:
            img = img.resize(size, Image.Resampling.LANCZOS)
        k = scales[clip]
        if wide != 1.0 or k != 1.0:
            # Крупнее/мельче вокруг низа кадра (ноги остаются внизу), высота холста прежняя, фон белый.
            big = img.resize((round(size[0] * k), round(size[1] * k)), Image.Resampling.LANCZOS)
            img = Image.new("RGB", (round(size[0] * wide), size[1]), (255, 255, 255))
            img.paste(big, ((img.width - big.width) // 2, size[1] - big.height))
        region = layer = None
        if (root / "poses.png").exists():   # лист поз (pose_sheet.py): свечение — отдельным слоем
            region, layer = glow_of(img, root.name)
        alpha = mask_of(img, root.name in GAPS, region, root.name)
        a = np.asarray(alpha) > 64
        rows = np.nonzero(a.any(axis=1))[0]
        out.append((clip, img, alpha, rows.max(), layer))

    w, h = out[0][1].size
    for clip, img, alpha, foot, layer in out:
        rgba = img.convert("RGBA")
        rgba.putalpha(alpha)
        canvas = Image.new("RGBA", (w, h), (0, 0, 0, 0))
        canvas.paste(rgba, (0, (h - FOOT_MARGIN) - foot), rgba)
        d = root / "frames" / clip
        d.mkdir(parents=True, exist_ok=True)
        for old in d.glob("*.png"):
            old.unlink()
        canvas.save(d / "0000.png")
        if layer is not None:
            canvas = Image.new("RGBA", (w, h), (0, 0, 0, 0))
            canvas.paste(layer, (0, (h - FOOT_MARGIN) - foot))
            (d / "glow").mkdir(exist_ok=True)
            canvas.save(d / "glow" / "0000.png")
        print(f"{clip}: ноги {foot} → {h - FOOT_MARGIN}")


if __name__ == "__main__":
    main()
