#!/usr/bin/env python3
"""Кукла героя в игру: кадры puppet.py → листы units/<герой>/, портрет в полный рост.

  tools/blender/render_hero.sh ren idle attack skill ult hit death victory
  python3 tools/sprites/puppet_game.py ren kaya …

Кадры ставятся так, чтобы ось тела (AXIS героя) была посередине кадра: бой ставит на место бойца
середину кадра. Замах, бросок и точка вылета — в data/spells.json.
"""
import importlib
import json
import shutil
import subprocess
import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
ASSETS = ROOT / "crates/game/assets"
HEIGHT = {"ren": 1.6, "kaya": 1.6, "mei": 1.5, "zara": 1.5, "taras": 1.8, "yarosh": 1.75, "drake": 1.7, "tess": 1.55, "iva": 1.5, "yuna": 1.5, "lira": 1.62, "sora": 1.62}  # рост на поле
HEAD = {"ren": 477, "kaya": 481, "mei": 125, "zara": 140, "taras": 490, "yarosh": 240, "drake": 230, "tess": 196, "iva": 78, "yuna": 138, "lira": 130, "sora": 325}  # макушка на рисунке, y: оружие над головой — не рост
LEFT = {"mei"}         # нарисованы лицом влево
SHEET = 4096           # шире и выше листа телефон может не загрузить
TALL = 300             # рост героя в листе, px
CLIPS = ("idle", "attack", "skill", "ult", "hit", "death", "victory", "entry", "wounded", "guard", "dodge", "gesture")
ART = {"kaya": "duelist", "mei": "medic", "taras": "smith", "drake": "knight", "tess": "shade", "iva": "lantern", "yuna": "bard", "lira": "navigator", "sora": "shaman"}  # облик под своим именем: папка рисунков и движений
LIGHT = {"tess": 0.80}  # тёмная одежда теряется на палубе: степень яркости
CALM = ("death", "entry", "gesture")  # длинные клипы кукол с разворотами — через кадр: лист вдвое легче


def pack(hero):
    sys.path.insert(0, str(ROOT / "tools/blender"))
    art = ART.get(hero, hero)
    spec = importlib.import_module(f"heroes.{art}")
    puppet = ROOT / "art/2d" / art / "puppet"
    out = puppet / "sheet"
    shutil.rmtree(out, ignore_errors=True)
    stand, box = None, None
    files = {c: sorted((puppet / "frames" / c).glob("[0-9]*.png")) for c in CLIPS}
    files = {c: f[::2] if hero in ART and c in CALM else f for c, f in files.items() if f}
    for c in files:
        for p in files[c]:
            b = Image.open(p).getbbox()
            stand = stand or b
            box = b if box is None else (min(box[0], b[0]), min(box[1], b[1]), max(box[2], b[2]), max(box[3], b[3]))
    meta = json.loads((puppet / "frames/idle/meta.json").read_text())
    head = round((HEAD[hero] - meta["view"][1]) * meta["scale"])
    axis = round((spec.AXIS[0] - meta["view"][0]) * meta["scale"])
    half = max(axis - box[0], box[2] - axis) + 6
    k = TALL / (stand[3] - head)
    size = (round(2 * half * k), round((box[3] - box[1] + 12) * k))
    # Длинный клип крупного бойца не влезает в лист по высоте — берём через кадр.
    for c, f in files.items():
        if -(-len(f) // min(8, SHEET // size[0])) * size[1] > SHEET:
            files[c] = f[::2]
    for c in files:
        (out / c).mkdir(parents=True)
        for p in files[c]:
            im = Image.open(p).convert("RGBA").crop((axis - half, box[1] - 6, axis + half, box[3] + 6))
            im = im.convert("RGBa").resize(size, Image.Resampling.LANCZOS).convert("RGBA")
            if hero in LIGHT:
                lut = [round(255 * (v / 255) ** LIGHT[hero]) for v in range(256)]
                im = im.point(lut * 3 + list(range(256)))
            im.save(out / c / p.name)
        m = json.loads((puppet / "frames" / c / "meta.json").read_text())
        if len(files[c]) < len(m["track"]) and "fps" in m:
            m["fps"] /= 2
        (out / c / "meta.json").write_text(json.dumps({q: m[q] for q in ("packed", "pingpong", "fps", "seconds") if q in m}))
    subprocess.run([sys.executable, ROOT / "tools/meshy/pack_sheets.py", hero, "--frames", str(out.relative_to(ROOT)), "--pages",
                    "--center", "--cols", str(min(8, SHEET // size[0])), "--frame-h", str(size[1]), "--height", str(HEIGHT[hero])], check=True)
    shutil.rmtree(out)
    path = ROOT / "data/animated.json"
    data = json.loads(path.read_text())
    data[hero].pop("faces_left", None)
    a = data[hero]
    tall = (stand[3] - head) * k / size[1]
    a["height"], a["top"] = round(HEIGHT[hero] / tall, 3), round(a["foot"] + tall, 4)
    a["body"] = [0.5, a["top"]]
    if hero in LEFT:
        data[hero] = {"faces_left": list(files), **data[hero]}
    rows = [f'  "{n}": {json.dumps(v, ensure_ascii=False)}' for n, v in data.items()]
    path.write_text("{\n" + ",\n".join(rows) + "\n}\n")
    # Точки TRACK в ростах бойца от ног: для `hand` в spells.json.
    y0 = (stand[3]) / meta["scale"] + meta["view"][1]
    h = (stand[3] - head) / meta["scale"]
    for c, shots in getattr(spec, "SHOTS", {}).items():
        t = json.loads((puppet / "frames" / c / "meta.json").read_text())
        for at, name in shots[:1]:
            x, y = t["track"][round(at * t["fps"])][name]
            print(f"  {hero} {c}: выстрел {at} с, hand [{(x - spec.AXIS[0]) / h:.2f}, {(y0 - y) / h:.2f}]")
    print(f"  рамка {a['frame']}, рост в рамке {tall:.2f}")
    still = Image.open(files["idle"][0]).convert("RGBA")
    still = still.crop(still.getbbox())
    if hero in LEFT:
        still = still.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
    still.thumbnail((470, 600), Image.Resampling.LANCZOS)
    still.save(ASSETS / f"ui/full_{hero}.png", optimize=True)


for h in sys.argv[1:]:
    pack(h)
