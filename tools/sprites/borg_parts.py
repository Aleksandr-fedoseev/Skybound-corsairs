#!/usr/bin/env python3
"""Части куклы Борга для Blender: слои из art/2d/borg/redesign/ → art/2d/borg/puppet/*.png.

  python3 tools/sprites/borg_parts.py

Все слои нарисованы в одной рамке 1512×2688 и совпадают по месту, поэтому части режутся
масками без подгонки. Зелёный фон вычитается как доля цвета: белых и зелёных краёв не остаётся.
"""
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "art/2d/borg/redesign"
OUT = ROOT / "art/2d/borg/puppet"
SIZE = (1512, 2688)


def load(name: str) -> np.ndarray:
    return np.asarray(Image.open(SRC / f"{name}.png").convert("RGB").resize(SIZE)).astype(float)


def key(rgb: np.ndarray) -> np.ndarray:
    """Зелёный фон → прозрачность, цвет края — без примеси фона."""
    bg = np.median(rgb[:60, :].reshape(-1, 3), axis=0)
    green = rgb[..., 1] - np.maximum(rgb[..., 0], rgb[..., 2])
    a = 1 - np.clip((green - 6) / (bg[1] - max(bg[0], bg[2]) - 14), 0, 1)
    a[a < 0.04] = 0
    col = (rgb - (1 - a[..., None]) * bg) / np.maximum(a[..., None], 0.04)
    # Остаток зелёного в полупрозрачной кромке.
    lim = np.maximum(col[..., 0], col[..., 2])
    edge = np.asarray(Image.fromarray((a * 255).astype(np.uint8)).filter(ImageFilter.MinFilter(7))) < 250
    col[..., 1] = np.where(edge, np.minimum(col[..., 1], lim), col[..., 1])
    # Контур у края: вычитание фона делает его красным — возвращаем тёмную тушь.
    lum = col.clip(0, 255) @ np.array([0.3, 0.59, 0.11])
    ink = (edge * np.clip((125 - lum) / 50, 0, 1))[..., None]
    col = col * (1 - ink) + (lum[..., None] * 0.8 * np.array([1.0, 0.84, 0.86])) * ink
    return np.dstack([col.clip(0, 255), a * 255])


def poly(points, blur=1.2) -> np.ndarray:
    m = Image.new("L", SIZE, 0)
    ImageDraw.Draw(m).polygon(points, fill=255)
    return np.asarray(m.filter(ImageFilter.GaussianBlur(blur))).astype(float) / 255


def save(name: str, rgba: np.ndarray, mask=None) -> None:
    out = rgba.copy()
    if mask is not None:
        out[..., 3] *= mask
    im = Image.fromarray(out.round().astype(np.uint8), "RGBA")
    im.save(OUT / f"{name}.png")
    print(name, im.getbbox())


def grid(points):
    """Точки, снятые с разметки (картинка 1050 px по ширине от точки 80,400)."""
    return [(80 + x * 4 / 3, 400 + y * 4 / 3) for x, y in points]


# Наплечник: внешний край с запасом (там фон), внутренний — по контуру.
PAULDRON = grid([(286, 158), (312, 158), (350, 168), (382, 190), (404, 215), (424, 245), (438, 285), (440, 312),
                 (428, 348), (410, 380), (396, 392), (372, 386), (346, 402), (322, 428), (302, 434), (286, 430),
                 (262, 460), (244, 456), (214, 434), (174, 412), (118, 410), (120, 340), (160, 270), (225, 200), (276, 195)])
SCARF = grid([(30, 60), (300, 60), (440, 130), (430, 165), (408, 192), (384, 186), (352, 168), (312, 158), (285, 162), (274, 192), (226, 204), (30, 270)])
# Правый рукав — отдельно от туловища: рука уходит в замах над головой. Шов — по пройме.
SEAM = [(650, 790), (602, 920), (547, 1040), (506, 1116)]
# Сам рукав — только вокруг плеча: без ворота, ремня и шарфа, иначе они торчат при взмахе.
SLEEVE_R = [(630, 900), (571, 1044), (532, 1116), (505, 1150), (150, 1170), (150, 900), (250, 770), (340, 720), (440, 705), (530, 740), (600, 800)]
# Пройма: ворот выше неё и ремень ниже остаются целыми.
ARMHOLE = SEAM + [(150, 1116), (150, 560), (540, 560), (562, 690), (640, 740)]
# Где туловище берётся из основного рисунка: там верный шрам, рубаха и ботинки.
ORIGINAL = [
    [(690, 425), (1000, 425), (1010, 700), (1040, 900), (1060, 1180), (1040, 1240), (800, 1370), (570, 1410), (550, 1160), (650, 940), (700, 800), (690, 600)],
    [(170, 1900), (520, 1950), (525, 2360), (170, 2360)],
    [(985, 1790), (1290, 1790), (1390, 2100), (1390, 2240), (960, 2240)],
]
# Кулак рисуется второй раз поверх цепи — с теми же костями.
FIST_L = [(1185, 1010), (1450, 1010), (1450, 1310), (1235, 1310), (1190, 1200)]


def link(face: bool) -> Image.Image:
    """Звено цепи: плашмя (кольцо) или ребром — тёмное железо с бликом, ржавчиной и контуром."""
    k, w, h = 8, (36 if face else 17), 60
    size = (w * k, h * k)

    def ring(inset, hole):
        m = Image.new("L", size, 0)
        d = ImageDraw.Draw(m)
        o = inset * k
        d.rounded_rectangle([o, o, size[0] - o, size[1] - o], size[0] / 2 - o, fill=255)
        if face:
            i = hole * k
            d.rounded_rectangle([i, i, size[0] - i, size[1] - i], max(2, size[0] / 2 - i), fill=0)
        return np.asarray(m).astype(float) / 255

    shape, metal = ring(0, 11.5), ring(2.6, 8.8)
    yy, xx = np.mgrid[0:size[1], 0:size[0]] / k
    # Объём: свет слева сверху, тень справа снизу; мазки кистью.
    rng = np.random.default_rng(3 if face else 5)
    brush = Image.fromarray((rng.random((14, 9)) * 255).astype(np.uint8)).resize(size, Image.Resampling.BICUBIC)
    brush = np.asarray(brush).astype(float) / 255 - 0.5
    inner = np.asarray(Image.fromarray((metal * 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(2.2 * k))).astype(float) / 255
    gy, gx = np.gradient(inner)
    light = np.clip(0.42 + 9.0 * (gx + gy) + 0.30 * brush - 0.10 * (yy / h - 0.5), 0, 1)[..., None]
    col = np.array([44, 42, 52]) * (1 - light) + np.array([168, 172, 186]) * light
    spec = np.clip((light - 0.80) / 0.08, 0, 1) * 0.8
    col = col * (1 - spec) + np.array([232, 238, 246]) * spec
    rust = np.clip((-brush[..., None] - 0.22) / 0.10, 0, 1) * 0.6
    col = col * (1 - rust) + np.array([124, 70, 44]) * rust
    col = col * metal[..., None] + np.array([26, 20, 26]) * (1 - metal[..., None])
    im = Image.fromarray(np.dstack([col, shape * 255]).clip(0, 255).astype(np.uint8), "RGBA")
    return im.resize((w * 2, h * 2), Image.Resampling.LANCZOS)


def shell() -> Image.Image:
    """Стальной щит ульты: яркая кромка, почти прозрачная середина, грани, блик слева сверху."""
    w, h = 900, 1200
    yy, xx = np.mgrid[0:h, 0:w]
    u, v = (xx - w / 2) / (w * 0.47), (yy - h / 2) / (h * 0.47)
    r = np.hypot(u, v)
    rim = np.exp(-(((r - 0.93) / 0.055) ** 2)) + 0.45 * np.clip(r, 0, 1) ** 5 * (r < 0.96)
    grid = Image.new("L", (w, h), 0)
    d = ImageDraw.Draw(grid)
    a = 62  # шестигранник
    for j in range(-1, int(h / (a * 1.5)) + 2):
        for i in range(-1, int(w / (a * 1.732)) + 2):
            cx, cy = (i + 0.5 * (j % 2)) * a * 1.732, j * a * 1.5
            pts = [(cx + a * np.sin(k * np.pi / 3), cy + a * np.cos(k * np.pi / 3)) for k in range(7)]
            d.line(pts, fill=255, width=4)
    lines = np.asarray(grid.filter(ImageFilter.GaussianBlur(1.5))).astype(float) / 255 * (r < 0.95)
    shine = np.exp(-(((r - 0.80) / 0.05) ** 2)) * np.clip(-(u + v) - 0.75, 0, 1) * 1.6
    alpha = np.clip(0.85 * rim + lines * (0.10 + 0.40 * np.clip(r, 0, 1) ** 3) + shine + 0.05 * (r < 0.95), 0, 1)
    white = np.clip(0.55 * rim + shine, 0, 1)[..., None]
    col = np.array([92, 186, 238]) * (1 - white) + np.array([236, 250, 255]) * white
    return Image.fromarray(np.dstack([col, alpha * 255]).clip(0, 255).astype(np.uint8), "RGBA")


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    body, torso, arms, hook = (key(load(n)) for n in ("body", "torso", "arms", "hook"))
    final = key(load("final"))
    for area in ORIGINAL:
        m = poly(area, 9)[..., None]
        torso = torso * (1 - m) + final * m
    x = np.arange(SIZE[0])[None, :]
    # Туловище без рукава; край проймы — тёмный контур, как у остальных линий.
    ink = Image.new("L", SIZE, 0)
    ImageDraw.Draw(ink).line(SEAM, fill=255, width=8, joint="curve")
    ink = np.asarray(ink.filter(ImageFilter.GaussianBlur(1.2))).astype(float)[..., None] / 255
    bare = torso.copy()
    bare[..., :3] = bare[..., :3] * (1 - ink) + np.array([38, 28, 32]) * ink
    PELVIS = [(0, 0), (1512, 0), (1512, 1445), (1120, 1450), (985, 1540), (790, 1650), (600, 1610), (400, 1590), (0, 1560)]
    save("torso", bare, (1 - poly(ARMHOLE)) * poly(PELVIS, 14))
    # Ноги отдельно, с запасом под рубахой: в беге они перекрещиваются.
    save("leg_r", torso, poly([(0, 1440), (520, 1400), (800, 1440), (800, 1700), (700, 2688), (0, 2688)], 4))
    save("leg_l", torso, poly([(780, 1440), (1060, 1390), (1512, 1420), (1512, 2688), (860, 2688), (780, 1700)], 4))
    # Подкладка под проймой: рубаха за швом, чтобы при повороте руки не было щели.
    save("armpit", torso, poly([(655, 780), (602, 920), (547, 1040), (512, 1100), (478, 1096), (492, 1030), (535, 910), (580, 760)], 3))
    save("sleeve_r", torso, poly(SLEEVE_R))
    save("pauldron", body, poly(PAULDRON))
    save("scarf", body, poly(SCARF))
    save("arm_r", arms, (x < 760).astype(float))
    # Верх руки прячется в рукаве; острый конец плеча срезан, чтобы не вылезал при рывке.
    y = np.arange(SIZE[1])[:, None]
    save("arm_l", arms, (x >= 760) * np.clip((y - 900) / 30, 0, 1))
    save("fist_l", arms, poly(FIST_L, 3))
    if (SRC / "open.png").exists():  # правая рука с раскрытой ладонью — после броска
        save("arm_r_open", key(load("open")), (x < 760).astype(float))
    save("hook", hook)
    # Лица — накладки на голову с мягким краем: веки, крик, стиснутые зубы.
    eyes = [(765, 545), (960, 555), (955, 645), (775, 632)]
    face = [(770, 530), (955, 535), (960, 640), (935, 760), (860, 790), (780, 760), (745, 650)]
    for name, area in (("blink", eyes), ("roar", face), ("grit", face)):
        if (SRC / f"{name}.png").exists():
            save(name, key(load(name)), poly(area, 7))
    shell().save(OUT / "shell.png")
    link(True).save(OUT / "link_face.png")
    link(False).save(OUT / "link_edge.png")
    for face, name in ((True, "face"), (False, "edge")):  # броня ульты — светлая сталь с голубым отливом
        a = np.asarray(link(face)).astype(float).copy()
        lum = a[..., :3].mean(-1, keepdims=True)
        lit = np.clip((lum - 40) / 40, 0, 1)
        a[..., :3] = a[..., :3] * (1 - lit) + np.clip(lum * 1.55 + 34, 0, 255) * np.array([0.86, 0.97, 1.06]) * lit
        Image.fromarray(a.clip(0, 255).astype(np.uint8), "RGBA").save(OUT / f"plate_{name}.png")


if __name__ == "__main__":
    main()
