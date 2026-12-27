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
FOES = [["imperial_marine", "imperial_gunner", "aeromancer", "archive_guardian", "scavenger", "rust_automaton", "diver_marine", "mist_hound", "cloud_jelly"],
        ["storm_ray", "storm_leviathan", "deep_eel", "kraken_tentacle", "mother_of_depths", "clan_raider", "clan_gunner", "silver_guard", "imperial_duelist"],
        ["severin", "vale", "war_automaton", "vale_marine", "flagship_gunner", "imperial_alchemist", "heart_guardian", "heart_spark", "storm_wisp"],
        ["thunder_eel", "storm_hound", "cloud_wraith", "hydra_head", "storm_hydra"]]
# Лицо врага в клетке листа: середина x, y и поперечник (доли клетки).
FOCUS = {"imperial_marine": (0.54, 0.47, 0.66), "imperial_gunner": (0.55, 0.40, 0.66), "aeromancer": (0.52, 0.38, 0.62), "archive_guardian": (0.66, 0.36, 0.56),
         "scavenger": (0.66, 0.40, 0.60), "rust_automaton": (0.54, 0.34, 0.62), "diver_marine": (0.53, 0.42, 0.78), "mist_hound": (0.72, 0.46, 0.56), "cloud_jelly": (0.55, 0.42, 0.82),
         "storm_ray": (0.70, 0.62, 0.60), "storm_leviathan": (0.70, 0.55, 0.60), "deep_eel": (0.69, 0.45, 0.62), "kraken_tentacle": (0.50, 0.50, 0.90), "mother_of_depths": (0.55, 0.45, 0.70),
         "clan_raider": (0.66, 0.32, 0.60), "clan_gunner": (0.40, 0.42, 0.66), "silver_guard": (0.55, 0.42, 0.66), "imperial_duelist": (0.50, 0.42, 0.62),
         "severin": (0.48, 0.38, 0.66), "vale": (0.50, 0.36, 0.64), "war_automaton": (0.56, 0.40, 0.72), "vale_marine": (0.50, 0.42, 0.66), "flagship_gunner": (0.48, 0.34, 0.66),
         "imperial_alchemist": (0.60, 0.36, 0.68), "heart_guardian": (0.52, 0.34, 0.62), "heart_spark": (0.52, 0.50, 0.72), "storm_wisp": (0.55, 0.40, 0.80),
         "thunder_eel": (0.62, 0.46, 0.70), "storm_hound": (0.62, 0.52, 0.72), "cloud_wraith": (0.60, 0.34, 0.60), "hydra_head": (0.58, 0.50, 0.74), "storm_hydra": (0.50, 0.38, 0.76)}
# Кольца очереди ходов на листе kit/turns: середина просвета и половина рамки (доли листа), ширина в игре.
RINGS = {"ring_now": (0.1967, 0.5005, 0.1915, 260), "ring_ally": (0.5114, 0.5005, 0.1420, 150), "ring_foe": (0.8121, 0.5005, 0.1420, 150)}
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
    for d in ("portraits", "skills", "status", "faces"):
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
            cover(face, 144, 144, 0.0).save(OUT / f"faces/{h}.jpg", quality=90)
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
    for n, team in enumerate(FOES):  # враги: лица для очереди ходов и медальоны для карт и книг
        sheet = SRC / f"enemies/{n}.png"
        grid = cells(Image.open(sheet).convert("RGB"), 3, 3 if len(team) == 9 else 2) if sheet.exists() else []
        for i, foe in enumerate(team):
            old = Image.open(UI / f"unit_{foe}.png").convert("RGBA")
            face = grid[i] if grid else old.convert("RGB").crop((22, 22, old.width - 22, old.height - 22))
            if grid:
                x, y, d = FOCUS.get(foe, (0.5, 0.42, 0.72))
                w, h = face.size
                x, y = (min(max(v, d / 2), 1 - d / 2) for v in (x, y))
                face = face.crop((round((x - d / 2) * w), round((y - d / 2) * h), round((x + d / 2) * w), round((y + d / 2) * h)))
            face = face.point(lambda v: round(255 * (v / 255) ** 0.72))  # тёмный фон врагов: в мелком кружке лицо светлее
            cover(face, 144, 144, 0.3).save(OUT / f"faces/{foe}.jpg", quality=90)
            if grid:
                medal(face, old).save(UI / f"unit_{foe}.png", optimize=True)
    if (SRC / "kit/turns.png").exists():
        turns = cut(Image.open(SRC / "kit/turns.png"))
        rail = turns.crop((0, 0, turns.width, round(turns.height * 0.28)))
        rail = rail.crop(rail.getchannel("A").point(lambda v: 255 * (v > 40)).getbbox())
        rail.resize((960, round(rail.height * 960 / rail.width)), Image.Resampling.LANCZOS).save(OUT / "rail.png", optimize=True)
        for name, (x, y, half, width) in RINGS.items():
            im = turns.crop(tuple(round(v * turns.width) for v in (x - half, y - half, x + half, y + half)))
            if name == "ring_now":  # соседнее кольцо попадает в рамку справа
                im.paste((0, 0, 0, 0), (round(im.width * 0.90), 0, im.width, im.height))
            im = im.resize((width, width), Image.Resampling.LANCZOS)
            im.save(OUT / f"{name}.png", optimize=True)
            if name == "ring_now":  # ход врага: золото — в тёмное железо, кристаллы — красные
                a = np.asarray(im).astype(float)
                light = a[..., :3].mean(-1, keepdims=True)
                gem = np.clip((a[..., 2:3] - a[..., 0:1]) / 40, 0, 1)
                iron = light * np.array([0.78, 0.56, 0.60])
                a[..., :3] = iron * (1 - gem) + np.stack([light[..., 0] * 1.25, light[..., 0] * 0.28, light[..., 0] * 0.25], -1) * gem
                Image.fromarray(a.clip(0, 255).astype(np.uint8), "RGBA").save(OUT / "ring_now_foe.png", optimize=True)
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
