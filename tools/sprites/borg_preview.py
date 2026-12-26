#!/usr/bin/env python3
"""Показ клипов куклы Борга как в бою: враг, след крюка, пыль, вспышки → art/2d/borg/puppet/<клип>.webp и show.html.

  python3 tools/sprites/borg_preview.py idle attack skill ult

Кадры рендерит tools/blender/borg_puppet.py; рядом с ними meta.json с путём крюка.
Координаты — пиксели рисунка Борга (1512×2688), как в кукле.
"""
import json
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageEnhance, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
PUPPET = ROOT / "art/2d/borg/puppet"
VFX = ROOT / "crates/game/assets/fx/vfx"
VIEW = (-1000, -640, 3400, 2560)
K = 0.3
SIZE = (round((VIEW[2] - VIEW[0]) * K), round((VIEW[3] - VIEW[1]) * K))
FLOOR = 2290
ENEMY = 2700
TITLES = {"idle": "Стойка", "attack": "Абордажный крюк", "skill": "Таран", "ult": "Стальная воля",
          "hit": "Попадание", "death": "Поражение", "victory": "Победа"}
FIGHT = ("attack", "skill", "ult")  # здесь есть враг


def at(x, y):
    return (x - VIEW[0]) * K, (y - VIEW[1]) * K


def ramp(t, *points):
    return float(np.interp(t, [p[0] for p in points], [p[1] for p in points]))


def backdrop():
    h = SIZE[1]
    y = np.linspace(0, 1, h)[:, None, None]
    sky = np.array([58, 104, 160]) * (1 - y) + np.array([214, 178, 160]) * y
    im = Image.fromarray(np.broadcast_to(sky, (h, SIZE[0], 3)).astype(np.uint8), "RGB").convert("RGBA")
    d = ImageDraw.Draw(im)
    top = at(0, 1960)[1]
    d.rectangle([0, top, SIZE[0], h], fill=(112, 76, 52, 255))
    for i in range(12):
        yy = top + (h - top) * (i / 12) ** 1.3
        d.line([(0, yy), (SIZE[0], yy)], fill=(84, 56, 40, 255), width=2)
    d.line([(0, top), (SIZE[0], top)], fill=(214, 170, 96, 255), width=5)
    return im


def put(canvas, im, x, y, height, alpha=1.0, turn=0.0, stretch=1.0):
    """Картинка центром в точку, высота — в px рисунка."""
    if alpha <= 0.01 or height <= 4:
        return
    h = max(2, round(height * K))
    im = im.resize((max(2, round(im.width * h / im.height * stretch)), h), Image.Resampling.LANCZOS)
    if turn:
        im = im.rotate(turn, expand=True, resample=Image.Resampling.BICUBIC)
    if alpha < 1:
        im.putalpha(im.getchannel("A").point(lambda a: int(a * alpha)))
    cx, cy = at(x, y)
    paste(canvas, im, round(cx - im.width / 2), round(cy - im.height / 2))


def paste(canvas, im, x, y):
    layer = Image.new("RGBA", canvas.size)
    layer.paste(im, (x, y))
    canvas.alpha_composite(layer)


def shadow(canvas, x, w):
    layer = Image.new("RGBA", canvas.size)
    cx, cy = at(x, FLOOR)
    ImageDraw.Draw(layer).ellipse([cx - w * K, cy - 60 * K, cx + w * K, cy + 60 * K], fill=(20, 10, 14, 110))
    canvas.alpha_composite(layer.filter(ImageFilter.GaussianBlur(6)))


def trail(canvas, track, i, near):
    """След острия: сужающаяся лента по последним положениям, сглаженная между кадрами."""
    pts = []
    for j in range(max(0, i - 4), i + 1):
        pts.append(track[j]["blade"])
    if len(pts) < 3:
        return
    p = np.array(pts, float)
    n = np.linspace(0, len(p) - 1, 40)
    # Гладкая кривая через точки (Кэтмулл — Ром).
    q = np.vstack([2 * p[0] - p[1], p, 2 * p[-1] - p[-2]])
    k = np.minimum(n.astype(int), len(p) - 2)
    u = (n - k)[:, None]
    a, b, c, d = q[k], q[k + 1], q[k + 2], q[k + 3]
    s = 0.5 * (2 * b + (c - a) * u + (2 * a - 5 * b + 4 * c - d) * u**2 + (3 * b - a - 3 * c + d) * u**3)
    if np.linalg.norm(np.diff(s, axis=0), axis=1).sum() < 500:
        return
    layer = Image.new("RGBA", canvas.size)
    dr = ImageDraw.Draw(layer)
    for m in range(len(s) - 1):
        f = m / len(s)
        w = max(1, round(150 * K * f))
        dr.line([at(*s[m]), at(*s[m + 1])], fill=(206, 240, 255, int((150 if near else 80) * f)), width=w)
    canvas.alpha_composite(layer.filter(ImageFilter.GaussianBlur(2)))


def main():
    fx = {n: Image.open(VFX / f"{n}.png").convert("RGBA") for n in ("impact", "smoke", "ult_burst", "chain_front", "chain_back")}
    marine = Image.open(ROOT / "crates/game/assets/units/imperial_marine.png").convert("RGBA")
    marine = [marine.crop((0, 384 * r, 292, 384 * (r + 1))).transpose(Image.Transpose.FLIP_LEFT_RIGHT) for r in (0, 2)]
    bg = backdrop()
    for clip in sys.argv[1:]:
        src = PUPPET / "render" / clip
        meta = json.loads((src / "meta.json").read_text())
        track, fps, view = meta["track"], meta["fps"], meta["view"]
        files = sorted(src.glob("f*.png"))
        out, ghosts = [], []
        for i, path in enumerate(files):
            t = i / fps
            borg = Image.open(path).convert("RGBA")
            borg = borg.resize((round(borg.width * K / meta["scale"]), round(borg.height * K / meta["scale"])), Image.Resampling.LANCZOS)
            ghosts.append(borg)
            c = bg.copy()
            run, hit, shake = 0.0, 9.0, 0.0
            if clip == "skill":  # разбег к врагу и назад — в игре это делает бой
                k = ramp(t, (0.22, 0), (0.72, 1), (1.02, 1), (1.40, 0))
                run, hit = 1080 * k * k * (3 - 2 * k), t - 0.72
            elif clip == "attack":
                hit = t - 0.73
            elif clip == "ult":
                hit = t - 0.60
            if 0 <= hit < 0.2 and clip in FIGHT:
                shake = 26 * (1 - hit / 0.2) * math.cos(hit * 90)
            if clip in FIGHT:
                hurt = 0 <= hit < 0.45
                push = {"skill": 420, "attack": -150, "ult": 90}[clip] * ramp(hit, (0, 0), (0.12, 1), (0.8, 0)) if hit > 0 else 0
                shadow(c, ENEMY + push, 260)
                m = marine[1 if hurt else 0]
                if 0 <= hit < 0.07:
                    m = ImageEnhance.Brightness(m).enhance(2.2)
                fly = 420 * math.sin(math.pi * min(hit / 0.45, 1)) if clip == "skill" and hit > 0 else 0
                put(c, m, ENEMY + push, FLOOR - 640 - fly, 1330, turn=-9 * hurt - fly * 0.06)
            shadow(c, 740 + run - (150 if clip == "death" and t > 0.9 else 0), 1150 if clip == "death" and t > 0.9 else 620)
            rings = ramp(t, (1.2, 0), (1.36, 1), (1.99, 1)) if clip == "ult" else 0
            if rings:
                for y, turn in ((1130, 24), (1370, -24)):
                    put(c, fx["chain_back"], 770, y - 110, 270 * (1.6 - 0.6 * rings), rings, turn)
            if clip == "ult" and 1.36 <= t < 1.75:  # рёв: волна от Борга
                a = (t - 1.36) / 0.39
                put(c, fx["ult_burst"], 780, 1250, 900 + 2400 * a, 0.8 * (1 - a), 40 * a)
            glow = track[i]["glow"]
            if glow > 0.02:  # стальной отблеск вокруг силуэта
                halo = Image.new("RGBA", borg.size, (120, 215, 255, 0))
                halo.putalpha(borg.getchannel("A").filter(ImageFilter.MaxFilter(9)).filter(ImageFilter.GaussianBlur(9)).point(lambda a: int(a * 0.85 * glow)))
                paste(c, halo, *map(round, at(view[0] + run, view[1])))
            if clip == "skill" and 0.36 < t < 0.76:  # послеобразы разгона
                for back in (3, 2, 1):
                    if i - back >= 0:
                        ghost = ghosts[i - back].copy()
                        ghost.putalpha(ghost.getchannel("A").point(lambda a, b=back: int(a * 0.30 / b)))
                        k0 = ramp(t - back / fps, (0.22, 0), (0.72, 1), (1.02, 1), (1.40, 0))
                        paste(c, ghost, *map(round, at(view[0] + 1080 * k0 * k0 * (3 - 2 * k0), view[1])))
            if (clip == "attack" and t < 0.5) or track[i]["spin"]:
                trail(c, track, i, track[i]["near"])
            paste(c, borg, *map(round, at(view[0] + run, view[1])))
            if rings:
                for y, turn in ((1130, 24), (1370, -24)):
                    put(c, fx["chain_front"], 770, y + 110, 270 * (1.6 - 0.6 * rings), rings, turn)
            if clip == "skill":
                for born, x in ((0.24, 300), (0.34, 420), (0.44, 700), (0.54, 1080), (0.64, 1450), (0.72, 1900), (0.74, 1500)):
                    a = t - born
                    if 0 <= a < 0.5:
                        put(c, fx["smoke"], x - 260 * a, FLOOR - 60 - 220 * a, 260 + 620 * a, 0.75 * (1 - a / 0.5))
            if clip in FIGHT and 0 <= hit < 0.24:
                put(c, fx["impact"], ENEMY - 150, 1450, 700 + 2200 * hit, 1 - hit / 0.24, 30)
            if clip == "death":  # грохот падения: пыль в обе стороны
                for side in (-1, -0.45, 0.35, 0.9):
                    a = t - 0.97
                    if 0 <= a < 0.6:
                        put(c, fx["smoke"], 560 + side * (700 + 700 * a), FLOOR - 80 - 160 * a, 320 + 520 * a, 0.8 * (1 - a / 0.6))
                if 0.97 <= t < 1.17:
                    shake = 30 * (1 - (t - 0.97) / 0.2) * math.cos((t - 0.97) * 90)
            if clip == "hit" and t < 0.22:
                put(c, fx["impact"], 1080, 1200, 800 + 2200 * t, 1 - t / 0.22, 30)
            if shake:
                moved = bg.copy()
                paste(moved, c, round(shake * K), round(shake * K * 0.6))
                c = moved
            out.append(c.convert("RGB"))
        if clip not in ("idle", "victory"):  # пауза между повторами
            out += [out[-1]] * round(fps * 0.5)
        dst = PUPPET / f"{clip}.webp"
        out[0].save(dst, save_all=True, append_images=out[1:], duration=round(1000 / fps), loop=0, quality=86)
        print(dst.relative_to(ROOT), len(out), "кадров")
    cards = "".join(f"<figure><img src='{c}.webp'><figcaption>{t}</figcaption></figure>" for c, t in TITLES.items() if (PUPPET / f"{c}.webp").exists())
    (PUPPET / "show.html").write_text(
        "<!doctype html><meta charset=utf-8><title>Борг — анимации</title><style>body{margin:0;background:#16202e;color:#f3e6c8;"
        "font:600 20px sans-serif;display:grid;grid-template-columns:1fr 1fr 1fr;gap:14px;padding:14px}figure{margin:0;text-align:center}"
        f"img{{width:100%;border-radius:10px}}figcaption{{padding:6px}}</style>{cards}")


if __name__ == "__main__":
    main()
