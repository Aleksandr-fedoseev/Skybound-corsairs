#!/usr/bin/env python3
"""Переходы между главами карты: гряда во всю ширину с проходом посередине (рисунок Gemini).

Gemini получает образец стыка (art/2d/map/seams/sNN_in.png) и рисует гряду на пурпурном фоне
посередине (art/2d/map/passes/pNN_raw.png, подсказки — prompts.py). Отсюда:
полоса с пурпуром → вырезка без фона → crates/game/assets/map/pass_NN.png, а в data/map.json —
высота рисунка и его сплошная середина (`core`: верх и низ, в px полотна 540): стык глав прячется
в ней, вершины гряды заходят на верхнюю главу, обрывы — на нижнюю.

    python3 tools/sprites/map_passes.py --make-in   # образцы sNN_in.png: низ верхней главы и верх нижней
    python3 tools/sprites/map_passes.py
"""
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).parent))
from video_frames import touching  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
W = 540  # ширина полотна карты
SOLID = 0.98  # строка «сплошная», если почти все пиксели непрозрачны
PURE, EDGE = 70.0, 150.0  # расстояние до пурпура: ближе PURE — фон, дальше EDGE — рисунок
FADE = 48  # px (в рисунке 1080 по ширине) у верха, где он растворяется
HALO = 6  # px вокруг плотного рисунка, где полупрозрачное остаётся
STRAY = 0.02  # отдельный кусок крупнее этой доли гряды — не её часть, убрать
MIST = 56  # строк у нижнего края, где гряда растворяется
REACH = 0.004  # размах отдельного куска (доля картинки): шире — контур или пятно, а не обломок


def cut(rgb: np.ndarray) -> np.ndarray:
    """Фон — пурпур и то, что с ним связано плавно (пурпурный отсвет в тенях гряды не трогаем);
    край мягкий, отсвет на краю снимается. Образцы сверху и снизу — отдельные куски, они уходят."""
    f = rgb.astype(np.float32)
    dist = np.sqrt(((f - [255, 0, 255]) ** 2).sum(2))
    near = dist < EDGE
    bg = touching(dist < PURE, near)
    # Строка чистого пурпура над и под грядой может не попасть в полосу — края тоже фон.
    bg[0] |= near[0]
    bg[-1] |= near[-1]
    alpha = np.where(bg, np.clip((dist - PURE) / (EDGE - PURE), 0, 1), 1.0)
    alpha = np.where(strays(alpha > 0.5), 0.0, alpha)
    # Полупрозрачное (дымка, контур призрака) — только вплотную к плотному рисунку.
    solid = alpha > 0.5
    near = solid.copy()
    for _ in range(HALO):
        near[1:] |= near[:-1].copy()
        near[:-1] |= near[1:].copy()
        near[:, 1:] |= near[:, :-1].copy()
        near[:, :-1] |= near[:, 1:].copy()
    alpha = np.where(near, alpha, 0.0)
    # На полупрозрачном краю убрать пурпурную примесь: r и b не выше зелёного + запаса.
    edge = bg & (alpha > 0)
    cap = f[..., 1] + 40
    f[..., 0] = np.where(edge, np.minimum(f[..., 0], cap), f[..., 0])
    f[..., 2] = np.where(edge, np.minimum(f[..., 2], cap), f[..., 2])
    # Пурпурный отсвет фона в тенях и тумане (r и b выше зелёного) — к нейтральному.
    spill = np.clip(np.minimum(f[..., 0], f[..., 2]) - f[..., 1], 0, None)
    f[..., 0] -= spill
    f[..., 2] -= spill
    return np.dstack([f, alpha * 255]).clip(0, 255)

def strays(opaque: np.ndarray) -> np.ndarray:
    """Крупные отдельные куски вне гряды (призрак образца в пурпуре). Гряда — то, что связано с
    самой сплошной строкой; мелкие обломки рядом с ней остаются."""
    # Сжатие 4×4 «есть ли плотное в блоке»: тонкая линия не рассыпается на точки-обломки.
    h, w = opaque.shape[0] // 4 * 4, opaque.shape[1] // 4 * 4
    small = opaque[:h, :w].reshape(h // 4, 4, w // 4, 4).any(axis=(1, 3))
    seed = np.zeros_like(small)
    row = int(np.argmax(small.mean(1)))
    seed[row] = small[row]
    main = touching(seed, small)
    rest, drop = small & ~main, np.zeros_like(small)
    while rest.any():
        y, x = np.argwhere(rest)[0]
        one = np.zeros_like(rest)
        one[y, x] = True
        piece = touching(one, rest)
        ys, xs = np.nonzero(piece)
        # Крупный по площади или по размаху (тонкий контур призрака) — не обломок.
        reach = (np.ptp(ys) + 1) * (np.ptp(xs) + 1)
        # Касается верха или низа вырезки — начало образца, а не обломок гряды.
        edge = ys.min() == 0 or ys.max() == small.shape[0] - 1
        if edge or piece.sum() > STRAY * main.sum() or reach > REACH * small.shape[0] * small.shape[1]:
            drop |= piece
        rest &= ~piece
    big = np.zeros_like(opaque)
    big[:h, :w] = np.repeat(np.repeat(drop, 4, 0), 4, 1)
    return big


def band_rows(rgb: np.ndarray) -> slice:
    """Строки гряды. Образцы сверху и снизу отделены от неё строками, где пурпура больше половины;
    гряда — самый крупный кусок между такими строками, не касающийся краёв картинки. Потом полоса
    расширяется по пурпурным строкам (вершины и свисающие скалы) до первой строки картинки —
    образца или призрака."""
    r, g, b = [rgb[..., i].astype(int) for i in range(3)]
    frac = ((r > 200) & (b > 200) & (g < 90)).mean(1)
    rows = np.nonzero(frac <= 0.5)[0]
    pieces = np.split(rows, np.nonzero(np.diff(rows) > 1)[0] + 1)
    inner = [p for p in pieces if p[0] > 0 and p[-1] < len(frac) - 1]
    piece = max(inner, key=len)
    top, bottom = piece[0], piece[-1]
    while top > 0 and frac[top - 1] > 0.5:
        top -= 1
    while bottom < len(frac) - 1 and frac[bottom + 1] > 0.5:
        bottom += 1
    return slice(top, bottom + 1)


def mist(img: Image.Image) -> Image.Image:
    """Нижний край гряды растворяется: у обрывов, упёртых в край рисунка, нет ровного среза.
    Тонкие горизонтальные обрывки под грядой (след образца) убираются."""
    a = np.asarray(img).astype(np.float32).copy()
    solid = a[..., 3] > 24
    rows = solid.mean(1)
    # Обрывок: полоска не толще 8 строк, отделённая от гряды пустыми строками.
    filled = np.nonzero(rows > 0.0005)[0]
    runs = np.split(filled, np.nonzero(np.diff(filled) > 1)[0] + 1)
    while len(runs) > 1 and len(runs[-1]) <= 8:
        a[runs.pop()[0]:, :, 3] = 0
    end = runs[-1][-1] + 1
    ramp = np.clip((end - 1 - np.arange(a.shape[0])) / MIST, 0, 1)
    a[..., 3] *= (ramp * ramp * (3 - 2 * ramp))[:, None]
    return Image.fromarray(a.round().astype(np.uint8), "RGBA")


def make_in(lower: str, upper: str, out: Path) -> None:
    """Образец для Gemini (1080×1920): сверху низ верхней главы, снизу верх нижней, между ними —
    градиент; Gemini рисует гряду посередине на пурпуре."""
    k, w, h = 640, 1080, 1920
    lo = Image.open(ROOT / "crates/game/assets" / lower).convert("RGB")
    up = Image.open(ROOT / "crates/game/assets" / upper).convert("RGB")
    lo, up = lo.resize((w, lo.height * w // lo.width)), up.resize((w, up.height * w // up.width))
    top = np.asarray(up.crop((0, up.height - k, w, up.height))).astype(float)
    bot = np.asarray(lo.crop((0, 0, w, k))).astype(float)
    t = np.linspace(0, 1, h - 2 * k)[:, None, None]
    mid = np.broadcast_to(top[-8:].mean((0, 1)) * (1 - t) + bot[:8].mean((0, 1)) * t, (h - 2 * k, w, 3))
    Image.fromarray(np.concatenate([top, mid, bot]).clip(0, 255).astype(np.uint8)).save(out)
    print(out.relative_to(ROOT))


if "--make-in" in sys.argv:
    chapters = [c["background"] for c in json.loads((ROOT / "data/map.json").read_text())["chapters"]]
    for i in range(len(chapters) - 1):
        out = ROOT / f"art/2d/map/seams/s{i + 1}{i + 2}_in.png"
        if not out.exists():
            make_in(chapters[i], chapters[i + 1], out)
    sys.exit()

passes = []
for raw in sorted((ROOT / "art/2d/map/passes").glob("p*_raw.png")):
    nn = raw.stem[1:3]
    rgb = np.asarray(Image.open(raw).convert("RGB"))
    rgba = cut(rgb[band_rows(rgb)]).astype(np.uint8)
    img = Image.fromarray(rgba, "RGBA")
    img = img.crop(img.getchannel("A").point(lambda v: 255 if v > 24 else 0).getbbox())
    img = img.resize((W * 2, round(img.height * W * 2 / img.width)), Image.LANCZOS)
    alpha = np.asarray(img.getchannel("A")) / 255
    solid = np.nonzero((alpha > 0.9).mean(1) >= SOLID)[0]
    if len(solid) == 0:
        sys.exit(f"pass_{nn}: нет сплошной полосы — перерисовать")
    # Самый длинный отрезок сплошных строк.
    runs = np.split(solid, np.nonzero(np.diff(solid) > 1)[0] + 1)
    run = max(runs, key=len)
    core = (round(run[0] / 2), round(run[-1] / 2))
    height = round(img.height / 2)
    # Верх рисунка растворяется здесь, низ — в mist(): нет ровного среза.
    ramp = np.ones(img.height)
    t = np.linspace(0, 1, FADE)
    ramp[:FADE] = t * t * (3 - 2 * t)
    rgba = np.asarray(img).astype(float)
    rgba[..., 3] *= ramp[:, None]
    img = Image.fromarray(rgba.astype(np.uint8), "RGBA")
    dst = ROOT / f"crates/game/assets/map/pass_{nn}.png"
    mist(img).save(dst, optimize=True)
    print(f"{dst.relative_to(ROOT)}: высота {height}, сплошная середина {core[0]}–{core[1]}")
    passes.append({"image": f"map/pass_{nn}.png", "height": height, "core": list(core)})

# В data/map.json — список гряд по порядку стыков (12, 23, …): без пропусков.
data = ROOT / "data/map.json"
text = data.read_text()
head = text[: text.index('  "passes"' if '"passes"' in text else '  "seams"')]
lines = ",\n".join(f'    {json.dumps(p, ensure_ascii=False).replace("{", "{ ").replace("}", " }")}' for p in passes)
data.write_text(head + f'  "passes": [\n{lines}\n  ]\n}}\n')
