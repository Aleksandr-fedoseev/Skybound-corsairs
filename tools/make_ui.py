#!/usr/bin/env python3
"""Детали интерфейса: crates/game/assets/ui/*.png и медальоны героев.

Пока нет рисованных деталей (промпты — .studioigor/UI_KIT.md), рисует временные
в той же палитре: дерево, латунь, пергамент. Готовая картинка с тем же именем файла
просто заменяет временную — код не меняется. Если в assets/ui_src/ лежит файл с таким
же именем, скрипт берёт его, а не рисует.

Медальоны героев: портрет из рисованной позы (units/<id>.png, первый кадр) на круге
цвета стихии и в кольце редкости.

Запуск из корня репозитория: python3 tools/make_ui.py
"""

import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

OUT = Path("crates/game/assets/ui")
SRC = Path("assets/ui_src")
UNITS = Path("crates/game/assets/units")
FONT = "crates/game/assets/fonts/Rubik-ExtraBold.ttf"
rng = np.random.default_rng(11)

WOOD_DARK = (58, 36, 22)
WOOD = (96, 62, 38)
BRASS = (201, 151, 63)
BRASS_DARK = (120, 82, 28)
PARCHMENT = (236, 220, 186)
INK = (70, 48, 30)

ELEMENT = {
    "wind": (115, 217, 158),
    "lightning": (178, 140, 255),
    "powder": (255, 153, 71),
    "steel": (158, 173, 191),
    "mist": (204, 224, 250),
}
# Кольцо медальона: у героев одно на всех (редкостей нет, решение №77), у врагов — красное.
RARITY = {"HERO": (226, 178, 84), "ENEMY": (205, 70, 58)}


def noise(w, h, blur=1.5, scale=1.0):
    n = rng.normal(0, 1, (h, w))
    img = Image.fromarray(((n - n.min()) / (np.ptp(n) + 1e-9) * 255).astype(np.uint8))
    return np.asarray(img.filter(ImageFilter.GaussianBlur(blur))).astype(float) / 255 * scale


def wood(w, h):
    """Доски: вертикальные полосы-волокна и стыки."""
    grain = noise(w, h * 4, 2).reshape(h * 4, w)[::4]
    stripes = np.sin(np.linspace(0, 40, w))[None, :] * 0.08
    base = np.array(WOOD, float)[None, None, :]
    dark = np.array(WOOD_DARK, float)[None, None, :]
    t = np.clip(grain * 0.8 + stripes + 0.2, 0, 1)[:, :, None]
    rgb = dark * (1 - t) + base * t
    for x in range(0, w, 48):
        rgb[:, x : x + 2] *= 0.55
    return rgb


def finish(rgb, alpha=None):
    rgb = np.clip(rgb, 0, 255).astype(np.uint8)
    im = Image.fromarray(rgb, "RGB").convert("RGBA")
    if alpha is not None:
        im.putalpha(Image.fromarray(alpha.astype(np.uint8)))
    return im


def rounded_mask(w, h, r):
    m = Image.new("L", (w, h), 0)
    ImageDraw.Draw(m).rounded_rectangle((0, 0, w - 1, h - 1), r, fill=255)
    return m


def brass_border(im, width, r):
    d = ImageDraw.Draw(im)
    w, h = im.size
    d.rounded_rectangle((1, 1, w - 2, h - 2), r, outline=BRASS_DARK, width=width + 2)
    d.rounded_rectangle((3, 3, w - 4, h - 4), r - 2, outline=BRASS, width=width)
    d.rounded_rectangle((3 + width, 3 + width, w - 4 - width, h - 4 - width), max(r - width, 2), outline=(240, 205, 120), width=1)
    for cx, cy in [(12, 12), (w - 13, 12), (12, h - 13), (w - 13, h - 13)]:
        d.ellipse((cx - 5, cy - 5, cx + 5, cy + 5), fill=BRASS_DARK)
        d.ellipse((cx - 3, cy - 4, cx + 3, cy + 2), fill=(250, 220, 140))
    return im


def panel():
    w = h = 192
    im = finish(wood(w, h))
    im.putalpha(rounded_mask(w, h, 18))
    return brass_border(im, 4, 18)


def parchment(w=128, h=128):
    n = noise(w, h, 3)
    base = np.array(PARCHMENT, float)
    rgb = base[None, None, :] * (0.88 + n[:, :, None] * 0.18)
    yy, xx = np.mgrid[0:h, 0:w]
    edge = np.minimum.reduce([xx, yy, w - 1 - xx, h - 1 - yy]).astype(float)
    rgb *= (0.78 + 0.22 * np.clip(edge / 14, 0, 1))[:, :, None]
    im = finish(rgb)
    im.putalpha(rounded_mask(w, h, 12))
    d = ImageDraw.Draw(im)
    d.rounded_rectangle((1, 1, w - 2, h - 2), 12, outline=(150, 110, 70), width=2)
    return im


def button(top, bottom, outline, w=192, h=64, inner=None, corner_accent=None, alpha=255):
    """Плоско-сатиновая табличка со скошенными углами и тонкой металлической рамкой (4× AA)."""
    s = 4
    W, H = w * s, h * s
    cut = 6 * s

    def chamfer_pts(inset):
        c = max(cut - int(inset * 0.5), 2 * s)
        x0, y0, x1, y1 = inset, inset, W - 1 - inset, H - 1 - inset
        return [
            (x0 + c, y0), (x1 - c, y0),
            (x1, y0 + c), (x1, y1 - c),
            (x1 - c, y1), (x0 + c, y1),
            (x0, y1 - c), (x0, y0 + c),
        ]

    # Маска внешнего контура.
    outer_mask = Image.new("L", (W, H), 0)
    ImageDraw.Draw(outer_mask).polygon(chamfer_pts(0), fill=alpha)

    # Вертикальный сатиновый градиент с едва заметной штриховкой металла.
    t = np.linspace(0, 1, H)[:, None, None]
    # Лёгкая S-кривая для благородного матового сатина без «леденцового» блика.
    t = t * 0.85 + (t ** 1.4) * 0.15
    rgb = np.array(top, float) * (1 - t) + np.array(bottom, float) * t
    rgb = np.repeat(rgb, W, axis=1)
    # Лёгкая горизонтальная текстура матового металла.
    rng = np.random.default_rng(17)
    grain = rng.normal(0.0, 1.3, (H, 1, 1))
    rgb = np.clip(rgb + grain, 0, 255)
    im = Image.fromarray(rgb.astype(np.uint8), "RGB").convert("RGBA")
    im.putalpha(outer_mask)

    overlay = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(overlay)

    # Тонкая тёмная тень по нижней внутренней кромке и лёгкий верхний отсвет (сатин, не глянец).
    hi = inner if inner is not None else (255, 244, 212, 72)
    pts_in = chamfer_pts(3 * s)
    # Верхняя грань — деликатный светлый блик.
    d.line([pts_in[7], pts_in[0], pts_in[1], pts_in[2]], fill=hi, width=s)
    # Нижняя грань — мягкое углубление.
    d.line([pts_in[2], pts_in[3], pts_in[4], pts_in[5], pts_in[6]], fill=(10, 14, 24, 95), width=int(1.5 * s))

    # Тонкий тёмный разделитель внутри внешней металлической рамки.
    pts_groove = chamfer_pts(2 * s)
    d.polygon(pts_groove, outline=(14, 16, 24, 150), width=s)

    # Чёткая внешняя металлическая рамка (~2px в 1×).
    pts_out = chamfer_pts(0)
    d.polygon(pts_out, outline=(*outline, 255), width=2 * s)
    # Внутренняя тонкая световая грань рамки.
    pts_rim = chamfer_pts(int(1.2 * s))
    rim_hi = tuple(min(255, int(c * 1.12)) for c in outline)
    d.line([pts_rim[7], pts_rim[0], pts_rim[1], pts_rim[2]], fill=(*rim_hi, 175), width=max(1, s // 2))

    # Опциональные эфирные бирюзовые уголки (для Капитанского уровня).
    if corner_accent is not None:
        r = int(2.6 * s)
        for cx, cy in [
            (cut // 2 + s, cut // 2 + s),
            (W - 1 - cut // 2 - s, cut // 2 + s),
            (W - 1 - cut // 2 - s, H - 1 - cut // 2 - s),
            (cut // 2 + s, H - 1 - cut // 2 - s),
        ]:
            d.polygon(
                [(cx, cy - r), (cx + r, cy), (cx, cy + r), (cx - r, cy)],
                fill=(*corner_accent, 235),
            )

    im = Image.alpha_composite(im, overlay)
    return im.resize((w, h), Image.LANCZOS)


def make_buttons():
    """Новый плоский сатиновый набор кнопок (9-slice, 192×64)."""
    OUT.mkdir(parents=True, exist_ok=True)
    specs = {
        # Основная золотая (Корсарский / В бой / Подняться / Забрать).
        "button.png": button(
            (204, 148, 68),
            (138, 88, 30),
            (242, 206, 122),
            inner=(255, 240, 196, 85),
        ),
        "button_pressed.png": button(
            (162, 112, 46),
            (110, 68, 22),
            (214, 176, 98),
            inner=(255, 230, 175, 45),
        ),
        # Вторичная тёмно-синяя сатиновая (Назад / Архив / Сменить соперников).
        "button_dark.png": button(
            (40, 62, 98),
            (22, 36, 62),
            (206, 170, 96),
            inner=(140, 182, 245, 65),
        ),
        # Спокойная неактивная (графит без золотой рамки).
        "button_off.png": button(
            (64, 72, 86),
            (44, 50, 62),
            (112, 122, 140),
            inner=(160, 172, 192, 40),
            alpha=235,
        ),
        # Матросский уровень Таверны: холодная морская сталь + серебряно-латунный кант.
        "button_sailor.png": button(
            (46, 72, 106),
            (25, 42, 68),
            (178, 194, 212),
            inner=(176, 212, 255, 72),
        ),
        # Капитанский уровень Таверны: сияющее небесное золото + бирюзовые эфирные уголки.
        "button_captain.png": button(
            (224, 178, 82),
            (166, 116, 36),
            (252, 228, 148),
            inner=(255, 248, 214, 105),
            corner_accent=(104, 228, 255),
        ),
        # Вкладки и боковые кнопки HUD: единый плоский сатин без 3D-глянца.
        "tab_on.png": button(
            (214, 146, 52),
            (158, 92, 24),
            (250, 216, 128),
            inner=(255, 244, 200, 92),
        ),
        "tab_off.png": button(
            (24, 38, 64),
            (13, 22, 40),
            (196, 160, 86),
            inner=(120, 162, 226, 52),
            alpha=236,
        ),
    }
    for name, im in specs.items():
        im.save(OUT / name)
        print("  ", name, im.size)


def plank(w=512, h=64):
    im = finish(wood(w, h) * 1.05)
    im.putalpha(rounded_mask(w, h, 10))
    d = ImageDraw.Draw(im)
    d.rounded_rectangle((1, 1, w - 2, h - 2), 10, outline=BRASS_DARK, width=3)
    for x in (16, w - 17):
        for y in (14, h - 15):
            d.ellipse((x - 4, y - 4, x + 4, y + 4), fill=BRASS)
    return im


def tab(on):
    return button((214, 150, 60), (150, 92, 28), BRASS) if on else button((70, 52, 38), (44, 30, 20), (120, 95, 60))


def icon(kind, size=64):
    im = Image.new("RGBA", (size * 4, size * 4), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    s = size * 4
    if kind in ("silver", "doubloons"):
        face, rim = ((215, 222, 232), (130, 140, 155)) if kind == "silver" else ((246, 200, 80), (150, 100, 20))
        d.ellipse((s * .1, s * .1, s * .9, s * .9), fill=rim)
        d.ellipse((s * .17, s * .15, s * .83, s * .82), fill=face)
        d.ellipse((s * .35, s * .33, s * .65, s * .63), outline=rim, width=s // 28)
    elif kind == "planks":
        for i, y in enumerate((.18, .42, .66)):
            d.rounded_rectangle((s * .08, s * y, s * .92, s * (y + .2)), s // 20, fill=(176 - i * 15, 118 - i * 10, 70), outline=(90, 58, 30), width=s // 40)
    elif kind == "ether":
        d.polygon([(s * .5, s * .06), (s * .82, s * .55), (s * .5, s * .94), (s * .18, s * .55)], fill=(95, 211, 201), outline=(30, 120, 115))
        d.ellipse((s * .38, s * .3, s * .5, s * .45), fill=(220, 255, 250))
    elif kind == "journals":
        d.rounded_rectangle((s * .16, s * .12, s * .84, s * .88), s // 16, fill=(140, 52, 40), outline=(70, 25, 20), width=s // 30)
        d.rectangle((s * .22, s * .14, s * .3, s * .86), fill=(236, 220, 186))
        d.rectangle((s * .42, s * .3, s * .74, s * .38), fill=(242, 193, 78))
    elif kind == "charts":
        d.rounded_rectangle((s * .12, s * .2, s * .88, s * .8), s // 14, fill=PARCHMENT, outline=(150, 110, 70), width=s // 30)
        d.line((s * .25, s * .62, s * .45, s * .4, s * .6, s * .55, s * .78, s * .32), fill=(160, 60, 40), width=s // 28)
        d.ellipse((s * .72, s * .26, s * .82, s * .36), fill=(160, 60, 40))
    elif kind == "supplies":
        # Мешок с провиантом, перевязанный бечёвкой.
        d.ellipse((s * .16, s * .3, s * .84, s * .94), fill=(196, 150, 92), outline=(110, 72, 36), width=s // 26)
        d.polygon([(s * .34, s * .34), (s * .5, s * .1), (s * .66, s * .34)], fill=(196, 150, 92), outline=(110, 72, 36))
        d.rectangle((s * .34, s * .3, s * .66, s * .37), fill=(150, 60, 40))
        d.ellipse((s * .3, s * .52, s * .46, s * .66), fill=(226, 190, 128))
    elif kind == "details":
        d.ellipse((s * .14, s * .14, s * .86, s * .86), fill=(150, 160, 175), outline=(80, 88, 100), width=s // 24)
        for k in range(8):
            a = k * np.pi / 4
            x, y = s * .5 + np.cos(a) * s * .4, s * .5 + np.sin(a) * s * .4
            d.ellipse((x - s * .08, y - s * .08, x + s * .08, y + s * .08), fill=(150, 160, 175))
        d.ellipse((s * .36, s * .36, s * .64, s * .64), fill=(60, 66, 76))
    return im.resize((size, size), Image.LANCZOS)


def portrait_crop(hero, anim):
    """Голова и плечи: из парадного образа (art/2d/<id>/design.png, не в git) или первого кадра позы."""
    art = Path("art/2d") / hero / "design.png"
    if art.exists():
        sys.path.insert(0, str(Path(__file__).parent / "sprites"))
        from heads import HEAD_X, head_top
        from painted_frames import cutout

        im = cutout(art)
        x0, _, _, y1 = im.getbbox()
        cx = round(HEAD_X[hero] * im.width)
        y0 = head_top(np.asarray(im)[:, :, 3], cx)
        side = int((y1 - y0) * 0.36)
        left, top = cx - side // 2, y0 - side // 12
        return im.crop((left, top, left + side, top + side))
    info = anim.get(hero)
    path = UNITS / f"{hero}.png"
    if not info or not path.exists():
        return None
    sheet = Image.open(path).convert("RGBA")
    fw, fh = info["frame"]
    frame = sheet.crop((0, 0, fw, fh))
    box = frame.getbbox()
    if not box:
        return None
    x0, y0, x1, y1 = box
    if "head" in info:
        # Голова отмечена (рядом с ней оружие, см. tools/sprites/heads.py).
        cx, y0 = round(info["head"][0] * fw), round(info["head"][1] * fh)
        sys.path.insert(0, str(Path(__file__).parent / "sprites"))
        from heads import FACE

        side = int((y1 - y0) * FACE.get(hero, 0.36))
        left = cx - side // 2
        return frame.crop((left, y0 - side // 12, left + side, y0 - side // 12 + side))
    height = y1 - y0
    side = int(height * 0.36)
    # Центр головы — по непрозрачным пикселям верхней части фигуры.
    top = np.asarray(frame.crop((x0, y0, x1, y0 + side // 2)))[:, :, 3] > 40
    cols = np.where(top.any(axis=0))[0]
    cx = x0 + (int(cols.mean()) if len(cols) else (x1 - x0) // 2)
    left = cx - side // 2
    return frame.crop((left, y0 - side // 12, left + side, y0 - side // 12 + side))


# Враги-существа (не гуманоиды), которых нужно показывать целиком, а не резать верхние 42%.
CREATURE_UNITS = {
    "cloud_jelly",
    "cloud_wraith",
    "storm_ray",
    "storm_leviathan",
    "storm_wisp",
    "kraken_tentacle",
    "rust_automaton",
    "war_automaton",
    "archive_guardian",
    "storm_hydra",
    "deep_eel",
    "mist_hound",
    "mother_of_depths",
}


def enemy_face(unit, anim):
    """Враг для медальона: существа целиком (широкие — с акцентом на перед/голову), гуманоиды — голова и плечи."""
    info = anim.get(unit)
    path = UNITS / f"{unit}.png"
    if not info or not path.exists():
        return None
    fw, fh = info["frame"]
    frame = Image.open(path).convert("RGBA").crop((0, 0, fw, fh))
    bb = frame.getbbox()
    if not bb:
        return None
    frame = frame.crop(bb)
    w, h = frame.size
    if unit in CREATURE_UNITS or w > h * 0.9:
        if w > h * 1.35:
            # Широкие существа (угорь, ищейка, Мать глубин, скат): головы смотрят вправо — берём крупный квадрат справа.
            side = int(max(h * 1.05, w * 0.62))
            square = Image.new("RGBA", (side, side), (0, 0, 0, 0))
            crop_w = min(w, side)
            part = frame.crop((w - crop_w, 0, w, h))
            square.alpha_composite(part, ((side - crop_w) // 2, (side - h) // 2))
            return square
        pad = int(max(w, h) * 0.08)
        side = max(w, h) + pad * 2
        square = Image.new("RGBA", (side, side), (0, 0, 0, 0))
        square.alpha_composite(frame, ((side - w) // 2, (side - h) // 2))
        return square
    # Гуманоиды: голова + плечи (чуть шире прежних 0.42, чтобы лучше читались силуэты).
    side = int(h * 0.52)
    top = np.asarray(frame.crop((0, int(h * 0.04), w, int(h * 0.24))))[:, :, 3] > 40
    cols = np.where(top.sum(axis=0) > top.shape[0] * 0.4)[0]
    cx = int(np.median(cols)) if len(cols) else w // 2
    left = min(max(cx - side // 2, 0), max(w - side, 0))
    return frame.crop((left, 0, min(w, left + side), min(h, side)))


def medallion(hero, element, rarity, name, anim, size=192):
    """Круг с портретом и металлической рамкой. Для врагов — тёмная виньетка и сатиновое ало-латунное кольцо."""
    big = size * 2
    im = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    col = np.array(ELEMENT[element], float)
    yy, xx = np.mgrid[0:big, 0:big]
    r = np.hypot(xx - big / 2, yy - big / 2) / (big / 2)

    if rarity == "ENEMY":
        # Тёмный атмосферный фон со слабым отсветом стихии — даже светлая медуза и призрак читаются чётко.
        base = np.array([15.0, 22.0, 38.0]) * 0.72 + col * 0.28
        core = np.array([28.0, 38.0, 62.0]) * 0.58 + col * 0.42
        glow = np.clip(1.0 - r * 1.05, 0.0, 1.0)[:, :, None] ** 1.6
        vignette = np.clip(1.0 - (r ** 2) * 0.55, 0.45, 1.0)[:, :, None]
        rgb = (base[None, None, :] * (1 - glow * 0.65) + core[None, None, :] * (glow * 0.65)) * vignette
        bg = finish(rgb, (r < 0.94) * 255)
        im.alpha_composite(bg)
    else:
        shade = np.clip(1.15 - r * 0.6, 0.4, 1.2)[:, :, None]
        rgb = col[None, None, :] * shade
        bg = finish(rgb, (r < 0.94) * 255)
        im.alpha_composite(bg)

    painted = rarity != "ENEMY" or "head" in anim.get(hero, {})
    face = portrait_crop(hero, anim) if painted else enemy_face(hero, anim)
    if face is not None:
        scale = 0.88 if rarity == "ENEMY" else 0.92
        face = face.resize((int(big * scale), int(big * scale)), Image.LANCZOS)
        layer = Image.new("RGBA", (big, big), (0, 0, 0, 0))
        off_x = (big - face.width) // 2
        off_y = (big - face.height) // 2 + (0 if rarity == "ENEMY" else big // 20)
        if rarity == "ENEMY":
            # Мягкая тёмная подложка-тень за силуэтом, чтобы белые/полупрозрачные враги выделялись.
            sh_a = face.split()[3].filter(ImageFilter.GaussianBlur(radius=big * 0.025))
            shadow = Image.new("RGBA", face.size, (6, 10, 18, 175))
            shadow.putalpha(sh_a)
            layer.alpha_composite(shadow, (off_x, off_y + 3))
        layer.alpha_composite(face, (off_x, off_y))
        mask = Image.fromarray(((r < 0.89) * 255).astype(np.uint8))
        a = np.minimum(np.asarray(layer)[:, :, 3], np.asarray(mask))
        layer.putalpha(Image.fromarray(a.astype(np.uint8)))
        im.alpha_composite(layer)
    else:
        d = ImageDraw.Draw(im)
        font = ImageFont.truetype(FONT, int(big * 0.45))
        d.text((big / 2, big / 2), name[0], font=font, fill=(220, 228, 240), anchor="mm")

    if rarity == "ENEMY":
        # Сатиновое ало-бронзовое кольцо в едином стиле со всеми новыми кнопками и карточками.
        ring_im = Image.new("RGBA", (big, big), (0, 0, 0, 0))
        t_y = np.linspace(0, 1, big)[:, None, None]
        rim_rgb = np.array([218.0, 92.0, 76.0]) * (1 - t_y) + np.array([122.0, 34.0, 32.0]) * t_y
        rim_rgb = np.repeat(rim_rgb, big, axis=1)
        # Внешняя тёмная кромка, основное сатиновое кольцо, тонкая светло-золотая внутренняя фаска.
        outer_dark = (r >= 0.945) & (r <= 0.995)
        main_ring = (r >= 0.885) & (r < 0.945)
        inner_gold = (r >= 0.865) & (r < 0.885)
        ring_arr = np.zeros((big, big, 4), dtype=np.uint8)
        ring_arr[outer_dark] = (24, 14, 18, 255)
        ring_arr[main_ring, :3] = np.clip(rim_rgb[main_ring], 0, 255).astype(np.uint8)
        ring_arr[main_ring, 3] = 255
        ring_arr[inner_gold] = (232, 188, 108, 210)
        ring_im = Image.fromarray(ring_arr, "RGBA")
        im = Image.alpha_composite(im, ring_im)
    else:
        d = ImageDraw.Draw(im)
        ring = RARITY[rarity]
        w = big // 22
        d.ellipse((w, w, big - w, big - w), outline=BRASS_DARK, width=w * 2)
        d.ellipse((w + 2, w + 2, big - w - 2, big - w - 2), outline=ring, width=w)
    return im.resize((size, size), Image.LANCZOS)


def make_enemy_medallions():
    """Перегенерировать медальоны всех врагов (unit_*.png)."""
    OUT.mkdir(parents=True, exist_ok=True)
    anim = json.load(open("data/animated.json"))
    for e in json.load(open("data/enemies.json")):
        im = medallion(e["id"], e["element"], "ENEMY", e["name"], anim)
        im.save(OUT / f"unit_{e['id']}.png")
        print(f"   unit_{e['id']}.png", im.size)


def make_goal_icons():
    """Минималистичные сатиновые иконки целей этапов (без барочных рамок, 4× AA)."""
    OUT.mkdir(parents=True, exist_ok=True)
    size = 128
    s = 4
    W = size * s
    c = W // 2

    def new_canvas():
        return Image.new("RGBA", (W, W), (0, 0, 0, 0))

    def finish_icon(im):
        # Лёгкая тёмная тень для читаемости на тёмно-синем витраже.
        sh = Image.new("RGBA", (W, W), (6, 10, 20, 150))
        sh.putalpha(im.split()[3].filter(ImageFilter.GaussianBlur(radius=6)))
        out = Image.new("RGBA", (W, W), (0, 0, 0, 0))
        out.alpha_composite(sh, (0, 5))
        out.alpha_composite(im)
        return out.resize((size, size), Image.LANCZOS)

    gold_hi = (252, 224, 140, 255)
    gold_mid = (224, 174, 72, 255)
    gold_dark = (146, 98, 28, 255)
    crimson = (224, 68, 62, 255)
    crimson_hi = (255, 134, 122, 255)
    emerald = (78, 212, 124, 255)
    emerald_dark = (30, 118, 64, 255)
    cyan_hi = (128, 232, 255, 255)
    cyan_mid = (52, 176, 216, 255)
    ivory = (248, 240, 222, 255)

    # 1. goal_win.png — чистый корсарский вымпел (победа).
    im = new_canvas()
    d = ImageDraw.Draw(im)
    # Древко.
    d.rounded_rectangle((146, 96, 174, 424), 10, fill=gold_mid, outline=gold_hi, width=5)
    d.ellipse((134, 74, 186, 126), fill=gold_hi, outline=gold_dark, width=5)
    # Вымпел с ласточкиным хвостом.
    flag = [(174, 116), (392, 146), (344, 214), (392, 282), (174, 294)]
    d.polygon(flag, fill=crimson, outline=gold_hi, width=10)
    # Ромб-эмблема в центре вымпела.
    d.polygon([(264, 166), (304, 206), (264, 246), (224, 206)], fill=ivory, outline=gold_hi, width=5)
    finish_icon(im).save(OUT / "goal_win.png")

    # 2. goal_alive.png — щит с сердцем (без потерь).
    im = new_canvas()
    d = ImageDraw.Draw(im)
    shield = [(c, 84), (396, 136), (382, 286), (c, 434), (130, 286), (116, 136)]
    d.polygon(shield, fill=emerald_dark, outline=gold_hi, width=14)
    inner_sh = [(c, 112), (370, 154), (358, 276), (c, 404), (154, 276), (142, 154)]
    d.polygon(inner_sh, fill=(22, 76, 48, 255), outline=emerald, width=6)
    # Сердце в центре.
    d.ellipse((180, 176, 260, 256), fill=crimson)
    d.ellipse((252, 176, 332, 256), fill=crimson)
    d.polygon([(186, 232), (326, 232), (c, 344)], fill=crimson)
    d.ellipse((202, 194, 228, 218), fill=crimson_hi)
    finish_icon(im).save(OUT / "goal_alive.png")

    # 3. goal_turns.png — песочные часы (успеть за N ходов).
    im = new_canvas()
    d = ImageDraw.Draw(im)
    # Крышки часов.
    d.rounded_rectangle((144, 86, 368, 122), 14, fill=gold_mid, outline=gold_hi, width=6)
    d.rounded_rectangle((144, 390, 368, 426), 14, fill=gold_mid, outline=gold_hi, width=6)
    # Колбы стекла.
    top_glass = [(168, 122), (344, 122), (272, 250), (240, 250)]
    bot_glass = [(240, 262), (272, 262), (344, 390), (168, 390)]
    d.polygon(top_glass, fill=(28, 56, 86, 230), outline=cyan_hi, width=8)
    d.polygon(bot_glass, fill=(28, 56, 86, 230), outline=cyan_hi, width=8)
    # Песок внутри.
    d.polygon([(204, 178), (308, 178), (264, 244), (248, 244)], fill=gold_hi)
    d.polygon([(248, 326), (264, 326), (324, 382), (188, 382)], fill=gold_hi)
    d.line([(c, 248), (c, 332)], fill=gold_hi, width=8)
    finish_icon(im).save(OUT / "goal_turns.png")

    # 4. goal_squad.png — капитанская треуголка и скрещённые клинки (отряд / новый герой).
    im = new_canvas()
    d = ImageDraw.Draw(im)
    # Скрещённые клинки снизу.
    d.line([(136, 398), (376, 246)], fill=ivory, width=18)
    d.line([(376, 398), (136, 246)], fill=ivory, width=18)
    d.line([(122, 368), (168, 412)], fill=gold_hi, width=12)
    d.line([(390, 368), (344, 412)], fill=gold_hi, width=12)
    # Капитанская треуголка сверху.
    brim = [(88, 258), (168, 146), (c, 118), (344, 146), (424, 258), (340, 294), (172, 294)]
    d.polygon(brim, fill=(32, 46, 74, 255), outline=gold_hi, width=12)
    d.polygon([(164, 248), (348, 248), (336, 276), (176, 276)], fill=crimson)
    # Золотой ромб-кокарда.
    d.polygon([(c, 152), (c + 24, 188), (c, 224), (c - 24, 188)], fill=gold_hi, outline=gold_dark, width=4)
    finish_icon(im).save(OUT / "goal_squad.png")

    # 5. goal_no.png — чистый алый знак запрета поверх класса.
    im = new_canvas()
    d = ImageDraw.Draw(im)
    d.ellipse((64, 64, W - 64, W - 64), outline=crimson, width=30)
    d.line([(126, 126), (W - 126, W - 126)], fill=crimson, width=30)
    d.ellipse((74, 74, W - 74, W - 74), outline=crimson_hi, width=6)
    finish_icon(im).save(OUT / "goal_no.png")

    print("   goal icons: win, alive, turns, squad, no")


def figure(hero, anim):
    """Фигура героя во весь рост, обрезанная по рисунку. Есть исходный рисунок стойки
    (art/2d/<id>/idle.png, не в git) — из него в высоту 600: чётче кадра боевого листа."""
    art = Path("art/2d") / hero / "design.png"
    if not art.exists():
        art = Path("art/2d") / hero / "idle.png"
    if art.exists():
        sys.path.insert(0, str(Path(__file__).parent / "sprites"))
        from painted_frames import cutout

        frame = cutout(art)
        frame = frame.crop(frame.getbbox())
        k = 600 / frame.height
        return frame.resize((round(frame.width * k), 600), Image.LANCZOS)
    info = anim.get(hero)
    path = UNITS / f"{hero}.png"
    if not info or not path.exists():
        return Image.new("RGBA", (8, 8), (0, 0, 0, 0))
    fw, fh = info["frame"]
    frame = Image.open(path).convert("RGBA").crop((0, 0, fw, fh))
    frame = frame.crop(frame.getbbox())
    if frame.height < 300:
        k = 300 / frame.height
        frame = frame.resize((int(frame.width * k), 300), Image.LANCZOS)
    return frame


def from_source(path, size):
    """Рисованная деталь: ровный фон (пурпурный, белый — любой, какой в углах картинки)
    становится прозрачным, обрезка по рисунку, размер как у временной."""
    im = Image.open(path).convert("RGBA")
    w, h = im.size
    # Водяной знак в углу не мешает: цвет фона — медиана по краям, а не по одному углу.
    a = np.asarray(im).astype(int)
    edge = np.concatenate([a[0, :, :3], a[-1, :, :3], a[:, 0, :3], a[:, -1, :3]])
    bg = np.median(edge, axis=0)
    dist = np.abs(a[:, :, :3] - bg).sum(axis=2)
    near = dist < 60
    # Прозрачным становится только фон, связанный с краем картинки.
    mask = Image.fromarray((near * 255).astype(np.uint8), "L").copy()
    for x, y in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1), (w // 2, 0), (w // 2, h - 1), (0, h // 2), (w - 1, h // 2)]:
        if mask.getpixel((x, y)) == 255:
            ImageDraw.floodfill(mask, (x, y), 128)
    outside = np.asarray(mask) == 128
    # Мягкий край: полупрозрачность по близости к цвету фона на границе.
    soft = np.clip((dist - 30) / 60, 0, 1)
    edge_zone = np.asarray(Image.fromarray(outside.astype(np.uint8) * 255).filter(ImageFilter.MaxFilter(5))) > 0
    edge_zone = np.asarray(Image.fromarray(outside.astype(np.uint8) * 255).filter(ImageFilter.MaxFilter(9))) > 0
    alpha = np.where(outside, 0, np.where(edge_zone, soft * 255, 255))
    # Кайма цвета фона по краю рисунка (пурпурная или белая) — прозрачная.
    rgb = a[:, :, :3]
    tint = np.abs(rgb - bg).sum(axis=2) < 140
    magenta = (rgb[:, :, 0] > rgb[:, :, 1] + 40) & (rgb[:, :, 2] > rgb[:, :, 1] + 40)
    alpha = np.where(edge_zone & (tint | magenta), 0, alpha)
    a[:, :, 3] = alpha
    out = Image.fromarray(a.astype(np.uint8), "RGBA")
    # Водяной знак Gemini в углу — отдельное пятнышко: берём самый большой кусок рисунка.
    box = biggest_blob_box(np.asarray(out)[:, :, 3] > 128)
    return fit(out.crop(box), size, sliced=Path(path).stem in SLICED)


def fit(im, size, sliced=False):
    """Пропорции рисунка сохраняются. Квадратная цель (иконки, панели) — вписать в квадрат
    с прозрачными полями; вытянутая (кнопки, доска) — по высоте цели, ширина по рисунку."""
    tw, th = size
    if sliced:
        # Деталь режется на 9 частей: без прозрачных полей, по высоте цели.
        k = th / im.height
        return im.resize((max(1, round(im.width * k)), th), Image.LANCZOS)
    if tw == th:
        k = min(tw / im.width, th / im.height)
        small = im.resize((max(1, round(im.width * k)), max(1, round(im.height * k))), Image.LANCZOS)
        canvas = Image.new("RGBA", size, (0, 0, 0, 0))
        canvas.alpha_composite(small, ((tw - small.width) // 2, (th - small.height) // 2))
        return canvas
    k = th / im.height
    return im.resize((max(1, round(im.width * k)), th), Image.LANCZOS)


# Детали, которые тянутся нарезкой на 9 частей.
SLICED = {"panel", "card", "plank", "button", "button_dark", "button_off", "button_pressed", "tab_on", "tab_off"}

# Перекраска эмали кнопки: тёмный и светлый тон новой эмали.
ENAMEL = {
    "button": ((150, 66, 16), (255, 186, 88)),
    "button_pressed": ((104, 44, 12), (196, 112, 44)),
    "button_off": ((66, 68, 74), (168, 170, 176)),
    "tab_on": ((150, 66, 16), (255, 186, 88)),
    "tab_off": ((44, 28, 18), (118, 82, 52)),
}


def recolor_enamel(im, dark, light):
    """Синяя эмаль кнопки → другой цвет; латунь и блики остаются как есть."""
    a = np.asarray(im).astype(float)
    r, g, b = a[:, :, 0], a[:, :, 1], a[:, :, 2]
    enamel = (b > r + 25) & (b > g + 8) & (a[:, :, 3] > 0)
    lum = 0.3 * r + 0.59 * g + 0.11 * b
    lo, hi = np.percentile(lum[enamel], 2), np.percentile(lum[enamel], 98)
    t = np.clip((lum - lo) / max(hi - lo, 1), 0, 1)[:, :, None]
    col = np.array(dark, float) * (1 - t) + np.array(light, float) * t
    a[:, :, :3] = np.where(enamel[:, :, None], col, a[:, :, :3])
    return Image.fromarray(a.astype(np.uint8), "RGBA")


def silver_from_gold(im):
    """Серебряная монета из золотого дублона: обесцветить и чуть охладить."""
    a = np.asarray(im).astype(float)
    lum = 0.3 * a[:, :, 0] + 0.59 * a[:, :, 1] + 0.11 * a[:, :, 2]
    lum = np.clip(lum * 1.12 + 10, 0, 255)
    a[:, :, 0] = lum * 0.94
    a[:, :, 1] = lum * 0.98
    a[:, :, 2] = np.clip(lum * 1.06, 0, 255)
    return Image.fromarray(a.astype(np.uint8), "RGBA")


def biggest_blob_box(solid):
    """Рамка рисунка без мелких пятнышек (водяной знак в углу): берём строки и столбцы,
    где рисунок занимает заметную долю ширины или высоты."""
    h, w = solid.shape
    rows = np.where(solid.sum(axis=1) > w * 0.06)[0]
    cols = np.where(solid.sum(axis=0) > h * 0.06)[0]
    if len(rows) == 0 or len(cols) == 0:
        return (0, 0, w, h)
    return (int(cols.min()), int(rows.min()), int(cols.max()) + 1, int(rows.max()) + 1)


# Листы иконок из Gemini (assets/ui_src/sheets/): колонки, ряды, имена ячеек по порядку
# и размер, в который вписывается иконка. None — ячейка не нужна.
SHEETS = {
    "nav": (3, 2, ["nav_ship", "nav_crew", "nav_map", "nav_tavern", "nav_activities", None], (96, 96)),
    "resources": (3, 3, [
        "icon_silver", "icon_doubloons", "icon_planks", "icon_ether", "icon_journals",
        "icon_charts", "icon_details", "icon_storm_cores", "icon_figureheads",
    ], (96, 96)),
    "activities": (2, 2, [None, "act_abyss", "act_expeditions", "act_contracts"], (240, 228)),
    "skills_1": (3, 3, [
        "skill_ren_0", "skill_ren_1", "skill_ren_2", "skill_sora_0", "skill_sora_1",
        "skill_sora_2", "skill_kaya_0", "skill_kaya_1", "skill_kaya_2",
    ], (128, 128)),
    "skills_2": (3, 3, [
        "skill_lira_0", "skill_lira_1", "skill_lira_2", "skill_mei_0", "skill_mei_1",
        "skill_mei_2", "skill_borg_0", "skill_borg_1", "skill_borg_2",
    ], (128, 128)),
    "stats": (3, 3, [
        "stat_hp", "stat_atk", "stat_def", "stat_spd", "star", "star_empty",
        "badge_r", "badge_sr", "badge_ssr",
    ], (96, 96)),
    "skills_3": (3, 3, [f"skill_{h}_{i}" for h in ("drake", "iva", "vik") for i in range(3)], (128, 128)),
    "skills_4": (3, 3, [f"skill_{h}_{i}" for h in ("yuna", "zara", "taras") for i in range(3)], (128, 128)),
    "passives_1": (3, 3, [f"passive_{h}" for h in ("drake", "iva", "vik", "yuna", "zara", "taras")], (160, 160)),
    "passives_2": (3, 3, [f"passive_{h}" for h in ("ren", "kaya", "mei", "borg", "sora", "lira", "tess")] + [None] * 2, (160, 160)),
    # Отсеки корабля — в той же изометрии, что menu/module_* (assets/ship_modules.jpg).
    "modules_2": (3, 1, ["../menu/module_galley", "../menu/module_workshop", None], (256, 256)),
    "badges": (3, 3, [
        "element_wind", "element_lightning", "element_powder", "element_steel", "element_mist",
        None, None, None, None,
    ], (96, 96)),
    # Медальоны целей звёзд: золотая рамка с розой ветров; стихии — в той же рамке (goal_elements).
    "goals": (3, 3, [
        "goal_win", "goal_alive", "goal_squad", "goal_turns", "goal_tank", "goal_damage",
        "goal_support", "goal_formation", "goal_no",
    ], (144, 144)),
    "status": (3, 4, [
        "status_burn", "status_blind", "status_mark", "status_knocked", "status_regen", "status_empower",
        "status_fortify", "status_poison", "status_sunder", "status_taunt", None, None,
    ], (64, 64)),
    "ui": (3, 3, [
        None, "icon_letters", None, "icon_hold", "icon_settings",
        "icon_ladder", "icon_energy", "icon_stats", None,
    ], (96, 96)),
    # Девять вариантов припасов; в игре — окорок: в верхней панели читается лучше всех.
    "supplies": (3, 3, [None, "icon_supplies"] + [None] * 7, (96, 96)),
    "gear": (3, 3, [
        "icon_gear_weapon", "icon_gear_coat", "icon_gear_boots", "icon_gear_charm",
        "class_tank", "class_damage", "class_support", "icon_lock", None,
    ], (96, 96)),
    "chests_1": (2, 2, [f"icon_chest_{k}{o}" for k in ("voyage", "arena") for o in ("", "_open")], (160, 160)),
    "chests_2": (2, 2, [f"icon_chest_{k}{o}" for k in ("event", "contracts") for o in ("", "_open")], (160, 160)),
    "chests_3": (2, 3, [f"icon_chest_{k}{o}" for k in ("expedition", "abyss", "ruins") for o in ("", "_open")], (160, 160)),
    "act_event": (1, 1, ["act_event"], (240, 228)),
}


# Предметы на плитках темнее фона: отступ от края ячейки больше, чтобы резать внутри плитки.
INSET = {"gear": 34}
# Предметы с замкнутыми просветами (дужка, звенья, гарда, спицы): фон вырезается и внутри, ниже
# этой доли ячейки. У сабель — только у гарды: клинок того же серого цвета.
HOLES = {
    "icon_lock": 0, "icon_gear_boots": 0, "icon_gear_charm": 0, "icon_settings": 0,
    "icon_ladder": 0, "goal_no": 0, "icon_gear_weapon": .7, "class_damage": .7,
}


def cut_cell(sheet, col, row, cols, rows, inset=10, holes=None):
    """Ячейка листа: серый фон, связанный с краем ячейки, — прозрачный; обрезка по рисунку."""
    w, h = sheet.size
    cw, ch = w / cols, h / rows
    # inset — отступ от границы ячейки: на некоторых листах есть линии сетки.
    box = (round(col * cw) + inset, round(row * ch) + inset, round((col + 1) * cw) - inset, round((row + 1) * ch) - inset)
    im = sheet.crop(box).convert("RGBA")
    a = np.asarray(im).astype(int)
    hh, ww = a.shape[:2]
    edge = np.concatenate([a[0, :, :3], a[-1, :, :3], a[:, 0, :3], a[:, -1, :3]])
    near = np.abs(a[:, :, :3] - np.median(edge, axis=0)).sum(axis=2) < 36
    mask = Image.fromarray((near * 255).astype(np.uint8)).copy()
    seeds = [(x, y) for x in range(0, ww, 4) for y in (0, hh - 1)] + [(x, y) for y in range(0, hh, 4) for x in (0, ww - 1)]
    for x, y in seeds:
        if mask.getpixel((x, y)) == 255:
            ImageDraw.floodfill(mask, (x, y), 128)
    outside = np.asarray(mask) == 128
    if holes is not None:
        # Ровные пятна точно цвета фона; тонкие блики той же яркости отсеивает размер.
        flat = np.abs(a[:, :, :3] - np.median(edge, axis=0)).max(axis=2) < 9
        spot = Image.fromarray((flat * 255).astype(np.uint8)).filter(ImageFilter.MinFilter(5)).filter(ImageFilter.MaxFilter(9))
        low = np.arange(hh)[:, None] >= hh * holes
        outside = outside | ((np.asarray(spot) > 0) & near & low)
    alpha = np.where(outside, 0, 255).astype(np.uint8)
    # Мягкий край без серой каймы.
    alpha = np.asarray(Image.fromarray(alpha).filter(ImageFilter.MinFilter(3)).filter(ImageFilter.GaussianBlur(0.7)))
    a[:, :, 3] = alpha
    icon = Image.fromarray(a.astype(np.uint8))
    return icon.crop(icon.getbbox())


def chest_pair(closed, opened, size):
    """Закрытый и открытый сундук в одном масштабе, дном на одной линии: при открытии не прыгает."""
    w, h = size
    out = []
    k = min(min(w / i.width, h / i.height) for i in (closed, opened))
    for im in (closed, opened):
        im = im.resize((round(im.width * k), round(im.height * k)), Image.LANCZOS)
        canvas = Image.new("RGBA", size, (0, 0, 0, 0))
        canvas.alpha_composite(im, ((w - im.width) // 2, h - im.height))
        out.append(canvas)
    return out


def small_badge(im, size):
    """Значок статуса в бою — около 22 px: кольцо срезано, символ крупнее и ярче, кромка светлая."""
    s = size[0] * 4
    w, h = im.size
    cut = .135  # толщина кольца
    im = im.crop((round(w * cut), round(h * cut), round(w * (1 - cut)), round(h * (1 - cut)))).resize((s, s), Image.LANCZOS)
    a = np.asarray(im.convert("RGB")).astype(float)
    # Светлое и цветное — ярче, тёмный фон остаётся тёмным.
    peak = a.max(axis=2, keepdims=True) / 255
    a = np.clip(a * (1 + .45 * np.clip((peak - .3) / .4, 0, 1)), 0, 255)
    rim = round(s * .07)
    mask = Image.new("L", (s, s), 0)
    ImageDraw.Draw(mask).ellipse((rim, rim, s - rim, s - rim), fill=255)
    out = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    ImageDraw.Draw(out).ellipse((0, 0, s - 1, s - 1), fill=(250, 240, 215, 255))
    out.paste(Image.fromarray(a.astype(np.uint8)), (0, 0), mask)
    return out.resize(size, Image.LANCZOS)


def goal_elements(base):
    """Рамка медальона целей отдельно (портрет героя кладёт под неё игра) и стихии в такой же рамке."""
    s = 576
    base = fit(base, (s, s))
    yy, xx = np.mgrid[0:s, 0:s]
    r = np.hypot(xx - s / 2, yy - s / 2) / (s / 2)
    edge = GOAL_INNER
    a = np.asarray(base).copy()
    a[..., 3] = np.minimum(a[..., 3], np.clip((r - edge) * s / 4 + .5, 0, 1) * 255).astype(np.uint8)
    frame = Image.fromarray(a, "RGBA")
    frame.resize((144, 144), Image.LANCZOS).save(OUT / "goal_frame.png")
    sheet = Image.open(SRC / "sheets" / "badges.png").convert("RGB")
    for i, el in enumerate(("wind", "lightning", "powder", "steel", "mist")):
        # Эмаль со знаком без своего кольца — во всю середину рамки.
        cell = cut_cell(sheet, i % 3, i // 3, 3, 3)
        cell = cell.resize((round(s * (edge + .02) / .79), ) * 2, Image.LANCZOS)
        disc = np.asarray(cell).copy()
        n = cell.width
        y2, x2 = np.mgrid[0:n, 0:n]
        disc[..., 3] = (np.hypot(x2 - n / 2, y2 - n / 2) < s / 2 * (edge + .02)) * 255
        out = Image.new("RGBA", (s, s), (0, 0, 0, 0))
        out.alpha_composite(Image.fromarray(disc, "RGBA"), ((s - n) // 2,) * 2 if n <= s else (0, 0))
        out.alpha_composite(frame)
        out.resize((144, 144), Image.LANCZOS).save(OUT / f"goal_{el}.png")


GOAL_INNER = .7   # радиус эмали медальона целей в долях половины картинки


def damage_badge(size=64):
    """Урон в итогах боя: сабля в красном круге — в пару к зелёному кресту и синему щиту."""
    s = size * 4
    yy, xx = np.mgrid[0:s, 0:s]
    r = np.hypot(xx - s / 2, yy - s / 2) / (s / 2)
    glow = np.clip(1.25 - r * .95, .35, 1.2)[..., None]
    red = np.clip(np.array([176, 34, 26]) * glow, 0, 255)
    rgb = np.where((r < .86)[..., None], red, np.array([250, 240, 215]))
    im = Image.fromarray(np.dstack([rgb, (r < .995) * 255]).astype(np.uint8), "RGBA")
    blade = Image.open(OUT / "stat_atk.png").convert("RGBA")
    blade = fit(blade.crop(blade.getbbox()), (round(s * .72), round(s * .72)))
    shade = Image.new("RGBA", blade.size, (40, 4, 4, 0))
    shade.putalpha(blade.getchannel("A").point(lambda v: v * 150 // 255))
    at = (s - blade.width) // 2
    im.alpha_composite(shade, (at + s // 50, at + s // 36))
    im.alpha_composite(blade, (at, at))
    return im.resize((size, size), Image.LANCZOS)


def cut_sheets(names=()):
    """Листы из Gemini поверх временных иконок; `python3 tools/make_ui.py sheets [лист…]` — только они."""
    for name in names or SHEETS:
        cols, rows, cells, size = SHEETS[name]
        path = SRC / "sheets" / f"{name}.png"
        if not path.exists():
            continue
        sheet = Image.open(path).convert("RGB")
        icons = {
            out: cut_cell(sheet, i % cols, i // cols, cols, rows, INSET.get(name, 10), HOLES.get(out))
            for i, out in enumerate(cells) if out
        }
        for out, im in icons.items():
            if out + "_open" in icons:
                done = {out: 0, out + "_open": 1}
                pair = chest_pair(im, icons[out + "_open"], size)
                for key, i in done.items():
                    pair[i].save(OUT / f"{key}.png")
            elif out.startswith("status_"):
                small_badge(im, size).save(OUT / f"{out}.png")
            elif not out.endswith("_open"):
                fit(im, size).save(OUT / f"{out}.png")
            print("  ", f"{out}.png", "(лист)")
        if "goal_formation" in icons:
            goal_elements(icons["goal_formation"])
        if "stat_atk" in icons:
            damage_badge().save(OUT / "stats_damage.png")


def ink_icon(kind, size=48):
    """Иконки характеристик тёмными чернилами — для пергамента."""
    s = size * 4
    im = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    ink = (74, 46, 28, 255)
    if kind == "hp":
        d.ellipse((s * .1, s * .18, s * .52, s * .58), fill=ink)
        d.ellipse((s * .48, s * .18, s * .9, s * .58), fill=ink)
        d.polygon([(s * .12, s * .45), (s * .88, s * .45), (s * .5, s * .9)], fill=ink)
    elif kind == "atk":
        d.polygon([(s * .82, s * .08), (s * .92, s * .18), (s * .4, s * .7), (s * .3, s * .6)], fill=ink)
        d.polygon([(s * .18, s * .56), (s * .44, s * .82), (s * .38, s * .88), (s * .12, s * .62)], fill=ink)
        d.line((s * .3, s * .7, s * .1, s * .9), fill=ink, width=s // 12)
    elif kind == "def":
        d.polygon([(s * .5, s * .06), (s * .88, s * .2), (s * .82, s * .6), (s * .5, s * .94), (s * .18, s * .6), (s * .12, s * .2)], fill=ink)
        d.polygon([(s * .5, s * .2), (s * .74, s * .29), (s * .7, s * .56), (s * .5, s * .78)], fill=(120, 84, 52, 255))
    elif kind == "spd":
        d.polygon([(s * .3, s * .08), (s * .56, s * .08), (s * .56, s * .58), (s * .9, s * .7), (s * .9, s * .9), (s * .3, s * .9)], fill=ink)
        for y in (.3, .5, .7):
            d.line((s * .02, s * y, s * .22, s * y), fill=ink, width=s // 16)
    return im.resize((size, size), Image.LANCZOS)


def badge(rarity, w=96, h=112):
    """Флажок редкости: щиток цвета редкости в латунной кайме."""
    s = 4
    im = Image.new("RGBA", (w * s, h * s), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    W, H = w * s, h * s
    shape = [(0, 0), (W, 0), (W, H * .78), (W / 2, H), (0, H * .78)]
    d.polygon(shape, fill=BRASS_DARK)
    inset = 7 * s
    inner = [(inset, inset), (W - inset, inset), (W - inset, H * .76), (W / 2, H - inset * 1.4), (inset, H * .76)]
    col = {"R": (70, 130, 80), "SR": (52, 82, 150), "SSR": (150, 70, 160)}[rarity]
    d.polygon(inner, fill=col)
    d.line(inner + [inner[0]], fill=(240, 205, 120), width=2 * s)
    return im.resize((w, h), Image.LANCZOS)


def pill(w=192, h=48):
    """Плашка счётчика ресурса: тёмная, в тонкой латунной кайме."""
    im = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    d.rounded_rectangle((1, 1, w - 2, h - 2), h // 2 - 1, fill=(28, 18, 12, 235), outline=BRASS_DARK, width=3)
    d.rounded_rectangle((4, 4, w - 5, h - 5), h // 2 - 4, outline=(200, 150, 70, 160), width=1)
    return im


def save(name, im):
    src = SRC / name
    base = name.removesuffix(".png")
    if src.exists():
        im = from_source(src, im.size)
    elif base in ENAMEL and (SRC / "button_dark.png").exists():
        # Нет своей картинки — перекрашиваем рисованную тёмную кнопку: форма у всех одна.
        im = recolor_enamel(from_source(SRC / "button_dark.png", im.size), *ENAMEL[base])
    elif base == "icon_silver" and (SRC / "icon_doubloons.png").exists():
        im = silver_from_gold(from_source(SRC / "icon_doubloons.png", im.size))
    im.save(OUT / name)
    print("  ", name, im.size)


# Сундуки по источнику (решение #126): цвет корпуса, оковки, эмблемы.
CHESTS = {
    "voyage": ((150, 96, 52), (90, 92, 100), (90, 160, 220)),
    "contracts": ((196, 150, 92), (120, 84, 44), (190, 50, 40)),
    "expedition": ((70, 120, 74), (120, 84, 44), (226, 190, 110)),
    "abyss": ((92, 56, 130), (200, 205, 215), (190, 140, 255)),
    "ruins": ((120, 124, 120), (170, 120, 60), (90, 220, 210)),
    "arena": ((170, 40, 36), (232, 182, 70), (240, 230, 220)),
    "event": ((44, 64, 120), (210, 160, 70), (255, 226, 90)),
}


def chest_icon(kind, size=96):
    """Временный сундук: корпус, крышка-полукруг, оковки, замок и эмблема своего цвета."""
    body, band, mark = CHESTS[kind]
    s = size * 4
    im = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    edge = tuple(int(c * 0.45) for c in body)
    lid = tuple(min(255, int(c * 1.15)) for c in body)
    w = s // 28
    # Тень под сундуком.
    d.ellipse((s * .1, s * .84, s * .9, s * .96), fill=(0, 0, 0, 70))
    d.rounded_rectangle((s * .1, s * .44, s * .9, s * .88), s // 22, fill=body, outline=edge, width=w)
    d.pieslice((s * .1, s * .14, s * .9, s * .74), 180, 360, fill=lid, outline=edge, width=w)
    d.rectangle((s * .1, s * .42, s * .9, s * .48), fill=band, outline=edge, width=w // 2)
    for x in (.2, .74):
        d.rectangle((s * x, s * .2, s * (x + .07), s * .88), fill=band)
    if kind == "contracts":
        # Бечёвка крест-накрест и сургуч.
        d.line((s * .1, s * .3, s * .9, s * .86), fill=(150, 110, 60), width=w)
        d.line((s * .9, s * .3, s * .1, s * .86), fill=(150, 110, 60), width=w)
    d.rounded_rectangle((s * .42, s * .4, s * .58, s * .6), s // 40, fill=band, outline=edge, width=w // 2)
    d.ellipse((s * .47, s * .47, s * .53, s * .53), fill=edge)
    # Эмблема на крышке.
    cx, cy = s * .5, s * .29
    if kind == "voyage":
        d.polygon([(cx, cy - s * .09), (cx + s * .03, cy), (cx, cy + s * .09), (cx - s * .03, cy)], fill=mark)
        d.polygon([(cx - s * .09, cy), (cx, cy - s * .03), (cx + s * .09, cy), (cx, cy + s * .03)], fill=mark)
    elif kind == "event":
        d.polygon([(cx + s * .03, cy - s * .11), (cx - s * .05, cy + s * .01), (cx, cy + s * .01),
                   (cx - s * .03, cy + s * .11), (cx + s * .06, cy - s * .02), (cx + s * .01, cy - s * .02)], fill=mark)
    elif kind == "arena":
        d.line((cx - s * .08, cy - s * .08, cx + s * .08, cy + s * .08), fill=mark, width=w)
        d.line((cx + s * .08, cy - s * .08, cx - s * .08, cy + s * .08), fill=mark, width=w)
    elif kind == "ruins":
        d.ellipse((cx - s * .07, cy - s * .07, cx + s * .07, cy + s * .07), outline=mark, width=w)
        d.line((cx, cy - s * .04, cx, cy + s * .04), fill=mark, width=w // 2)
    elif kind == "abyss":
        d.arc((cx - s * .08, cy - s * .07, cx + s * .08, cy + s * .07), 200, 520, fill=mark, width=w)
        d.ellipse((cx - s * .025, cy - s * .025, cx + s * .025, cy + s * .025), fill=mark)
    elif kind == "expedition":
        d.rounded_rectangle((cx - s * .14, cy - s * .025, cx + s * .14, cy + s * .025), s // 60, fill=mark, outline=edge, width=w // 2)
    else:
        d.ellipse((cx - s * .045, cy - s * .045, cx + s * .045, cy + s * .045), fill=mark)
    return im.resize((size, size), Image.LANCZOS)


def gear_icon(kind, size=96):
    """Временные иконки слотов снаряжения, классов героев и Склада."""
    s = size * 4
    im = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    w = s // 28
    dark = (50, 34, 22)
    steel, brass = (200, 208, 220), (214, 164, 70)

    def saber(flip=False, hilt=(140, 40, 34)):
        pts = [(.18, .86), (.24, .9), (.86, .22), (.86, .1), (.74, .14)]
        if flip:
            pts = [(1 - x, y) for x, y in pts]
        d.polygon([(s * x, s * y) for x, y in pts], fill=steel, outline=dark)
        hx, hy = (.26, .8) if not flip else (.74, .8)
        d.ellipse((s * (hx - .09), s * (hy - .09), s * (hx + .09), s * (hy + .09)), outline=brass, width=w)
        ex, ey = (.12, .94) if not flip else (.88, .94)
        d.line((s * hx, s * hy, s * ex, s * ey), fill=hilt, width=w * 2)

    if kind == "gear_weapon":
        saber(hilt=(90, 58, 30))
    elif kind == "gear_coat":
        pts = [(.3, .1), (.42, .1), (.5, .3), (.58, .1), (.7, .1), (.9, .3), (.82, .48), (.74, .42),
               (.76, .92), (.24, .92), (.26, .42), (.18, .48), (.1, .3)]
        d.polygon([(s * x, s * y) for x, y in pts], fill=(44, 62, 112), outline=dark)
        d.line((s * .5, s * .3, s * .5, s * .92), fill=dark, width=w // 2)
        for y in (.42, .56, .7):
            d.ellipse((s * .53, s * y, s * .59, s * (y + .06)), fill=brass)
        for x in (.12, .78):
            d.rectangle((s * x, s * .38, s * (x + .1), s * .46), fill=brass)
    elif kind == "gear_boots":
        for dx in (0, .3):
            pts = [(.14 + dx, .12), (.36 + dx, .12), (.36 + dx, .7), (.5 + dx, .76), (.5 + dx, .9), (.1 + dx, .9), (.14 + dx, .66)]
            d.polygon([(s * x, s * y) for x, y in pts], fill=(124, 80, 46), outline=dark)
            d.rectangle((s * (.14 + dx), s * .4, s * (.36 + dx), s * .46), fill=brass)
            d.rectangle((s * (.12 + dx), s * .12, s * (.38 + dx), s * .2), fill=(96, 60, 34))
    elif kind == "gear_charm":
        d.arc((s * .28, s * .02, s * .72, s * .5), 200, 340, fill=brass, width=w)
        d.ellipse((s * .2, s * .3, s * .8, s * .9), fill=brass, outline=dark, width=w)
        d.polygon([(s * .5, s * .38), (s * .66, s * .6), (s * .5, s * .82), (s * .34, s * .6)], fill=(95, 211, 201), outline=(30, 120, 115))
        d.ellipse((s * .42, s * .48, s * .5, s * .56), fill=(220, 255, 250))
    elif kind == "class_tank":
        # Гербовый щит: латунная кайма, сталь, латунная полоса крест-накрест.
        outer = [(.12, .1), (.88, .1), (.88, .46), (.5, .94), (.12, .46)]
        inner = [(.2, .17), (.8, .17), (.8, .45), (.5, .84), (.2, .45)]
        d.polygon([(s * x, s * y) for x, y in outer], fill=brass, outline=dark)
        d.polygon([(s * x, s * y) for x, y in inner], fill=(150, 160, 175))
        d.rectangle((s * .45, s * .17, s * .55, s * .8), fill=brass)
        d.rectangle((s * .2, s * .36, s * .8, s * .45), fill=brass)
    elif kind == "class_damage":
        saber()
        saber(flip=True)
    elif kind == "class_support":
        for side in (-1, 1):
            cx = s * (.5 + side * .3)
            d.ellipse((cx - s * .16, s * .36, cx + s * .16, s * .58), fill=(245, 245, 250), outline=(150, 160, 175), width=w // 2)
        d.rectangle((s * .42, s * .08, s * .58, s * .3), fill=(200, 230, 225), outline=dark, width=w // 2)
        d.rectangle((s * .4, s * .06, s * .6, s * .12), fill=(140, 96, 56))
        d.ellipse((s * .24, s * .26, s * .76, s * .92), fill=(110, 220, 120), outline=dark, width=w)
        d.ellipse((s * .34, s * .4, s * .46, s * .52), fill=(230, 255, 230))
    elif kind == "icon_hold":
        d.rounded_rectangle((s * .1, s * .46, s * .9, s * .9), s // 22, fill=(150, 96, 52), outline=dark, width=w)
        d.polygon([(s * .1, s * .46), (s * .2, s * .1), (s * .9, s * .1), (s * .9, s * .46)], fill=(120, 76, 40), outline=dark)
        for x, y in ((.3, .4), (.45, .36), (.6, .4), (.38, .46), (.53, .45), (.68, .46)):
            d.ellipse((s * (x - .08), s * (y - .06), s * (x + .08), s * (y + .06)), fill=(246, 200, 80), outline=(150, 100, 20), width=w // 2)
        for x in (.2, .74):
            d.rectangle((s * x, s * .46, s * (x + .07), s * .9), fill=(90, 92, 100))
    return im.resize((size, size), Image.LANCZOS)


def chest_open_icon(kind, size=96):
    """Открытый сундук для показа открытия: крышка откинута, изнутри бьёт золотой свет."""
    body, band, mark = CHESTS[kind]
    s = size * 4
    edge = tuple(int(c * 0.45) for c in body)
    inside = tuple(int(c * 0.6) for c in body)
    w = s // 28
    # Свет из сундука — мягкое пятно, размытое отдельно.
    light = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    ld = ImageDraw.Draw(light)
    ld.ellipse((s * .14, s * .02, s * .86, s * .62), fill=(255, 226, 120, 150))
    ld.ellipse((s * .26, s * .14, s * .74, s * .54), fill=(255, 246, 200, 210))
    light = light.filter(ImageFilter.GaussianBlur(s * .06))
    im = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    im.alpha_composite(light)
    d = ImageDraw.Draw(im)
    d.ellipse((s * .1, s * .84, s * .9, s * .96), fill=(0, 0, 0, 70))
    # Крышка откинута назад: видна изнанка.
    d.polygon([(s * .12, s * .45), (s * .88, s * .45), (s * .82, s * .16), (s * .18, s * .16)],
              fill=inside, outline=edge, width=w)
    for x in (.24, .7):
        d.polygon([(s * x, s * .45), (s * (x + .07), s * .45), (s * (x + .06), s * .16), (s * (x + .01), s * .16)], fill=band)
    # Проём, полный золота.
    d.rounded_rectangle((s * .12, s * .42, s * .88, s * .52), s // 40, fill=(255, 214, 90), outline=edge, width=w // 2)
    for cx in (.3, .45, .6, .72):
        d.ellipse((s * (cx - .05), s * .38, s * (cx + .05), s * .47), fill=(255, 236, 150), outline=(200, 150, 50), width=w // 3)
    # Корпус.
    d.rounded_rectangle((s * .1, s * .5, s * .9, s * .88), s // 22, fill=body, outline=edge, width=w)
    d.rectangle((s * .1, s * .5, s * .9, s * .56), fill=band, outline=edge, width=w // 2)
    for x in (.2, .74):
        d.rectangle((s * x, s * .5, s * (x + .07), s * .88), fill=band)
    d.rounded_rectangle((s * .42, s * .52, s * .58, s * .7), s // 40, fill=band, outline=edge, width=w // 2)
    d.ellipse((s * .47, s * .58, s * .53, s * .64), fill=edge)
    # Искры над проёмом.
    for x, y, r in ((.3, .2, .05), (.68, .12, .04), (.52, .05, .03), (.82, .3, .03)):
        cx, cy, r = s * x, s * y, s * r
        d.polygon([(cx, cy - r), (cx + r * .3, cy), (cx, cy + r), (cx - r * .3, cy)], fill=(255, 250, 220))
        d.polygon([(cx - r, cy), (cx, cy - r * .3), (cx + r, cy), (cx, cy + r * .3)], fill=(255, 250, 220))
    return im.resize((size, size), Image.LANCZOS)


def letters_icon(size=96):
    """Вербовочный лист: свиток с сургучной печатью и лентой."""
    s = size * 4
    im = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    w = s // 28
    ink, paper, roll = (90, 60, 34), (240, 222, 178), (214, 186, 132)
    d.rectangle((s * .22, s * .16, s * .78, s * .82), fill=paper, outline=ink, width=w)
    for y in (.12, .8):
        d.rounded_rectangle((s * .16, s * y, s * .84, s * (y + .1)), s // 20, fill=roll, outline=ink, width=w)
    for y in (.3, .4, .5):
        d.line((s * .3, s * y, s * .7, s * y), fill=(150, 120, 80), width=w // 2)
    # Лента и печать.
    d.polygon([(s * .52, s * .66), (s * .6, s * .66), (s * .58, s * .94), (s * .54, s * .88), (s * .5, s * .94)], fill=(170, 40, 36))
    d.polygon([(s * .62, s * .66), (s * .7, s * .66), (s * .72, s * .92), (s * .67, s * .87), (s * .63, s * .92)], fill=(150, 30, 30))
    d.ellipse((s * .48, s * .54, s * .72, s * .78), fill=(190, 40, 36), outline=(110, 20, 20), width=w)
    d.ellipse((s * .54, s * .6, s * .66, s * .72), outline=(240, 170, 150), width=w // 2)
    return im.resize((size, size), Image.LANCZOS)


STATUS = {
    "burn": (236, 110, 40),
    "blind": (120, 96, 170),
    "mark": (200, 50, 50),
    "knocked": (226, 182, 60),
    "regen": (70, 180, 90),
    "empower": (214, 72, 48),
    "fortify": (70, 130, 200),
    "poison": (110, 190, 60),
    "sunder": (150, 120, 100),
    "taunt": (220, 60, 40),
    "grabbed": (40, 150, 150),
}


def flame(d, s, cx, cy, h, outer, inner):
    """Язык пламени: внешний и внутренний."""
    for k, col in ((1.0, outer), (0.55, inner)):
        hh, ww = h * k, h * k * .62
        pts = [(cx, cy - hh * .55), (cx + ww * .5, cy + hh * .05), (cx + ww * .38, cy + hh * .4),
               (cx, cy + hh * .5), (cx - ww * .38, cy + hh * .4), (cx - ww * .5, cy + hh * .05)]
        d.polygon(pts, fill=col)


def status_icon(kind, size=64):
    """Значок статуса над полоской здоровья в бою: цветной кружок с рисунком."""
    s = size * 4
    im = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    w = s // 18
    col = STATUS[kind]
    dark = tuple(int(c * .45) for c in col)
    d.ellipse((w // 2, w // 2, s - w // 2, s - w // 2), fill=dark, outline=(250, 236, 200), width=w)
    white = (255, 250, 236)
    if kind == "burn":
        flame(d, s, s * .5, s * .52, s * .62, col, (255, 220, 110))
    elif kind == "blind":
        d.ellipse((s * .18, s * .34, s * .82, s * .66), fill=white)
        d.ellipse((s * .4, s * .38, s * .6, s * .62), fill=col)
        d.line((s * .22, s * .78, s * .78, s * .22), fill=(30, 20, 40), width=w * 2)
        d.line((s * .22, s * .78, s * .78, s * .22), fill=white, width=w // 2)
    elif kind == "mark":
        for r, c in ((.32, white), (.22, col), (.12, white), (.05, col)):
            d.ellipse((s * (.5 - r), s * (.5 - r), s * (.5 + r), s * (.5 + r)), fill=c)
        for a, b in (((.5, .1), (.5, .26)), ((.5, .74), (.5, .9)), ((.1, .5), (.26, .5)), ((.74, .5), (.9, .5))):
            d.line((s * a[0], s * a[1], s * b[0], s * b[1]), fill=white, width=w)
    elif kind == "knocked":
        # Звёздочки над головой: сбит с ног.
        for x, y, r in ((.32, .4, .14), (.66, .36, .12), (.5, .66, .13)):
            cx, cy, r = s * x, s * y, s * r
            d.polygon([(cx, cy - r), (cx + r * .3, cy - r * .3), (cx + r, cy), (cx + r * .3, cy + r * .3),
                       (cx, cy + r), (cx - r * .3, cy + r * .3), (cx - r, cy), (cx - r * .3, cy - r * .3)], fill=col, outline=white)
    elif kind == "regen":
        d.rectangle((s * .42, s * .2, s * .58, s * .8), fill=white)
        d.rectangle((s * .2, s * .42, s * .8, s * .58), fill=white)
        d.rectangle((s * .45, s * .24, s * .55, s * .76), fill=col)
        d.rectangle((s * .24, s * .45, s * .76, s * .55), fill=col)
    elif kind == "empower":
        # Клинок остриём вверх и стрелка: бьёт сильнее.
        d.polygon([(s * .42, s * .16), (s * .5, s * .1), (s * .58, s * .16), (s * .56, s * .62), (s * .44, s * .62)], fill=white)
        d.rectangle((s * .32, s * .62, s * .68, s * .69), fill=(240, 196, 90))
        d.rectangle((s * .46, s * .69, s * .54, s * .86), fill=(150, 96, 50))
        d.polygon([(s * .7, s * .3), (s * .84, s * .48), (s * .76, s * .48), (s * .76, s * .62), (s * .64, s * .62), (s * .64, s * .48), (s * .56, s * .48)], fill=(255, 226, 100))
    elif kind == "fortify":
        # Щит: меньше урона.
        pts = [(s * .5, s * .14), (s * .8, s * .26), (s * .76, s * .56), (s * .5, s * .86), (s * .24, s * .56), (s * .2, s * .26)]
        d.polygon(pts, fill=white)
        inner = [(s * .5, s * .24), (s * .7, s * .32), (s * .67, s * .54), (s * .5, s * .76), (s * .33, s * .54), (s * .3, s * .32)]
        d.polygon(inner, fill=col)
        d.line((s * .5, s * .26, s * .5, s * .74), fill=white, width=w)
    elif kind == "poison":
        # Капля яда с пузырьком.
        d.polygon([(s * .5, s * .14), (s * .7, s * .48), (s * .3, s * .48)], fill=(190, 250, 120))
        d.ellipse((s * .28, s * .36, s * .72, s * .82), fill=(190, 250, 120))
        d.ellipse((s * .38, s * .52, s * .5, s * .64), fill=white)
    elif kind == "sunder":
        # Треснувший щит.
        pts = [(s * .5, s * .16), (s * .78, s * .27), (s * .74, s * .56), (s * .5, s * .84), (s * .26, s * .56), (s * .22, s * .27)]
        d.polygon(pts, fill=(220, 210, 195))
        d.line([(s * .52, s * .16), (s * .44, s * .4), (s * .58, s * .52), (s * .46, s * .84)], fill=(40, 25, 20), width=w)
    elif kind == "taunt":
        # Знак вызова: восклицательный знак.
        d.rounded_rectangle((s * .43, s * .16, s * .57, s * .62), s // 20, fill=white)
        d.ellipse((s * .42, s * .68, s * .58, s * .84), fill=white)
    elif kind == "grabbed":
        # Завиток щупальца, сужается к кончику: светлая кромка, бирюза, присоски.
        d.ellipse((w * .7, w * .7, s - w * .7, s - w * .7), fill=(34, 40, 44), outline=(250, 240, 215), width=round(w * 1.1))
        n = 160
        path = []
        for i in range(n + 1):
            k = i / n
            a, r = np.pi * (.75 + 2.9 * k), s * (.335 - .27 * k)
            path.append((s * .5 + r * np.cos(a), s * .5 + r * np.sin(a), s * (.085 - .05 * k)))
        for grow, c in ((s * .022, (250, 240, 215)), (0, (70, 205, 195))):
            for x, y, r in path:
                d.ellipse((x - r - grow, y - r - grow, x + r + grow, y + r + grow), fill=c)
        for x, y, r in path[8:110:17]:
            d.ellipse((x - r * .45, y - r * .45, x + r * .45, y + r * .45), fill=(225, 255, 245))
    return im.resize((size, size), Image.LANCZOS)


def passive_icon(hero, element, kind, size=160):
    """Кольцо пассивки в карточке героя: круг цвета стихии и рисунок пассивки в латунном кольце."""
    s = size * 4
    im = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    w = s // 22
    el = ELEMENT[element]
    deep = tuple(int(c * .35) for c in el)
    d.ellipse((0, 0, s, s), fill=BRASS_DARK)
    d.ellipse((w, w, s - w, s - w), fill=BRASS)
    d.ellipse((w * 2, w * 2, s - w * 2, s - w * 2), fill=deep)
    d.ellipse((s * .2, s * .2, s * .8, s * .8), fill=tuple(int(c * .6) for c in el))
    white, dark = (255, 248, 230), (40, 28, 20)
    if kind == "finisher":
        # Клинок и молния: добивание.
        d.polygon([(s * .3, s * .76), (s * .36, s * .8), (s * .76, s * .3), (s * .76, s * .2), (s * .66, s * .24)], fill=(225, 230, 240), outline=dark)
        d.line((s * .3, s * .7, s * .4, s * .82), fill=BRASS, width=w)
        d.polygon([(s * .56, s * .14), (s * .4, s * .46), (s * .52, s * .46), (s * .42, s * .74), (s * .66, s * .38), (s * .54, s * .38), (s * .64, s * .14)], fill=(255, 236, 120), outline=dark)
    elif kind == "gunner":
        # Пушка на лафете.
        d.rounded_rectangle((s * .2, s * .38, s * .74, s * .56), s // 30, fill=(70, 72, 80), outline=dark, width=w // 2)
        d.ellipse((s * .66, s * .36, s * .8, s * .58), fill=(50, 52, 58), outline=dark, width=w // 2)
        d.ellipse((s * .3, s * .5, s * .5, s * .7), fill=(130, 84, 44), outline=dark, width=w // 2)
        flame(d, s, s * .84, s * .3, s * .22, (255, 150, 50), (255, 230, 120))
    elif kind == "shadow":
        # Полумесяц и кинжал.
        d.ellipse((s * .22, s * .2, s * .7, s * .68), fill=(220, 230, 250))
        d.ellipse((s * .32, s * .16, s * .8, s * .64), fill=tuple(int(c * .6) for c in el))
        d.polygon([(s * .5, s * .84), (s * .56, s * .84), (s * .62, s * .4), (s * .53, s * .3), (s * .46, s * .4)], fill=(225, 230, 240), outline=dark)
        d.rectangle((s * .42, s * .66, s * .66, s * .7), fill=BRASS)
    elif kind == "guardian":
        # Сердце с крыльями: спасение.
        for side in (-1, 1):
            cx = s * (.5 + side * .26)
            d.polygon([(s * .5, s * .5), (cx + side * s * .16, s * .3), (cx + side * s * .1, s * .5), (cx + side * s * .14, s * .56), (s * .5, s * .62)], fill=white, outline=dark)
        d.ellipse((s * .34, s * .32, s * .52, s * .5), fill=(220, 60, 70))
        d.ellipse((s * .48, s * .32, s * .66, s * .5), fill=(220, 60, 70))
        d.polygon([(s * .35, s * .45), (s * .65, s * .45), (s * .5, s * .7)], fill=(220, 60, 70))
    elif kind == "wind_reader":
        # Роза ветров.
        for (x, y) in ((.5, .16), (.84, .5), (.5, .84), (.16, .5)):
            d.polygon([(s * x, s * y), (s * (.5 + (y - .5) * .25), s * (.5 - (x - .5) * .25)), (s * .5, s * .5), (s * (.5 - (y - .5) * .25), s * (.5 + (x - .5) * .25))], fill=white, outline=dark)
        d.polygon([(s * .5, s * .16), (s * .56, s * .44), (s * .5, s * .5), (s * .44, s * .44)], fill=(220, 60, 60))
        d.ellipse((s * .44, s * .44, s * .56, s * .56), fill=BRASS, outline=dark)
    elif kind == "knockdown":
        # Вихрь и звёздочки.
        for i, r in enumerate((.3, .22, .14)):
            d.arc((s * (.5 - r), s * (.46 - r), s * (.5 + r), s * (.46 + r)), 200 + i * 40, 520 + i * 40, fill=white, width=w)
        for x, y in ((.3, .76), (.5, .82), (.7, .76)):
            cx, cy, r = s * x, s * y, s * .06
            d.polygon([(cx, cy - r), (cx + r * .35, cy), (cx, cy + r), (cx - r * .35, cy)], fill=(255, 226, 100))
            d.polygon([(cx - r, cy), (cx, cy - r * .35), (cx + r, cy), (cx, cy + r * .35)], fill=(255, 226, 100))
    elif kind == "thorns":
        # Щит с шипами по краю.
        for i in range(10):
            a = i / 10 * 2 * np.pi
            cx, cy = s * .5 + np.cos(a) * s * .3, s * .5 + np.sin(a) * s * .3
            tip = (s * .5 + np.cos(a) * s * .4, s * .5 + np.sin(a) * s * .4)
            side = (np.cos(a + np.pi / 2) * s * .05, np.sin(a + np.pi / 2) * s * .05)
            d.polygon([tip, (cx + side[0], cy + side[1]), (cx - side[0], cy - side[1])], fill=white, outline=dark)
        d.ellipse((s * .26, s * .26, s * .74, s * .74), fill=(90, 92, 100), outline=dark, width=w // 2)
    elif kind == "rhythm":
        # Барабан с палочками.
        d.rectangle((s * .26, s * .4, s * .74, s * .7), fill=(170, 60, 50), outline=dark, width=w // 2)
        d.ellipse((s * .26, s * .32, s * .74, s * .48), fill=(240, 226, 196), outline=dark, width=w // 2)
        d.line((s * .3, s * .14, s * .5, s * .38), fill=BRASS, width=w)
        d.line((s * .72, s * .16, s * .56, s * .38), fill=BRASS, width=w)
    elif kind == "galvanic":
        # Молния в кольце щита.
        d.ellipse((s * .22, s * .22, s * .78, s * .78), outline=white, width=w)
        d.polygon([(s * .56, s * .2), (s * .38, s * .52), (s * .5, s * .52), (s * .42, s * .8), (s * .64, s * .44), (s * .52, s * .44), (s * .62, s * .2)], fill=(255, 236, 120), outline=dark)
    elif kind == "hearty":
        # Миска похлёбки с паром.
        for x in (.38, .5, .62):
            d.arc((s * (x - .06), s * .14, s * (x + .06), s * .42), 100, 260, fill=white, width=w // 2)
        d.chord((s * .2, s * .3, s * .8, s * .82), 0, 180, fill=(150, 96, 50), outline=dark, width=w // 2)
        d.rectangle((s * .2, s * .54, s * .8, s * .57), fill=(240, 200, 120))
    elif kind == "venom":
        # Клинок и капля яда.
        d.polygon([(s * .3, s * .76), (s * .36, s * .8), (s * .72, s * .3), (s * .72, s * .2), (s * .62, s * .24)], fill=(225, 230, 240), outline=dark)
        d.ellipse((s * .52, s * .5, s * .72, s * .74), fill=(150, 230, 80), outline=dark)
        d.polygon([(s * .62, s * .4), (s * .7, s * .56), (s * .54, s * .56)], fill=(150, 230, 80))
    elif kind == "breaker":
        # Расколотый щит и гарпун.
        pts = [(s * .42, s * .2), (s * .7, s * .3), (s * .66, s * .58), (s * .42, s * .8), (s * .2, s * .58), (s * .16, s * .3)]
        d.polygon(pts, fill=(200, 205, 215), outline=dark)
        d.line([(s * .44, s * .2), (s * .36, s * .46), (s * .48, s * .56), (s * .4, s * .8)], fill=dark, width=w)
        d.line((s * .48, s * .6, s * .84, s * .22), fill=(150, 100, 50), width=w)
        d.polygon([(s * .84, s * .16), (s * .9, s * .3), (s * .76, s * .24)], fill=white, outline=dark)
    elif kind == "last_stand":
        # Сердце-щит: держится раненым.
        pts = [(s * .5, s * .18), (s * .78, s * .28), (s * .74, s * .58), (s * .5, s * .84), (s * .26, s * .58), (s * .22, s * .28)]
        d.polygon(pts, fill=(120, 140, 200), outline=dark)
        d.rectangle((s * .45, s * .32, s * .55, s * .62), fill=(240, 80, 70))
        d.rectangle((s * .34, s * .42, s * .66, s * .52), fill=(240, 80, 70))
    elif kind == "fury":
        # Ярость: пламя за широким клинком-лопастью.
        flame(d, s, s * .5, s * .56, s * .66, (230, 70, 50), (255, 190, 90))
        d.polygon([(s * .26, s * .8), (s * .34, s * .86), (s * .8, s * .3), (s * .76, s * .16), (s * .62, s * .2)], fill=(200, 205, 215), outline=dark)
        d.line((s * .66, s * .23, s * .78, s * .27), fill=(255, 150, 50), width=w)
        d.ellipse((s * .22, s * .7, s * .38, s * .86), fill=BRASS, outline=dark)
    return im.resize((size, size), Image.LANCZOS)


def placeholder_figure(element, letter, h=600):
    """Временная фигура героя без рисунка: тёмный силуэт с каймой цвета стихии и буквой имени."""
    w = int(h * 0.46)
    k = 2
    W, H = w * k, h * k
    im = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    col = ELEMENT[element]
    body = (38, 34, 52)
    edge = max(6, W // 40)

    def shape(fill, grow):
        g = grow
        d.ellipse((W * .32 - g, H * .02 - g, W * .68 + g, H * .17 + g), fill=fill)
        d.rectangle((W * .44 - g, H * .15, W * .56 + g, H * .2), fill=fill)
        d.polygon([(W * .14 - g, H * .2 - g), (W * .86 + g, H * .2 - g), (W * .76 + g, H * .56), (W * .24 - g, H * .56)], fill=fill)
        d.polygon([(W * .14 - g, H * .2 - g), (W * .02 - g, H * .5), (W * .12 + g, H * .52), (W * .24 + g, H * .28)], fill=fill)
        d.polygon([(W * .86 + g, H * .2 - g), (W * .98 + g, H * .5), (W * .88 - g, H * .52), (W * .76 - g, H * .28)], fill=fill)
        d.polygon([(W * .24 - g, H * .55), (W * .49 + g, H * .55), (W * .46 + g, H * .99 + g), (W * .26 - g, H * .99 + g)], fill=fill)
        d.polygon([(W * .51 - g, H * .55), (W * .76 + g, H * .55), (W * .74 + g, H * .99 + g), (W * .54 - g, H * .99 + g)], fill=fill)

    shape(col, edge)
    shape(body, 0)
    font = ImageFont.truetype(FONT, int(W * 0.34))
    d.text((W * .5, H * .36), letter, font=font, fill=col, anchor="mm")
    return im.resize((w, h), Image.LANCZOS)


def placeholder_card(element, letter, w=200, h=244):
    """Карточка героя в бою без рисунка: бюст силуэта на фоне цвета стихии."""
    fig = placeholder_figure(element, letter, h=int(h * 2.1))
    bust = fig.crop((0, 0, fig.width, int(fig.height * 0.5)))
    bust = bust.resize((int(bust.width * w * 0.95 / bust.width), int(bust.height * w * 0.95 / bust.width)), Image.LANCZOS)
    im = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    im.alpha_composite(bust, ((w - bust.width) // 2, h - bust.height))
    return im


def element_icon(element, size=96):
    """Значок стихии: знак стихии на круге её цвета в латунном кольце (пустые места корма в слиянии)."""
    s = size * 4
    im = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    w = s // 22
    col = ELEMENT[element]
    d.ellipse((0, 0, s, s), fill=BRASS_DARK)
    d.ellipse((w, w, s - w, s - w), fill=BRASS)
    d.ellipse((w * 2, w * 2, s - w * 2, s - w * 2), fill=tuple(int(c * .4) for c in col))
    white = (255, 248, 230)
    if element == "wind":
        # Три завитка ветра.
        for y, x0, x1 in ((.34, .2, .72), (.5, .16, .84), (.66, .24, .66)):
            d.line((s * x0, s * y, s * x1, s * y), fill=col, width=w * 2)
            r = s * .07
            d.arc((s * x1 - r, s * y - r * 2, s * x1 + r, s * y), 270, 180, fill=col, width=w * 2)
    elif element == "lightning":
        d.polygon([(s * .58, s * .12), (s * .3, s * .54), (s * .48, s * .54), (s * .4, s * .88),
                   (s * .72, s * .42), (s * .54, s * .42), (s * .66, s * .12)], fill=col, outline=white)
    elif element == "powder":
        # Бомба с запалом (пламя — значок горения, меч — класса «урон»: их не повторяем).
        d.ellipse((s * .24, s * .32, s * .7, s * .78), fill=col, outline=white, width=w // 2)
        d.ellipse((s * .33, s * .42, s * .43, s * .52), fill=(255, 220, 170))
        d.rectangle((s * .52, s * .26, s * .62, s * .36), fill=(120, 80, 50))
        d.line((s * .57, s * .26, s * .66, s * .16), fill=(200, 170, 120), width=w)
        for a in range(0, 360, 45):
            r = np.radians(a)
            d.line((s * .7, s * .13, s * .7 + np.cos(r) * s * .07, s * .13 + np.sin(r) * s * .07), fill=(255, 226, 120), width=w // 2)
    elif element == "steel":
        # Шестерня (меч — уже значок класса «урон»).
        cx, cy, ro, ri = s * .5, s * .5, s * .32, s * .24
        pts = []
        for i in range(16):
            a = i * np.pi / 8 + np.pi / 16
            r = ro if i % 2 == 0 else ri
            for da in (-np.pi / 24, np.pi / 24):
                pts.append((cx + np.cos(a + da) * r, cy + np.sin(a + da) * r))
        d.polygon(pts, fill=col, outline=white)
        d.ellipse((cx - s * .1, cy - s * .1, cx + s * .1, cy + s * .1), fill=tuple(int(c * .4) for c in col))
    elif element == "mist":
        for x, y, r in ((.36, .5, .16), (.56, .44, .2), (.68, .54, .13)):
            d.ellipse((s * (x - r), s * (y - r), s * (x + r), s * (y + r)), fill=col)
        d.rectangle((s * .22, s * .54, s * .8, s * .64), fill=col)
        for y, x0, x1 in ((.74, .26, .62), (.82, .38, .76)):
            d.line((s * x0, s * y, s * x1, s * y), fill=col, width=w)
    return im.resize((size, size), Image.LANCZOS)


def stats_icon(size=96):
    """Кнопка итогов боя: три столбика — урон, лечение, принятое — на латунном круге."""
    s = size * 4
    im = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    w = s // 22
    d.ellipse((0, 0, s, s), fill=BRASS_DARK)
    d.ellipse((w, w, s - w, s - w), fill=BRASS)
    d.ellipse((w * 2, w * 2, s - w * 2, s - w * 2), fill=WOOD_DARK)
    for x, h, col in ((.3, .44, (226, 84, 60)), (.5, .3, (90, 200, 110)), (.7, .38, (90, 150, 230))):
        d.rounded_rectangle((s * (x - .07), s * (.74 - h), s * (x + .07), s * .74), s // 40, fill=col)
    d.line((s * .2, s * .76, s * .8, s * .76), fill=PARCHMENT, width=w)
    return im.resize((size, size), Image.LANCZOS)


def energy_icon(size=96):
    """Энергия ульты: молния на голубом круге (как полоса энергии в бою)."""
    s = size * 4
    im = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    d.ellipse((0, 0, s, s), fill=(30, 70, 120), outline=(150, 220, 255), width=s // 18)
    d.polygon([(s * .58, s * .12), (s * .3, s * .54), (s * .48, s * .54), (s * .4, s * .88),
               (s * .72, s * .42), (s * .54, s * .42), (s * .66, s * .12)], fill=(150, 230, 255))
    return im.resize((size, size), Image.LANCZOS)


def lock_icon(size=96):
    """Замок закрытой ячейки."""
    s = size * 4
    im = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    w = s // 14
    d.arc((s * .28, s * .1, s * .72, s * .6), 180, 360, fill=(200, 200, 210), width=w)
    d.line((s * .28 + w / 2, s * .35, s * .28 + w / 2, s * .48), fill=(200, 200, 210), width=w)
    d.line((s * .72 - w / 2, s * .35, s * .72 - w / 2, s * .48), fill=(200, 200, 210), width=w)
    d.rounded_rectangle((s * .18, s * .44, s * .82, s * .9), s // 14, fill=BRASS, outline=BRASS_DARK, width=s // 40)
    d.ellipse((s * .44, s * .56, s * .56, s * .68), fill=WOOD_DARK)
    d.rectangle((s * .475, s * .64, s * .525, s * .78), fill=WOOD_DARK)
    return im.resize((size, size), Image.LANCZOS)


def goal_icon(kind, size=96):
    """Цели звёзд этапа: флаг — победа, трое бойцов — без павших, песочные часы — до хода N."""
    s = size * 4
    im = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    w = s // 22
    d.ellipse((0, 0, s, s), fill=BRASS_DARK)
    d.ellipse((w, w, s - w, s - w), fill=BRASS)
    d.ellipse((w * 2, w * 2, s - w * 2, s - w * 2), fill=WOOD_DARK)
    light = (250, 236, 200)
    if kind == "win":
        d.rectangle((s * .3, s * .2, s * .35, s * .82), fill=light)
        d.polygon([(s * .35, s * .22), (s * .74, s * .32), (s * .35, s * .5)], fill=(220, 70, 60))
    elif kind == "alive":
        green = (110, 210, 120)
        for x, y, r in ((.3, .42, .1), (.7, .42, .1), (.5, .36, .12)):
            d.ellipse((s * (x - r), s * (y - r), s * (x + r), s * (y + r)), fill=green)
        for x, y, r in ((.3, .7, .16), (.7, .7, .16), (.5, .66, .19)):
            d.pieslice((s * (x - r), s * (y - r * .8), s * (x + r), s * (y + r * 1.2)), 180, 360, fill=green)
        d.line((s * .2, s * .76, s * .8, s * .76), fill=green, width=w // 2)
    elif kind == "squad":
        # Один боец: «не больше N героев в отряде».
        green = (110, 210, 120)
        d.ellipse((s * .38, s * .22, s * .62, s * .46), fill=green)
        d.pieslice((s * .26, s * .48, s * .74, s * .96), 180, 360, fill=green)
    elif kind == "turns":
        d.polygon([(s * .3, s * .2), (s * .7, s * .2), (s * .52, s * .5), (s * .7, s * .8), (s * .3, s * .8), (s * .48, s * .5)], fill=light)
        d.polygon([(s * .38, s * .3), (s * .62, s * .3), (s * .5, s * .45)], fill=(230, 190, 90))
        d.polygon([(s * .5, s * .58), (s * .64, s * .76), (s * .36, s * .76)], fill=(230, 190, 90))
        d.rectangle((s * .26, s * .16, s * .74, s * .22), fill=(150, 100, 50))
        d.rectangle((s * .26, s * .78, s * .74, s * .84), fill=(150, 100, 50))
    return im.resize((size, size), Image.LANCZOS)


def no_icon(size=96):
    """Запрет поверх значка класса: красное кольцо с косой чертой."""
    s = size * 4
    im = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    w = s // 11
    d.ellipse((w, w, s - w, s - w), outline=(220, 50, 40), width=w)
    d.line((s * .27, s * .27, s * .73, s * .73), fill=(220, 50, 40), width=w)
    return im.resize((size, size), Image.LANCZOS)


def tinted_enemies():
    """Медальоны врагов на рисунке прежних (`tint` в data/animated.json): готовый медальон
    исходного врага, перекрашенный внутри кольца. `python3 tools/make_ui.py tinted`."""
    anim = json.load(open("data/animated.json"))
    for unit, art in anim.items():
        if "tint" not in art:
            continue
        base = Path(art["sheet"]).stem
        im = Image.open(OUT / f"unit_{base}.png").convert("RGBA")
        a = np.asarray(im).astype(float)
        h, w = a.shape[:2]
        yy, xx = np.mgrid[0:h, 0:w]
        inner = (np.hypot(xx - w / 2, yy - h / 2) / (w / 2) < 0.86)[:, :, None]
        a[:, :, :3] = np.where(inner, a[:, :, :3] * np.array(art["tint"])[None, None, :], a[:, :, :3])
        Image.fromarray(np.clip(a, 0, 255).astype(np.uint8), "RGBA").save(OUT / f"unit_{unit}.png")
        print("  ", f"unit_{unit}.png")


def symbol_icons():
    """Значки стихий и итогов боя: `python3 tools/make_ui.py symbols`."""
    for element in ELEMENT:
        save(f"element_{element}.png", element_icon(element))
    save("icon_stats.png", stats_icon())
    save("icon_energy.png", energy_icon())
    save("icon_lock.png", lock_icon())
    for kind in ("win", "alive", "turns", "squad"):
        save(f"goal_{kind}.png", goal_icon(kind))
    save("goal_no.png", no_icon())


def placeholder_skill(element, slot, size=128):
    """Значок умения без рисунка: круг стихии в латунном кольце, знак — по месту (удар, умение, ульта)."""
    s = size * 4
    im = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    w = s // 22
    col = ELEMENT[element]
    d.ellipse((0, 0, s, s), fill=BRASS_DARK)
    d.ellipse((w, w, s - w, s - w), fill=BRASS)
    d.ellipse((w * 2, w * 2, s - w * 2, s - w * 2), fill=tuple(int(c * .55) for c in col))
    white = (255, 248, 230)
    if slot == 0:
        d.polygon([(s * .3, s * .74), (s * .36, s * .8), (s * .74, s * .32), (s * .74, s * .22), (s * .64, s * .26)], fill=white)
    elif slot == 1:
        pts = []
        for i in range(10):
            a = -np.pi / 2 + i * np.pi / 5
            r = s * (.3 if i % 2 == 0 else .13)
            pts.append((s * .5 + np.cos(a) * r, s * .5 + np.sin(a) * r))
        d.polygon(pts, fill=white)
    else:
        for i in range(12):
            a = i * np.pi / 6
            d.line((s * .5 + np.cos(a) * s * .12, s * .5 + np.sin(a) * s * .12, s * .5 + np.cos(a) * s * .32, s * .5 + np.sin(a) * s * .32), fill=white, width=w)
        d.ellipse((s * .38, s * .38, s * .62, s * .62), fill=white)
    return im.resize((size, size), Image.LANCZOS)


def placeholders():
    """Заглушки героев без рисунка: `python3 tools/make_ui.py placeholders`. Рисованные не трогает."""
    anim = json.load(open("data/animated.json"))
    for h in json.load(open("data/heroes.json")):
        hid = h["id"]
        if hid in anim:
            continue
        letter = h["name"][0]
        save(f"hero_{hid}.png", medallion(hid, h["element"], "HERO", h["name"], anim))
        save(f"full_{hid}.png", placeholder_figure(h["element"], letter))
        save(f"battle/card_{hid}.png", placeholder_card(h["element"], letter))
        for slot in range(3):
            save(f"skill_{hid}_{slot}.png", placeholder_skill(h["element"], slot))


def passive_icons():
    """Значки статусов и пассивок героев: `python3 tools/make_ui.py passives`."""
    for kind in STATUS:
        save(f"status_{kind}.png", status_icon(kind))
    for h in json.load(open("data/heroes.json")):
        if "passive" in h:
            save(f"passive_{h['id']}.png", passive_icon(h["id"], h["element"], h["passive"]["type"]))


def loot_icons():
    """Сундуки, слоты снаряжения, классы и Склад: `python3 tools/make_ui.py loot`."""
    for kind in CHESTS:
        save(f"icon_chest_{kind}.png", chest_icon(kind, 160))
        save(f"icon_chest_{kind}_open.png", chest_open_icon(kind, 160))
    save("icon_letters.png", letters_icon())
    for kind in ("gear_weapon", "gear_coat", "gear_boots", "gear_charm"):
        save(f"icon_{kind}.png", gear_icon(kind))
    for kind in ("tank", "damage", "support"):
        save(f"class_{kind}.png", gear_icon(f"class_{kind}"))
    save("icon_hold.png", gear_icon("icon_hold"))


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    save("card.png", parchment())
    make_buttons()
    save("plank.png", plank())
    for kind in ("silver", "planks", "ether", "journals", "doubloons", "charts", "details", "supplies"):
        save(f"icon_{kind}.png", icon(kind))
    save("pill.png", pill())
    for kind in ("hp", "atk", "def", "spd"):
        save(f"stat_{kind}.png", ink_icon(kind))
    for rarity in ("R", "SR", "SSR"):
        save(f"badge_{rarity.lower()}.png", badge(rarity))
    heroes = json.load(open("data/heroes.json"))
    anim = json.load(open("data/animated.json"))
    for h in heroes:
        save(f"hero_{h['id']}.png", medallion(h["id"], h["element"], "HERO", h["name"], anim))
        save(f"full_{h['id']}.png", figure(h["id"], anim))
    # Враги в очереди ходов — медальоны в красном кольце.
    for e in json.load(open("data/enemies.json")):
        save(f"unit_{e['id']}.png", medallion(e["id"], e["element"], "ENEMY", e["name"], anim))


def wave_icons():
    """Процедурные иконки Sky-Aether для новых систем (Волны 1–3): `python3 tools/make_ui.py wave_icons`."""
    import math
    specs = {
        "icon_market": ((196, 134, 46), (250, 224, 152), "scales"),
        "icon_captain": ((44, 98, 168), (248, 214, 112), "star"),
        "icon_arena_medals": ((188, 64, 54), (252, 220, 130), "medal"),
        "icon_abyss_shards": ((42, 132, 176), (170, 240, 255), "crystal"),
        "icon_corsair_tokens": ((156, 78, 186), (255, 224, 140), "coin"),
        "icon_relic": ((132, 74, 192), (242, 210, 255), "compass"),
        "icon_pass": ((182, 126, 42), (255, 238, 178), "scroll"),
        "icon_codex": ((56, 116, 148), (235, 225, 198), "book"),
        "icon_trials": ((46, 144, 116), (218, 255, 232), "tower"),
        "icon_drift": ((54, 110, 196), (195, 236, 255), "vortex"),
        "icon_puzzle": ((176, 98, 52), (255, 228, 176), "chess"),
        "icon_treasure": ((198, 144, 38), (255, 240, 170), "cross"),
    }
    OUT.mkdir(parents=True, exist_ok=True)
    for name, (bg, fg, shape) in specs.items():
        s = 256
        im = Image.new("RGBA", (s, s), (0, 0, 0, 0))
        d = ImageDraw.Draw(im)
        # Латунный медальон-подложка
        d.ellipse((10, 10, s - 10, s - 10), fill=(214, 168, 72, 255), outline=(92, 62, 22, 255), width=6)
        d.ellipse((24, 24, s - 24, s - 24), fill=(*bg, 255), outline=(252, 228, 162, 220), width=4)
        c = s // 2
        if shape == "scales":
            d.line((c, 58, c, 190), fill=fg, width=10)
            d.line((64, 96, 192, 96), fill=fg, width=10)
            d.polygon([(54, 148), (94, 148), (74, 102)], outline=fg, fill=(*fg, 190))
            d.polygon([(162, 148), (202, 148), (182, 102)], outline=fg, fill=(*fg, 190))
            d.rectangle((92, 186, 164, 200), fill=fg)
        elif shape == "star":
            pts = []
            for i in range(10):
                ang = -math.pi / 2 + i * math.pi / 5
                rad = 74 if i % 2 == 0 else 32
                pts.append((c + math.cos(ang) * rad, c + math.sin(ang) * rad))
            d.polygon(pts, fill=fg, outline=(120, 82, 20, 255))
        elif shape == "medal":
            d.polygon([(84, 52), (120, 52), (132, 118), (96, 118)], fill=(235, 195, 105, 255))
            d.polygon([(172, 52), (136, 52), (124, 118), (160, 118)], fill=(235, 195, 105, 255))
            d.ellipse((78, 104, 178, 204), fill=fg, outline=(128, 86, 22, 255), width=6)
            d.ellipse((98, 124, 158, 184), outline=(188, 64, 54, 255), width=5)
        elif shape == "crystal":
            d.polygon([(c, 44), (178, 110), (156, 202), (100, 202), (78, 110)], fill=fg, outline=(28, 72, 108, 255))
            d.polygon([(c, 44), (144, 114), (c, 196), (112, 114)], fill=(255, 255, 255, 160))
        elif shape == "coin":
            d.ellipse((62, 62, 194, 194), fill=fg, outline=(112, 56, 142, 255), width=6)
            d.polygon([(c, 84), (162, c), (c, 172), (94, c)], fill=(*bg, 255))
        elif shape == "compass":
            d.ellipse((62, 62, 194, 194), outline=fg, width=8)
            d.polygon([(c, 50), (144, c), (c, 206), (112, c)], fill=fg)
            d.polygon([(50, c), (c, 112), (206, c), (c, 144)], fill=(*fg, 190))
        elif shape == "scroll":
            d.rounded_rectangle((74, 56, 182, 200), radius=16, fill=fg, outline=(110, 74, 24, 255), width=5)
            for y in (92, 122, 152, 174):
                d.line((96, y, 160, y), fill=(*bg, 255), width=7)
        elif shape == "book":
            d.rounded_rectangle((68, 56, 188, 200), radius=12, fill=fg, outline=(36, 72, 98, 255), width=5)
            d.line((96, 58, 96, 198), fill=(*bg, 255), width=8)
            d.ellipse((124, 102, 164, 142), fill=(*bg, 255))
        elif shape == "tower":
            d.polygon([(92, 198), (104, 82), (152, 82), (164, 198)], fill=fg)
            d.rectangle((86, 62, 170, 86), fill=fg)
            d.rectangle((116, 144, 140, 198), fill=(*bg, 255))
        elif shape == "vortex":
            for r, w in [(68, 8), (44, 7), (22, 6)]:
                d.arc((c - r, c - r, c + r, c + r), 20, 290, fill=fg, width=w)
            d.ellipse((c - 10, c - 10, c + 10, c + 10), fill=fg)
        elif shape == "chess":
            d.ellipse((100, 62, 156, 118), fill=fg)
            d.polygon([(92, 192), (108, 116), (148, 116), (164, 192)], fill=fg)
            d.rectangle((78, 186, 178, 202), fill=fg)
        elif shape == "cross":
            d.line((76, 76, 180, 180), fill=fg, width=20)
            d.line((180, 76, 76, 180), fill=fg, width=20)
        im.resize((96, 96), Image.LANCZOS).save(OUT / f"{name}.png")
        print("  ", f"{name}.png")


if __name__ == "__main__":
    if sys.argv[1:2] == ["wave_icons"]:
        wave_icons()
        sys.exit()
    if sys.argv[1:2] == ["sheets"]:
        cut_sheets(sys.argv[2:])
        sys.exit()
    if sys.argv[1:2] == ["buttons"]:
        make_buttons()
        sys.exit()
    if sys.argv[1:2] == ["enemies"]:
        make_enemy_medallions()
        sys.exit()
    if sys.argv[1:2] == ["goals"]:
        make_goal_icons()
        sys.exit()
    if sys.argv[1:2] == ["heroes"]:
        # Портрет и фигура только названных героев и боссов: остальных не трогаем.
        anim = json.load(open("data/animated.json"))
        for h in json.load(open("data/heroes.json")):
            if h["id"] in sys.argv[2:]:
                save(f"hero_{h['id']}.png", medallion(h["id"], h["element"], "HERO", h["name"], anim))
                save(f"full_{h['id']}.png", figure(h["id"], anim))
        for e in json.load(open("data/enemies.json")):
            if e["id"] in sys.argv[2:]:
                save(f"unit_{e['id']}.png", medallion(e["id"], e["element"], "ENEMY", e["name"], anim))
        sys.exit()
    if sys.argv[1:] == ["passives"]:
        OUT.mkdir(parents=True, exist_ok=True)
        passive_icons()
    elif sys.argv[1:] == ["placeholders"]:
        OUT.mkdir(parents=True, exist_ok=True)
        placeholders()
        passive_icons()
    elif sys.argv[1:] == ["tinted"]:
        tinted_enemies()
    elif sys.argv[1:] == ["symbols"]:
        OUT.mkdir(parents=True, exist_ok=True)
        symbol_icons()
    elif sys.argv[1:] == ["loot"]:
        OUT.mkdir(parents=True, exist_ok=True)
        loot_icons()
    else:
        main()
        loot_icons()
        passive_icons()
        symbol_icons()
    # Последними: рисованное не должно затираться временным.
    cut_sheets()
