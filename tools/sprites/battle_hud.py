#!/usr/bin/env python3
"""Интерфейс боя: рисунки art/2d/ui_battle → crates/game/assets/ui/battle (и медальоны ui/hero_*, ui/skill_*).

  python3 tools/sprites/battle_hud.py          # всё, что уже нарисовано

Подсказки и очередь рисунков — art/2d/ui_battle/make_jobs.py. Нет портрета — временно ставится фигура героя.
"""
from pathlib import Path

import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
SRC, UI = ROOT / "art/2d/ui_battle", ROOT / "crates/game/assets/ui"
OUT = UI / "battle"
HEROES = "drake taras ren kaya mei borg lira sora tess iva yuna zara yarosh".split()
STATUS = "burn blind mark knocked regen empower fortify poison sunder taunt ward grabbed haste slow skip freed".split()
FACE = {}  # герой: (середина лица x, y, поперечник) в долях ширины портрета — для медальона
ZOOM = {}  # герой: какую долю ширины портрета берёт карточка
RING = 0.80  # внутренний край золотого кольца медальона (доля радиуса)


def cover(im, w, h, top=0.3):
    k = max(w / im.width, h / im.height)
    im = im.resize((round(im.width * k), round(im.height * k)), Image.Resampling.LANCZOS)
    x, y = (im.width - w) // 2, round((im.height - h) * top)
    return im.crop((x, y, x + w, y + h))


def disc(size, r, soft=1.0):
    big = Image.new("L", (size * 4, size * 4), 0)
    c = size * 2
    ImageDraw.Draw(big).ellipse([c - r * 4, c - r * 4, c + r * 4, c + r * 4], fill=255)
    return big.resize((size, size), Image.Resampling.LANCZOS)


def medal(picture, old):
    """Новая картинка в золотом кольце прежнего медальона."""
    size = old.width
    ring = old.copy()
    ring.putalpha(ImageChops.multiply(old.getchannel("A"), ImageChops.invert(disc(size, size / 2 * RING))))
    out = Image.new("RGBA", old.size)
    out.paste(cover(picture, size, size, 0.0).convert("RGBA"), (0, 0), disc(size, size / 2 * (RING + 0.04)))
    return Image.alpha_composite(out, ring)


def cells(im, cols, rows):
    """Клетки листа без разделительных линий: по 2.5% с краёв клетки отбрасываем."""
    w, h = im.width / cols, im.height / rows
    m = 0.03
    return [im.crop((round((c + m) * w), round((r + m) * h), round((c + 1 - m) * w), round((r + 1 - m) * h))) for r in range(rows) for c in range(cols)]


def cut(im):
    """Пурпурный фон → прозрачность, пурпурный отлив по краю убран."""
    a = np.asarray(im.convert("RGB")).astype(float)
    pink = np.minimum(a[..., 0], a[..., 2]) - a[..., 1]
    alpha = 1 - np.clip((pink - 40) / 150, 0, 1)
    rgb = (a - (1 - alpha[..., None]) * np.array([255, 0, 255])) / np.maximum(alpha[..., None], 0.08)
    rgb = rgb.clip(0, 255)
    extra = np.clip(np.minimum(rgb[..., 0], rgb[..., 2]) - rgb[..., 1] - 30, 0, None) * (alpha < 0.995)
    rgb[..., 0] -= extra
    rgb[..., 2] -= extra
    return Image.fromarray(np.dstack([rgb, alpha * 255]).round().astype(np.uint8), "RGBA")


def main():
    for d in ("portraits", "skills", "status"):
        (OUT / d).mkdir(parents=True, exist_ok=True)
    for h in HEROES:
        src = SRC / f"portraits/{h}.png"
        if src.exists():
            art = Image.open(src).convert("RGB")
            old = Image.open(UI / f"hero_{h}.png").convert("RGBA")
            x, y, d = FACE.get(h, (0.5, 0.40, 0.72))
            w = art.width
            face = art.crop(tuple(round(v) for v in ((x - d / 2) * w, (y - d / 2) * w, (x + d / 2) * w, (y + d / 2) * w)))
            medal(face, old).save(UI / f"hero_{h}.png", optimize=True)
        else:
            print("нет портрета:", h)
            fig = Image.open(UI / f"full_{h}.png").convert("RGBA")
            fig = fig.crop((0, 0, fig.width, round(fig.width * 1.1)))
            art = Image.new("RGBA", (480, 640), (28, 44, 84, 255))
            fig = fig.resize((480, round(fig.height * 480 / fig.width)))
            art.alpha_composite(fig, (0, 60))
            art = art.convert("RGB")
        if src.exists():  # карточка маленькая: лицо крупнее
            k = ZOOM.get(h, 0.74)
            w = art.width * k
            x0 = min(max((x - k / 2) * art.width, 0), art.width - w)
            y0 = max((y - 0.40 * k * 4 / 3) * art.width, 0)
            art = art.crop((round(x0), round(y0), round(x0 + w), round(y0 + w * 4 / 3)))
        cover(art, 480, 640).save(OUT / f"portraits/{h}.jpg", quality=90)
    for sheet in (SRC / "icons").glob("*.png"):
        team = sheet.stem.split("_")
        im = Image.open(sheet).convert("RGB")
        if sheet.stem == "status":
            for name, c in zip(STATUS, cells(im, 4, 4)):
                c = cover(c, 96, 96, 0.5).convert("RGBA")
                edge = Image.new("RGBA", (96, 96), (232, 196, 120, 255))
                edge.putalpha(disc(96, 47))
                edge.paste(c, (0, 0), disc(96, 43.5))
                edge.save(OUT / f"status/{name}.png", optimize=True)
            continue
        for i, c in enumerate(cells(im, 3, len(team))):
            name = f"{team[i // 3]}_{i % 3}"
            c = cover(c, 192, 192, 0.5)
            c.save(OUT / f"skills/{name}.jpg", quality=90)
            medal(c.resize((128, 128), Image.Resampling.LANCZOS), Image.open(UI / "skill_borg_0.png").convert("RGBA").resize((128, 128))).save(UI / f"skill_{name}.png", optimize=True)
    for kit in ("card", "plate"):
        if (SRC / f"kit/{kit}.png").exists():
            im = cut(Image.open(SRC / f"kit/{kit}.png"))
            im = im.crop(im.point(lambda v: v).getchannel("A").point(lambda v: 255 * (v > 40)).getbbox())
            im.thumbnail((720, 720), Image.Resampling.LANCZOS)
            im.save(OUT / f"{kit}.png", optimize=True)
            print(kit, im.size)
    if (SRC / "kit/parts.png").exists():
        parts = cut(Image.open(SRC / "kit/parts.png"))
        for name, box, width in (("hp_bar", (100, 100, 924, 330), 512), ("gauge", (20, 380, 1004, 640), 760), ("button", (220, 700, 425, 930), 160)):
            im = parts.crop(box)
            im = im.crop(im.getchannel("A").point(lambda v: 255 * (v > 40)).getbbox())
            im = im.resize((width, round(im.height * width / im.width)), Image.Resampling.LANCZOS)
            im.save(OUT / f"{name}.png", optimize=True)
            print(name, im.size)
        # Включённая кнопка: стекло светится янтарём.
        glow = Image.new("RGBA", im.size, (255, 176, 58, 255))
        lit = Image.composite(Image.blend(im, glow, 0.62), im, disc(im.width, im.width * 0.29).resize(im.size).filter(ImageFilter.GaussianBlur(1.5)))
        lit.putalpha(im.getchannel("A"))
        lit.save(OUT / "button_on.png", optimize=True)


main()
