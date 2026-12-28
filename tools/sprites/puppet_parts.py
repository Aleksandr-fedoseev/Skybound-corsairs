#!/usr/bin/env python3
"""Части куклы героя: слои art/2d/<герой>/puppet_src/ → art/2d/<герой>/puppet/*.png.

  python3 tools/sprites/puppet_parts.py ren

Слои нарисованы в одной рамке 1512×2688 и совпадают по месту: части режутся масками.
Вырезка фона — как у Борга (borg_parts.py).
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
SIZE = (1512, 2688)
SRC = OUT = None


def load(name, keep=None):
    """Слой без фона. `keep` — многоугольник, где зелёное — часть рисунка (глаза Каи)."""
    from borg_parts import key
    rgb = np.asarray(Image.open(SRC / f"{name}.png").convert("RGB").resize(SIZE, Image.Resampling.LANCZOS)).astype(float)
    out = tidy(key(rgb))
    if keep:
        m = poly(keep, 1)[..., None]
        out = out * (1 - m) + np.dstack([rgb, np.full(rgb.shape[:2], 255.0)]) * m
    return out


def poly(points, blur=1.2):
    m = Image.new("L", SIZE, 0)
    ImageDraw.Draw(m).polygon(points, fill=255)
    return np.asarray(m.filter(ImageFilter.GaussianBlur(blur))).astype(float) / 255


def tidy(rgba):
    """Шум фона: полупрозрачное остаётся только у плотного рисунка."""
    solid = Image.fromarray(((rgba[..., 3] > 190) * 255).astype(np.uint8)).reduce(4)
    near = np.asarray(solid.point(lambda v: 255 * (v > 200)).filter(ImageFilter.MaxFilter(7))) > 0
    rgba[..., 3] *= near.repeat(4, 0).repeat(4, 1)[:rgba.shape[0], :rgba.shape[1]]
    return rgba


def save(name, rgba, mask=None):
    out = rgba.copy()
    if mask is not None:
        out[..., 3] *= mask
    im = Image.fromarray(out.round().astype(np.uint8), "RGBA")
    im.save(OUT / f"{name}.png")
    print(name, im.getbbox())


def ren():
    torso, arms, coat, saber = (load(n) for n in ("torso", "arms", "coat", "saber"))
    x = np.arange(SIZE[0])[None, :]
    save("torso", torso, poly([(0, 0), (1512, 0), (1512, 1290), (960, 1300), (800, 1400), (640, 1330), (0, 1300)], 8))
    # Ноги — с запасом под рубахой; рубаха и ремни на этом запасе закрашены цветом штанов.
    legs, y = torso.copy(), np.arange(SIZE[1])[:, None]
    lum = legs[..., :3].mean(-1)
    warm = legs[..., 0] - legs[..., 2]
    legs[(y < 1385) & ((lum > 75) | (warm > 14))] = (33, 33, 38, 255)
    legs[..., 3] = np.minimum(legs[..., 3], torso[..., 3])
    split = [(800, 1270), (792, 1420), (752, 1600), (745, 1850), (700, 2300)]
    save("leg_r", legs, poly([(0, 1270), *split, (0, 2300)]))
    save("leg_l", legs, poly([(1512, 1270), *split, (1512, 2300)]))
    save("arm_r", arms, (x < 760).astype(float))
    save("arm_l", arms, (x >= 760).astype(float))
    save("coat", coat)
    save("saber", saber)
    save("back", load("back"))
    face = [(690, 590), (860, 600), (850, 690), (800, 745), (740, 740), (690, 690)]
    eyes = [(700, 610), (850, 615), (845, 665), (705, 665)]
    for name, area in (("blink", eyes), ("roar", face), ("grit", face)):
        save(name, load(name), poly(area, 5))


def kaya():
    eyes = [(655, 655), (735, 650), (760, 670), (812, 665), (812, 715), (770, 722), (735, 712), (655, 712)]
    torso, arms = load("torso", eyes), load("arms")
    x, y = np.arange(SIZE[0])[None, :], np.arange(SIZE[1])[:, None]
    save("torso", torso, poly([(0, 0), (1512, 0), (1512, 1440), (880, 1440), (760, 1480), (640, 1490), (520, 1450), (0, 1440)], 8))
    # Шорты под поясом и кушаком закрашены: нога поворачивается — второй кушак не вылезает.
    legs = torso.copy()
    lum, warm = legs[..., :3].mean(-1), legs[..., 0] - legs[..., 2]
    legs[(y < 1500) & (x > 555) & (x < 900) & ((lum > 70) | (warm > 14))] = (40, 41, 44, 255)
    legs[..., 3] = np.minimum(legs[..., 3], torso[..., 3])
    split = [(735, 1380), (735, 1580), (725, 1700), (690, 1900), (680, 2450)]
    save("leg_r", legs, poly([(0, 1380), *split, (0, 2450)]))
    save("leg_l", legs, poly([(1512, 1380), *split, (1512, 2450)]))
    save("hips", legs, poly([(585, 1380), (880, 1380), (870, 1490), (770, 1565), (700, 1565), (600, 1490)], 3))  # подкладка: щели между штанинами нет
    save("arm_r", arms, (x < 715).astype(float))
    save("arm_l", arms, (x >= 715).astype(float))
    save("pistol", load("pistol"))
    face = [(610, 640), (840, 640), (835, 740), (790, 800), (720, 815), (640, 770)]
    save("blink", load("blink"), poly([(630, 645), (825, 645), (825, 730), (630, 730)], 5))
    for name in ("roar", "grit"):
        save(name, load(name, eyes), poly(face, 5))


def magenta(name):
    """Слой на пурпурном фоне (зелёная склянка): вычитаем долю пурпурного."""
    rgb = np.asarray(Image.open(SRC / f"{name}.png").convert("RGB").resize(SIZE, Image.Resampling.LANCZOS)).astype(float)
    bg = np.median(rgb[:60].reshape(-1, 3), axis=0)
    pink = np.minimum(rgb[..., 0], rgb[..., 2]) - rgb[..., 1]
    a = 1 - np.clip((pink - 10) / (min(bg[0], bg[2]) - bg[1] - 30), 0, 1)
    col = (rgb - (1 - a[..., None]) * bg) / np.maximum(a[..., None], 0.06)
    lim = np.maximum(col[..., 1], 60)
    edge = a < 0.98
    for c in (0, 2):
        col[..., c] = np.where(edge, np.minimum(col[..., c], lim), col[..., c])
    return tidy(np.dstack([col.clip(0, 255), a * 255]))


def strap():
    """Ремень сумки: кожаная полоса с плеча к кольцу сумки, с тушью по краям и строчкой."""
    im = Image.new("RGBA", SIZE)
    d = ImageDraw.Draw(im)
    t = np.linspace(0, 1, 40)
    mid = [(905 + 78 * k + 14 * np.sin(np.pi * k), 560 + 655 * k) for k in t]
    for width, col in ((44, (38, 26, 26, 255)), (34, (104, 72, 54, 255)), (20, (122, 86, 64, 255))):
        d.line(mid, fill=col, width=width, joint="curve")
    d.ellipse([958, 1185, 1018, 1245], outline=(38, 26, 26, 255), width=16)
    d.ellipse([962, 1189, 1014, 1241], outline=(206, 164, 92, 255), width=9)
    return np.asarray(im.filter(ImageFilter.GaussianBlur(0.8))).astype(float)


def mei():
    torso, arms, cape = (load(n) for n in ("torso", "arms", "cape"))
    x, y = np.arange(SIZE[0])[None, :], np.arange(SIZE[1])[:, None]
    hem = [(470, 1350), (540, 1392), (650, 1422), (800, 1446), (890, 1424), (960, 1420), (1060, 1380), (1160, 1300)]
    save("torso", torso, poly([(0, 0), (1512, 0), (1512, 1290), *hem[::-1], (0, 1350)], 1.5))
    # Бёдра под юбкой: продолжаем вверх строку сразу под подолом.
    legs = torso.copy()
    legs[1240:1456] = torso[1456]
    legs[..., 3] *= poly([(600, 1240), (1000, 1240), (1040, 1400), (1512, 1450), (1512, 2688), (0, 2688), (0, 1450), (540, 1400)], 2)
    split = [(797, 1240), (797, 1530), (755, 1900), (700, 2300), (700, 2688)]
    save("leg_r", legs, poly([(0, 1240), *split, (0, 2688)]))
    save("leg_l", legs, poly([(1512, 1240), *split, (1512, 2688)]))
    save("arm_r", arms, (x < 800).astype(float))
    save("arm_l", arms, (x >= 800) * np.clip((y - 612) / 26, 0, 1))  # верх плеча прячет накидка
    save("cape", cape)
    front = np.maximum(poly([(780, 490), (670, 500), (600, 540), (560, 680), (580, 676), (640, 640), (712, 604), (720, 540)]),
                       poly([(870, 455), (915, 465), (1030, 530), (1110, 690), (1200, 940), (1275, 990), (1222, 1092), (1194, 1000),
                             (1092, 768), (1060, 742), (985, 712), (880, 654), (812, 602), (818, 520)]))
    save("cape_top", cape, front)
    save("bag", load("bag"))
    save("strap", strap())
    save("flask", magenta("flask"))
    save("blink", load("blink"), poly([(645, 320), (900, 310), (900, 430), (650, 445)], 5))
    for name in ("roar", "grit"):
        save(name, load(name), poly([(645, 300), (900, 300), (890, 430), (850, 480), (780, 512), (700, 480), (650, 440)], 5))


def pose(name):
    """Цельная поза на пурпурном фоне: розовые волосы и бордовые манжеты — рисунок, пурпур по краю — фон."""
    rgb = np.asarray(Image.open(SRC / f"{name}.png").convert("RGB").resize(SIZE, Image.Resampling.LANCZOS)).astype(float)
    bg = np.median(rgb[:60].reshape(-1, 3), axis=0)
    pink = np.minimum(rgb[..., 0], rgb[..., 2]) - rgb[..., 1]
    a = 1 - np.clip((pink - 62) / (min(bg[0], bg[2]) - bg[1] - 62 - 25), 0, 1)
    col = (rgb - (1 - a[..., None]) * bg) / np.maximum(a[..., None], 0.06)
    # У самой границы убираем пурпурный отлив: красный и синий не выше соседнего цвета рисунка.
    im = Image.fromarray(((a < 0.5) * 255).astype(np.uint8)).filter(ImageFilter.MaxFilter(7))
    rim = np.asarray(im) > 0
    extra = np.clip(np.minimum(col[..., 0], col[..., 2]) - col[..., 1] - 18, 0, None) * rim
    col[..., 0] -= extra
    col[..., 2] -= extra
    return tidy(np.dstack([col.clip(0, 255), a * 255]))


MEDIC_POSES = ("throw1", "throw2", "band1", "band2", "ult1", "ult2", "guard", "turn1", "kneel", "win1", "win2")


# Стекло склянок: сквозь него просвечивал пурпурный фон — здесь он перекрашен в бледную мяту.
GLASS = {"throw1": [(1180, 140), (1430, 140), (1430, 330), (1370, 420), (1200, 400)],
         "ult1": [(290, 30), (620, 30), (620, 480), (290, 480)], "win2": [(470, 440), (690, 440), (690, 770), (490, 770)]}


def clear_glass(rgba, area):
    col = rgba[..., :3]
    k = (np.clip((np.minimum(col[..., 0], col[..., 2]) - col[..., 1] - 6) / 26, 0, 1) * poly(area, 3))[..., None]
    light = col.max(-1, keepdims=True)
    rgba[..., :3] = col * (1 - k) + np.concatenate([light * 0.80, light * 0.97, light * 0.92], -1) * k
    return rgba


def medic():
    """Мэй в боевом варианте костюма: стойка — те же части, что у mei(), и цельные рисунки поз на пурпурном."""
    mei()
    for name in MEDIC_POSES:
        if (SRC / f"{name}.png").exists():
            save(name, clear_glass(pose(name), GLASS[name]) if name in GLASS else pose(name))


def smith():
    """Тарас-кузнец: цельные рисунки поз и шар кистеня; звенья цепи — от Борга (tools/blender/puppet.py, Chain)."""
    for f in sorted(SRC.glob("*.png")):
        if f.stem != "final":
            save(f.stem, pose(f.stem))


def knight():
    """Дрейк-рыцарь: цельные рисунки поз; готовые части новее рисунка не пересобираем."""
    for f in sorted(SRC.glob("*.png")):
        part = OUT / f.name
        if f.stem != "final" and not (part.exists() and part.stat().st_mtime > f.stat().st_mtime):
            save(f.stem, pose(f.stem))
    # Стойка: тело с мечом остриём вверх (roar), лицо спокойное (stand) — рисунки совпадают точка в точку.
    face = poly([(620, 230), (720, 330), (940, 330), (930, 420), (890, 478), (800, 478), (700, 420), (650, 330)], 4)[..., None]
    body, calm = (np.asarray(Image.open(OUT / f"{n}.png")).astype(float) for n in ("roar", "stand"))
    save("calm", body * (1 - face) + calm * face)
    areas("knight")


def soft_edges(rgba):
    """Ткань, упёршаяся в край листа, обрывалась ровной линией — сводим её на нет волнистым краем."""
    h, w = rgba.shape[:2]
    y = np.arange(h)
    wavy = 60 + 45 * np.sin(y / 61.0) + 25 * np.sin(y / 23.0 + 1.3)
    x = np.arange(w)[None, :]
    for near, dist in ((rgba[:, :4, 3], x), (rgba[:, -4:, 3], w - 1 - x)):
        if (near > 128).sum() > 80:
            rgba[..., 3] *= np.clip((dist - wavy[:, None]) / 26, 0, 1)
    return rgba


def posed(hero):
    """Герой из цельных поз (tools/blender/posed.py): новые рисунки без фона и области гибких мест."""
    for f in sorted(SRC.glob("*.png")):
        part = OUT / f.name
        if not (part.exists() and part.stat().st_mtime > f.stat().st_mtime):
            save(f.stem, soft_edges(pose(f.stem)))
    areas(hero)


def areas(hero):
    """Области гибких мест (<облик>_poses.py) там, где за контуром пусто, расходятся наружу: иначе кончик клинка
    и край плаща попадали в мягкую кромку и отставали от своей кости. Итог — puppet/areas.json."""
    import json
    sys.path.insert(0, str(ROOT / "tools/blender"))
    import importlib
    try:
        POSES = importlib.import_module(f"{hero}_poses").POSES
    except ModuleNotFoundError:
        return print("разметки ещё нет:", f"{hero}_poses.py")
    out = {}
    for key, spec in POSES.items():
        alpha = np.asarray(Image.open(OUT / f"{spec['name']}.png").getchannel("A"))
        empty = lambda p: not (0 <= p[0] < SIZE[0] and 0 <= p[1] < SIZE[1]) or alpha[int(p[1]), int(p[0])] < 20
        for part, (_, _, area, *_) in spec["parts"].items():
            a = np.array(area, float)
            b = np.roll(a, -1, 0)
            sign = np.sign(np.sum(a[:, 0] * b[:, 1] - b[:, 0] * a[:, 1]))
            pts = []
            for p, q in zip(a, b):
                n = max(1, int(np.hypot(*(q - p)) // 35))
                normal = np.array([q[1] - p[1], p[0] - q[0]]) / max(np.hypot(*(q - p)), 1) * sign
                for i in range(n):
                    v = p + (q - p) * i / n
                    pts.append(v + normal * 46 if empty(v) or empty(v + normal * 24) else v)
            out[f"{key}/{part}"] = [[round(x), round(y)] for x, y in pts]
    (OUT / "areas.json").write_text(json.dumps(out))


def smooth(a, r):
    """Размытие массива (по картинке вчетверо меньше — быстро)."""
    im = Image.fromarray(a.astype(np.float32), "F")
    small = im.resize((SIZE[0] // 4, SIZE[1] // 4), Image.Resampling.BILINEAR)
    b = np.asarray(small)
    for axis in (0, 1):  # три прохода скользящего среднего ≈ гаусс
        for _ in range(3):
            n = max(1, r // 4)
            c = np.cumsum(np.pad(b, [(n + 1, n) if k == axis else (0, 0) for k in (0, 1)], mode="edge"), axis=axis, dtype=np.float64)
            hi, lo = np.take(c, range(2 * n + 1, c.shape[axis]), axis), np.take(c, range(0, c.shape[axis] - 2 * n - 1), axis)
            b = (hi - lo) / (2 * n + 1)
    return np.asarray(Image.fromarray(b.astype(np.float32), "F").resize(SIZE, Image.Resampling.BILINEAR))


def legs_from(torso, top, split, cloth, cover, hips, foreign=None, prefix=""):
    """Ноги из слоя туловища: порознь по линии `split`; пояс, верёвка и подол (`cover`) закрашены тканью.
    `hips` — подкладка между штанинами."""
    legs = torso.copy()
    m = poly(cover, 3) * (1 if foreign is None else foreign)
    good = (1 - np.clip(m * 3, 0, 1)) * (legs[..., 3] > 200) * (np.arange(SIZE[1])[:, None] > top)
    dark = legs[..., :3].mean(-1) < 45  # тушь в заливку не берём
    good = good * ~dark
    base = smooth(good, 36) + 0.02
    for c in range(3):
        fill = (smooth(legs[..., c] * good, 36) + 0.02 * cloth[c]) / base
        legs[..., c] = legs[..., c] * (1 - m) + fill * m
    a, b = split[0], split[-1]
    save(prefix + "leg_r", legs, poly([(0, top), (a[0], top), *split, (0, b[1])]))
    save(prefix + "leg_l", legs, poly([(1512, top), (a[0], top), *split, (1512, b[1])]))
    save(prefix + "hips", legs, poly(hips, 3))


def faces(area, eyes, get=load):
    save("blink", get("blink"), poly(eyes, 5))
    for name in ("roar", "grit"):
        save(name, get(name), poly(area, 5))


def zara():
    torso, arms = magenta("torso"), magenta("arms")
    x = np.arange(SIZE[0])[None, :]
    rope = [(530, 1210), (760, 1210), (765, 1500), (745, 1650), (650, 1650), (510, 1600)]
    belt = [(0, 0), (1512, 0), (1512, 1290), (1040, 1296), (900, 1262), (760, 1290), (0, 1300)]
    # Верёвка с крюком остаётся на поясе: из её области берём только рыжее и сталь, не серые штаны.
    warm = np.clip((torso[..., 0] - torso[..., 2] - 26) / 14, 0, 1)
    ink = np.clip((75 - torso[..., :3].mean(-1)) / 20, 0, 1)
    near = np.asarray(Image.fromarray((warm * 255).astype(np.uint8)).filter(ImageFilter.MaxFilter(9))) / 255
    hook = poly([(660, 1500), (745, 1500), (745, 1645), (660, 1645)], 2)
    alien = np.asarray(Image.fromarray((np.maximum(warm, hook) * 255).astype(np.uint8)).filter(ImageFilter.MaxFilter(15)).filter(ImageFilter.GaussianBlur(2))) / 255
    save("torso", torso, np.maximum(poly(belt, 3), poly(rope, 1) * np.maximum(warm, np.maximum(ink * near, hook * (torso[..., 2] > torso[..., 0] - 6)))))
    legs_from(torso, 1190, [(838, 1190), (838, 1420), (775, 1760), (760, 1900), (700, 2600)], (110, 104, 98),
              [(480, 1100), (1080, 1100), (1080, 1300), (900, 1285), (770, 1310), (760, 1650), (500, 1650)],
              [(640, 1190), (1010, 1190), (980, 1420), (880, 1480), (790, 1480), (690, 1420)], np.maximum(alien, (np.arange(SIZE[1])[:, None] < 1300)))
    save("arm_r", arms, (x < 760).astype(float))
    save("arm_l", arms, (x >= 760).astype(float))
    save("coat", magenta("coat"))
    save("weapon", magenta("weapon"))
    faces([(770, 400), (950, 395), (950, 520), (890, 585), (800, 550), (750, 480)], [(775, 400), (955, 400), (955, 475), (780, 480)], magenta)


def taras():
    torso, arms, tool = load("torso"), load("arms"), load("weapon")
    x = np.arange(SIZE[0])[None, :]
    y = np.arange(SIZE[1])[:, None]
    mail = poly([(0, 0), (1512, 0), (1512, 1300), (1045, 1300), (1045, 1585), (800, 1600), (640, 1580), (690, 1300), (0, 1300)], 3)
    flaps = np.clip((1390 - y) / 120, 0, 1) * ((x < 760) | (x > 1000))   # полы плавно переходят в слой плаща
    save("torso", torso, np.maximum(mail, flaps))
    torso[..., 3] *= poly([(705, 1440), (640, 1590), (585, 1690), (480, 1770), (0, 1800), (0, 2688), (1512, 2688), (1512, 1720), (1062, 1690), (1040, 1440)], 1.5)
    legs_from(torso, 1480, [(800, 1480), (795, 1640), (755, 1800), (750, 2600)], (62, 53, 52),
              [(400, 1300), (1200, 1300), (1200, 1592), (1040, 1602), (800, 1612), (600, 1602), (400, 1592)],
              [(700, 1500), (1000, 1500), (980, 1660), (860, 1740), (740, 1740), (690, 1660)])
    save("arm_r", arms, (x < 780).astype(float))
    save("arm_l", arms, (x >= 780).astype(float))
    save("coat", load("coat"))
    save("handle", tool, (x < 600).astype(float))
    save("ball", tool, (x >= 600).astype(float))
    faces([(740, 330), (935, 330), (925, 480), (880, 555), (790, 545), (730, 440)], [(740, 340), (930, 340), (930, 425), (745, 430)])


def yarosh():
    torso, arms = load("torso"), load("arms")
    x, y = np.arange(SIZE[0])[None, :], np.arange(SIZE[1])[:, None]
    # Красные лоскуты — отдельно: отстают от бёдер.
    red = np.clip((torso[..., 0] - 1.75 * torso[..., 1] - 14) / 14, 0, 1)
    red = np.asarray(Image.fromarray((red * 255).astype(np.uint8)).filter(ImageFilter.MaxFilter(13)).filter(ImageFilter.MinFilter(5))) / 255
    side = np.maximum(poly([(200, 1290), (510, 1250), (500, 1500), (480, 1720), (300, 1800), (190, 1800)], 2),
                      poly([(860, 1330), (1010, 1330), (1010, 1870), (900, 1870)], 2))
    save("sash", torso, red * side)
    save("torso", torso, poly([(0, 0), (1512, 0), (1512, 1385), (895, 1398), (700, 1340), (480, 1300), (0, 1300)], 3))
    torso[..., 3] *= poly([(480, 1200), (480, 1280), (390, 1480), (290, 1720), (180, 1900), (0, 2000), (0, 2688), (1512, 2688), (1512, 1900), (900, 1880), (888, 1400), (870, 1200)], 1.5)
    legs_from(torso, 1260, [(640, 1260), (640, 1620), (600, 1800), (560, 2000), (520, 2688)], (84, 72, 66),
              [(150, 1200), (1010, 1200), (1010, 1405), (890, 1405), (700, 1345), (505, 1310), (495, 1560), (480, 1800), (150, 1800)],
              [(480, 1260), (850, 1260), (830, 1540), (720, 1610), (590, 1610), (490, 1540)])
    save("arm_r", arms, (x < 640).astype(float))
    save("arm_l", arms, (x >= 640) * poly([(846, 600), (846, 780), (800, 870), (780, 2688), (1512, 2688), (1512, 600)], 2))
    save("fore_l", arms, (x >= 640) * np.clip((y - 985) / 50, 0, 1))  # предплечье поверх корпуса, плечо — за ним
    save("weapon", load("weapon"))
    if (SRC / "back.png").exists():
        save("back", load("back"))
    faces([(520, 390), (705, 390), (705, 500), (650, 575), (570, 560), (510, 470)], [(520, 395), (710, 395), (710, 465), (525, 465)])


def duelist():
    """Кая-дуэлянтка: корпус в нескольких разворотах, приставка в имени части — разворот."""
    eyes = [(695, 655), (848, 665), (848, 722), (695, 715)]
    cloth = (37, 37, 40)
    x, y = np.arange(SIZE[0])[None, :], np.arange(SIZE[1])[:, None]
    torso = load("torso", eyes)
    save("torso", torso, poly([(0, 0), (1512, 0), (1512, 1445), (940, 1445), (905, 1330), (872, 1412), (800, 1330), (742, 1418),
                               (700, 1400), (662, 1452), (560, 1400), (0, 1390)], 2))
    legs_from(torso, 1290, [(777, 1290), (777, 1420), (777, 1644), (695, 2113), (690, 2500)], cloth,
              [(480, 1280), (980, 1280), (980, 1452), (930, 1452), (890, 1424), (742, 1426), (660, 1460), (525, 1415)],
              [(660, 1290), (930, 1290), (920, 1480), (830, 1540), (730, 1540), (660, 1480)])
    shoot = load("shoot", [(760, 655), (862, 660), (862, 720), (760, 715)])
    save("shoot_torso", shoot, poly([(0, 0), (1512, 0), (1512, 1460), (985, 1475), (930, 1380), (905, 1415), (840, 1330), (782, 1420),
                                     (700, 1400), (655, 1505), (500, 1435), (0, 1400)], 2))
    legs_from(shoot, 1330, [(780, 1330), (780, 1491), (760, 1700), (700, 2100), (700, 2500)], cloth,
              [(450, 1300), (1040, 1300), (1040, 1480), (985, 1485), (930, 1420), (782, 1428), (655, 1512), (480, 1440)],
              [(620, 1330), (960, 1330), (960, 1500), (860, 1580), (700, 1580), (610, 1500)], None, "shoot_")
    arms = load("arms")
    save("arm_r", arms, (x < 720).astype(float))
    save("arm_l", arms, (x >= 720).astype(float))
    save("sleeve_r", arms, (x < 720) * np.clip((1412 - y) / 14, 0, 1))
    save("sleeve_l", arms, (x >= 720) * np.clip((1392 - y + 0.25 * (x - 1020)) / 14, 0, 1))
    lower = np.clip((y - 1085) / 45, 0, 1)  # от локтя вниз: лежит поверх корпуса, плечо — за ним
    save("fore_l", arms, (x >= 720) * lower)
    save("fore_sleeve_l", arms, (x >= 720) * lower * np.clip((1392 - y + 0.25 * (x - 1020)) / 14, 0, 1))
    hands = load("hands")
    for name, (x0, x1, y0, y1) in {"trigger": (262, 720, 230, 740), "open": (262, 760, 1130, 1600), "pinch": (290, 760, 1960, 2480)}.items():
        save("hand_" + name, hands, ((x > x0) & (x < x1) & (y > y0) & (y < y1)).astype(float))
    save("coat", load("coat"))
    save("coat_fly", load("coat_fly"))
    save("hair", load("hair"))
    save("pistol", load("pistol"))
    # Фазы пируэта: зелёные глаза профиля — часть рисунка.
    for name, eye in (("turn1", [(705, 655), (765, 655), (765, 710), (705, 710)]), ("turn2", [(655, 660), (715, 660), (715, 715), (655, 715)]),
                      ("turn3", None), ("turn4", [(735, 665), (800, 665), (800, 720), (735, 720)])):
        save(name, load(name, eye))
    save("kneel", load("kneel"))
    for name, eye in (("gun1", [(755, 675), (855, 675), (855, 740), (755, 740)]), ("gun2", [(765, 690), (920, 705), (920, 780), (765, 765)]),
                      ("gun3", [(450, 745), (630, 760), (630, 840), (450, 825)])):
        save(name, load(name, eye))
    # Победные позы; вторая зеркально — перо с той же стороны, что и везде.
    save("win1", load("win1b", [(700, 655), (850, 655), (850, 728), (700, 728)]))
    save("win2", load("win2", [(655, 675), (718, 675), (718, 725), (655, 725)])[:, ::-1])
    area = [(660, 640), (870, 645), (865, 730), (830, 800), (740, 805), (670, 740)]
    if (SRC / "blink.png").exists():
        save("blink", load("blink"), poly([(675, 645), (865, 650), (865, 730), (675, 725)], 5))
    for name in ("roar", "grit", "smirk"):
        if (SRC / f"{name}.png").exists():
            save(name, load(name, eyes), poly(area, 5))


if __name__ == "__main__":
    hero = sys.argv[1]
    SRC, OUT = ROOT / "art/2d" / hero / "puppet_src", ROOT / "art/2d" / hero / "puppet"
    OUT.mkdir(parents=True, exist_ok=True)
    globals()[hero]() if hero in globals() else posed(hero)
