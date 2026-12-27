#!/usr/bin/env python3
"""Кадры бойца (render_sprites.py) → спрайт-лист для игры и запись в data/animated.json.

  python3 tools/meshy/pack_sheets.py kaya --height 1.45

Лист: строка — клип, столбец — кадр (с --cols длинный клип занимает несколько строк подряд). Рамка общая для всех клипов (объединение непрозрачного),
поэтому ноги стоят на одной линии во всех клипах. `--height` — рост бойца в долях высоты модели
на поле боя. Нужны Pillow и numpy.
"""
import argparse
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
FRAME_H = 256          # высота кадра в листе: на экране боец ~150 px, запас под резкость
CLIP_FPS = {"idle": 6, "victory": 6, "wounded": 6}   # зацикленные клипы; остальные растягиваются на время клипа игры
ORDER = ["idle", "attack", "skill", "ult", "hit", "death", "victory", "entry", "wounded", "guard", "dodge", "gesture"]

ap = argparse.ArgumentParser()
ap.add_argument("name")
ap.add_argument("--height", type=float, default=1.4)
ap.add_argument("--id", help="id бойца в игре, если папка кадров называется иначе (kaya1 → kaya)")
ap.add_argument("--frame-h", type=int, default=FRAME_H, help="высота кадра в листе (рисункам — 384)")
ap.add_argument("--cols", type=int, help="столбцов в листе; длинный клип переносится на следующие строки")
ap.add_argument("--frames", help="папка с кадрами вместо art/meshy/<имя>/frames (например, art/2d/kaya/frames)")
ap.add_argument("--pages", action="store_true",
                help="каждый клип — свой лист units/<id>/<клип>.png: много кадров, плавно")
ap.add_argument("--white-holes", action="store_true", help="белые просветы внутри рисунков — прозрачные (цепь Борга)")
ap.add_argument("--center", action="store_true", help="середина холста — середина кадра (листы поз: ноги посередине)")
a = ap.parse_args()
UNIT = a.id or a.name

src = ROOT / a.frames if a.frames else ROOT / "art" / "meshy" / a.name / "frames"
# Только клипы из ORDER: черновые варианты рядом (например, attack_side104) не попадают в лист.
clips = [c for c in ORDER if (src / c).is_dir()]
OUTLINE = (40, 26, 26)   # цвет контура, как у линий в рисованных референсах


def outlined(im):
    """Тёмный контур по краю силуэта (2 px на кадре 512): спрайт читается на любом фоне."""
    edge = im.getchannel("A").filter(ImageFilter.MaxFilter(5))
    line = Image.new("RGBA", im.size, OUTLINE + (255,))
    line.putalpha(edge)
    return Image.alpha_composite(line, im)


sys.path.insert(0, str(ROOT / "tools" / "sprites"))
from defringe import choke, defringe, white_holes  # noqa: E402
from heads import STANCE_X, head_top  # noqa: E402


def from_video(clip: str) -> bool:
    m = src / clip / "meta.json"
    return m.exists() and str(json.loads(m.read_text()).get("source", "")).endswith(".mp4")


def packed(clip: str) -> bool:
    """Кадр вынут из готового листа (уже чистый): второй раз край не поджимать."""
    m = src / clip / "meta.json"
    return m.exists() and json.loads(m.read_text()).get("packed", False)


def clean(clip: str, im: Image.Image) -> Image.Image:
    """Рисунок с белого фона: убрать белую кайму, поджать и затемнить край (кадры из видео уже
    почищены при нарезке)."""
    if not a.frames:
        return outlined(im)  # рендер 3D: свой тёмный контур
    if from_video(clip) or packed(clip):
        return im
    im = defringe(im)
    return choke(white_holes(im) if a.white_holes else im)


frames = {c: [clean(c, Image.open(p).convert("RGBA")) for p in sorted((src / c).glob("*.png"))]
          for c in clips}


# Свечение поз (keypose.py) — под телом: чистка края его не касается.
for c in clips:
    for i, p in enumerate(sorted((src / c / "glow").glob("*.png"))):
        frames[c][i] = Image.alpha_composite(Image.open(p).convert("RGBA"), frames[c][i].convert("RGBA"))


def top_pad(c, key="top_pad"):
    m = src / c / "meta.json"
    return json.loads(m.read_text()).get(key, 0) if m.exists() else 0


# Клипы с запасом сверху (крюк над головой): остальные кадры опускаем на тот же запас — общая система
# координат, ноги на одной линии.
# То же слева (смерч вокруг бойца): остальные кадры сдвигаем вправо на тот же запас.
PAD = max(top_pad(c) for c in clips)
PAD_L = max(top_pad(c, "left_pad") for c in clips)


def lowered(im, shift, right=0):
    can = Image.new("RGBA", (im.width + right, im.height + shift))
    can.paste(im, (right, shift))
    return can


if PAD or PAD_L:
    for c in clips:
        shift, right = PAD - top_pad(c), PAD_L - top_pad(c, "left_pad")
        if shift or right:
            frames[c] = [lowered(im, shift, right) for im in frames[c]]

# Общая рамка по всем кадрам.
union = None
for imgs in frames.values():
    for im in imgs:
        box = im.getbbox()
        if box:
            union = box if union is None else (
                min(union[0], box[0]), min(union[1], box[1]), max(union[2], box[2]), max(union[3], box[3]))
pad = 4
left, top, right, bottom = union[0] - pad, union[1] - pad, union[2] + pad, union[3] + pad
if a.center:
    mid = frames[clips[0]][0].width // 2
    half = max(mid - left, right - mid)
    left, right = mid - half, mid + half
crop_w, crop_h = right - left, bottom - top
# Где ноги: нижний непрозрачный ряд первого кадра ожидания, в долях высоты рамки снизу.
alpha = np.asarray(frames[clips[0]][0].crop((left, top, right, bottom)))[:, :, 3]
rows = np.nonzero(alpha.max(axis=1) > 32)[0]
foot = (crop_h - 1 - rows.max()) / crop_h
# Рост персонажа в кадре ожидания — от ног до макушки, в долях рамки.
stature = (rows.max() - rows.min()) / crop_h

scale = a.frame_h / crop_h
fw, fh = round(crop_w * scale), a.frame_h
cols = max(len(v) for v in frames.values())
cols = min(cols, a.cols) if a.cols else cols

def tile(im):
    return im.crop((left, top, right, bottom)).convert("RGBa").resize((fw, fh), Image.Resampling.LANCZOS).convert("RGBA")


units_dir = ROOT / "crates" / "game" / "assets" / "units"
meta, pages = {}, {}
if a.pages:
    # Свой лист у каждого клипа: в общий не влезли бы десятки кадров на клип.
    for old in (units_dir / UNIT).glob("*.png"):
        old.unlink()
    for c in clips:
        n = len(frames[c])
        cc = min(n, cols)
        rr = -(-n // cc)
        page = Image.new("RGBA", (fw * cc, fh * rr), (0, 0, 0, 0))
        for i, im in enumerate(frames[c]):
            page.paste(tile(im), ((i % cc) * fw, (i // cc) * fh))
        pages[c] = page
        meta[c] = {"row": 0, "frames": n, "sheet": f"units/{UNIT}/{c}.png", "columns": cc, "rows": rr}
    sheet = pages.get("idle", next(iter(pages.values())))
    rows_used = meta.get("idle", next(iter(meta.values())))["rows"]
    cols = meta.get("idle", next(iter(meta.values())))["columns"]
else:
    # Строка, с которой начинается клип: клип длиннее cols продолжается на следующей.
    starts, rows_used = {}, 0
    for c in clips:
        starts[c] = rows_used
        rows_used += -(-len(frames[c]) // cols)
    sheet = Image.new("RGBA", (fw * cols, fh * rows_used), (0, 0, 0, 0))
    for c in clips:
        r = starts[c]
        for i, im in enumerate(frames[c]):
            sheet.paste(tile(im), ((i % cols) * fw, (r + i // cols) * fh))
        meta[c] = {"row": r, "frames": len(frames[c])}
for c in clips:
    # Порядок показа кадров (painted_frames.py): повтор кадра — задержка.
    m = src / c / "meta.json"
    if m.exists() and "seq" in json.loads(m.read_text()):
        meta[c]["seq"] = json.loads(m.read_text())["seq"]
    # Своя длительность клипа (попадание из видео — дольше короткого рывка рига).
    if m.exists() and "seconds" in json.loads(m.read_text()):
        meta[c]["seconds"] = json.loads(m.read_text())["seconds"]
    if c in CLIP_FPS:
        # Частота из рендера (meta.json), иначе — запасная из CLIP_FPS.
        m = src / c / "meta.json"
        meta[c]["fps"] = round(json.loads(m.read_text()).get("fps", CLIP_FPS[c]), 1) if m.exists() else CLIP_FPS[c]
    if c == "idle":
        # отрезок длинного ожидания: туда и обратно, без шва; цикл из видео — по кругу (meta.json)
        m = src / c / "meta.json"
        meta[c]["pingpong"] = json.loads(m.read_text()).get("pingpong", True) if m.exists() else True
    elif c in CLIP_FPS and m.exists() and json.loads(m.read_text()).get("pingpong"):
        meta[c]["pingpong"] = True  # победа из ролика: отрезок туда и обратно

if a.pages:
    (units_dir / UNIT).mkdir(parents=True, exist_ok=True)
    for c, page in pages.items():
        page.save(units_dir / UNIT / f"{c}.png", optimize=True)
    (units_dir / f"{UNIT}.png").unlink(missing_ok=True)
    out = units_dir / UNIT / "idle.png"
else:
    out = units_dir / f"{UNIT}.png"
    out.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(out, optimize=True)

# Центр тела (доля ширины кадра, по средней части фигуры) и макушка (доля высоты снизу) в
# первом кадре стойки: по ним игра ставит полоски здоровья над бойцом.
idle_row = 0 if a.pages else meta.get("idle", next(iter(meta.values())))["row"]
alpha = np.asarray(sheet.crop((0, idle_row * fh, fw, idle_row * fh + fh)))[..., 3]
ys, xs = np.nonzero(alpha > 40)
mid = (ys > ys.min() + (ys.max() - ys.min()) * 0.25) & (ys < ys.min() + (ys.max() - ys.min()) * 0.6)
body = [round(float(np.median(xs[mid])) / fw, 3), round(1 - float(ys.min()) / fh, 3)]

data_path = ROOT / "data" / "animated.json"
data = json.loads(data_path.read_text()) if data_path.exists() else {}
# Отметки, поставленные руками (faces_left — рисунок смотрит влево), переживают пересборку.
kept = {k: v for k, v in data.get(UNIT, {}).items() if k == "faces_left"}
data[UNIT] = {
    **kept,
    "sheet": f"units/{UNIT}/idle.png" if a.pages else f"units/{UNIT}.png",
    "frame": [fw, fh],
    "columns": cols,
    "rows": rows_used,
    # Рост на поле в долях высоты модели и где ноги в кадре (доля снизу), чтобы ставить на слот.
    "height": round(a.height / stature, 3),
    "foot": round(foot, 4),
    "top": round(foot + stature, 4),
    "body": body,
    "clips": meta,
}
if a.center and UNIT in STANCE_X:
    # Голова в кадре стойки (доли ширины и высоты сверху) — для портретов make_ui.py.
    first = frames[clips[0]][0]
    x = left + STANCE_X[UNIT] * crop_w
    y = head_top(np.asarray(first)[..., 3], x)
    data[UNIT]["head"] = [round((x - left) / crop_w, 3), round((y - top) / crop_h, 3)]
lines = ["{"] + [f'  "{k}": {json.dumps(v, ensure_ascii=False)}' + ("," if i < len(data) - 1 else "")
                 for i, (k, v) in enumerate(data.items())] + ["}"]
data_path.write_text("\n".join(lines) + "\n")
print(f"{out.relative_to(ROOT)}: {cols}×{rows_used} кадров {fw}×{fh}; клипы {', '.join(clips)}")
