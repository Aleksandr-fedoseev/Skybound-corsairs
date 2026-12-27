#!/usr/bin/env python3
"""Страница показа куклы героя: каждый клип — новый (Blender) рядом с тем, что сейчас в игре.

  python3 tools/sprites/puppet_show.py ren     # art/2d/ren/puppet/show.html

Кадры рендерит tools/blender/puppet.py. Старые листы только читаются.
"""
import importlib
import json
import sys
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[2]
NAMES = {"ren": "Рэн", "kaya": "Кая", "mei": "Мэй", "zara": "Зара", "taras": "Тарас", "yarosh": "Ярош", "duelist": "Кая: дуэлянтка", "medic": "Мэй: боевой костюм", "smith": "Тарас: грозовой кузнец", "knight": "Дрейк: эфирный рыцарь", "shade": "Тэсс: крышная тень", "lantern": "Ива", "bard": "Юна", "navigator": "Лира", "shaman": "Сора"}
WAS = {"duelist": "kaya", "medic": "mei", "smith": "taras", "knight": "drake", "shade": "tess", "lantern": "iva", "bard": "yuna", "navigator": "lira", "shaman": "sora"}  # с кем сравнивать: новый облик — под своим именем
CLIPS = {"idle": "Стойка", "attack": "Удар", "skill": "Умение", "ult": "Ульта", "hit": "Попадание",
         "death": "Поражение", "victory": "Победа"}
EXTRA = {"entry": "Выход в бой", "wounded": "Раненая стойка", "guard": "Блок", "dodge": "Уклонение", "gesture": "Жест в стойке"}
LOOPS = ("idle", "victory", "wounded")
FPS = 24
TALL = 420   # рост героя на странице, px


def deck(w, h, floor):
    im = Image.new("RGB", (w, h))
    d = ImageDraw.Draw(im)
    for y in range(h):
        k = y / h
        d.line([(0, y), (w, y)], fill=tuple(round(a + (b - a) * k) for a, b in ((64, 206), (112, 178), (166, 164))))
    top = floor - 60
    d.rectangle([0, top, w, h], fill=(118, 82, 56))
    for i in range(1, 9):
        y = top + (h - top) * (i / 9) ** 1.4
        d.line([(0, y), (w, y)], fill=(92, 62, 44), width=2)
    d.line([(0, top), (w, top)], fill=(206, 164, 96), width=4)
    return im.convert("RGBA")


def film(frames, times, floor, name, out):
    """Кадры (одного размера) → webp на палубе; после клипа — пауза, чтобы повтор читался."""
    back = deck(*frames[0].size, floor)
    shots = [Image.alpha_composite(back, f).convert("RGB") for f in frames]
    shots[0].save(out / name, save_all=True, append_images=shots[1:], duration=times, loop=0, quality=86, method=4)
    return name


def flashes(hero, clip, meta, ims):
    """Вспышки у дула — в игре их рисует бой, здесь накладываем, чтобы выстрел читался."""
    sys.path.insert(0, str(ROOT / "tools/blender"))
    shots = getattr(importlib.import_module(f"heroes.{hero}"), "SHOTS", {}).get(clip, [])
    if not shots:
        return
    art = Image.open(ROOT / "crates/game/assets/fx/vfx/muzzle.png").convert("RGBA")
    art = art.crop((0, 0, round(art.width * 0.59), art.height)).transpose(Image.Transpose.FLIP_LEFT_RIGHT)  # только пламя, вправо
    x0, y0 = meta["view"][:2]
    for at, name in shots:
        first = round(at * meta["fps"])
        for i, size in ((first, 520), (first + 1, 380)):
            if i < len(ims):
                x, y = meta["track"][first][name]  # вспышка остаётся там, где был ствол
                w = round(size * meta["scale"])
                f = art.resize((w, round(w * art.height / art.width)), Image.Resampling.LANCZOS)
                layer = Image.new("RGBA", ims[i].size)
                layer.paste(f, (round((x - x0) * meta["scale"] - f.width * 0.06), round((y - y0) * meta["scale"] - f.height / 2)))
                ims[i].alpha_composite(layer)


def new_clip(hero, folder, clip, out):
    files = sorted((folder / "frames" / clip).glob("[0-9]*.png"))
    if not files:
        return None
    meta = json.loads((folder / "frames" / clip / "meta.json").read_text())
    ims = [Image.open(p).convert("RGBA") for p in files]
    flashes(hero, clip, meta, ims)
    stand = Image.open(sorted((folder / "frames/idle").glob("[0-9]*.png"))[0]).getbbox()
    k = TALL / (stand[3] - stand[1])
    size = (round(ims[0].width * k), round(ims[0].height * k))
    ims = [i.resize(size, Image.Resampling.LANCZOS) for i in ims]
    times = [round(1000 / meta["fps"])] * len(ims)
    if clip not in LOOPS:
        times[-1] += 900 if clip == "death" else 450
    return film(ims, times, round(stand[3] * k), f"show_{clip}.webp", out)


def old_clip(hero, clip, out):
    a = json.loads((ROOT / "data/animated.json").read_text())[hero]
    c = a["clips"].get(clip)
    if not c:
        return None
    sheet = Image.open(ROOT / "crates/game/assets" / c.get("sheet", a["sheet"])).convert("RGBA")
    fw, fh = a["frame"]
    cols = c.get("columns", a["columns"])
    order = c.get("seq") or list(range(c["frames"]))
    if c.get("pingpong"):
        order = order + order[-2:0:-1]
    k = TALL / ((a["top"] - a["foot"]) * fh)
    ims = []
    for i in order:
        x, y = i % cols * fw, (c["row"] + i // cols) * fh
        ims.append(sheet.crop((x, y, x + fw, y + fh)).resize((round(fw * k), round(fh * k)), Image.Resampling.LANCZOS))
    step = 1000 / c["fps"] if "fps" in c else 1000 * c.get("seconds", 1.0) / len(order)
    times = [max(20, round(step))] * len(ims)
    if clip not in LOOPS:
        times[-1] += 450
    return film(ims, times, round((1 - a["foot"]) * fh * k), f"old_{clip}.webp", out)


def main(hero):
    out = ROOT / "art/2d" / hero / "puppet"
    rows = []
    more = {c: n for c, n in EXTRA.items() if (out / "frames" / c / "meta.json").exists()}
    for clip, title in (CLIPS | more).items():
        new, old = new_clip(hero, out, clip, out), old_clip(WAS.get(hero, hero), clip, out)
        cell = lambda f: f'<img src="{f}" alt="">' if f else "<p>нет</p>"
        rows.append(f"<section><h2>{title}</h2><div><figure>{cell(new)}<figcaption>Новая, Blender</figcaption></figure>"
                    f"<figure>{cell(old)}<figcaption>Сейчас в игре</figcaption></figure></div></section>")
        print(clip, "ok" if new else "нет кадров")
    (out / "show.html").write_text(f"""<!DOCTYPE html><html lang="ru"><meta charset="utf-8"><title>{NAMES[hero]}: анимации</title>
<meta name="viewport" content="width=device-width,initial-scale=1">
<style>body{{margin:0;padding:24px;background:#14202e;color:#eef3f8;font:17px/1.45 system-ui,sans-serif}}
h1{{margin:0 0 20px;font-size:30px}}h2{{margin:0 0 10px;font-size:21px}}section{{margin:0 0 34px}}
div{{display:flex;flex-wrap:wrap;gap:18px;align-items:flex-end}}figure{{margin:0}}img{{display:block;max-width:100%;border-radius:8px}}
figcaption{{padding-top:6px;color:#a9bccd}}</style><h1>{NAMES[hero]}</h1>{''.join(rows)}</html>""")


def index():
    """Общая страница: все готовые герои, по три главных движения, со ссылкой на полный показ."""
    cards = []
    for h, name in NAMES.items():
        folder = ROOT / "art/2d" / h / "puppet"
        if (folder / "show.html").exists():
            pics = "".join(f'<img src="{h}/puppet/show_{c}.webp" alt="{CLIPS[c]}">' for c in ("idle", "attack", "ult"))
            cards.append(f'<section><h2><a href="{h}/puppet/show.html">{name}: все семь движений</a></h2><div>{pics}</div></section>')
    (ROOT / "art/2d/heroes_show.html").write_text(f"""<!DOCTYPE html><html lang="ru"><meta charset="utf-8"><title>Герои: новые анимации</title>
<meta name="viewport" content="width=device-width,initial-scale=1">
<style>body{{margin:0;padding:24px;background:#14202e;color:#eef3f8;font:17px/1.45 system-ui,sans-serif}}
h1{{margin:0 0 20px;font-size:30px}}h2{{margin:0 0 10px;font-size:21px}}a{{color:#9fd4ff}}section{{margin:0 0 34px}}
div{{display:flex;flex-wrap:wrap;gap:14px;align-items:flex-end}}img{{display:block;max-width:min(100%,560px);border-radius:8px}}</style>
<h1>Новые анимации героев</h1>{''.join(cards)}</html>""")


for h in sys.argv[1:]:
    main(h)
index()
