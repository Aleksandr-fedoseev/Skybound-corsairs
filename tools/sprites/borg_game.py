#!/usr/bin/env python3
"""Новый Борг в игру: кадры куклы → листы units/borg, портреты и рисунки эффектов.

  for c in idle attack skill ult hit death victory; do blender -b -P tools/blender/borg_puppet.py -- $c --game; done
  python3 tools/sprites/borg_game.py
"""
import json
import shutil
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
PUPPET = ROOT / "art/2d/borg/puppet"
ASSETS = ROOT / "crates/game/assets"
VFX = ASSETS / "fx/vfx"
SECONDS = {"attack": 1.6, "skill": 1.6, "ult": 2.2, "hit": 1.0, "death": 2.0}


def sheets():
    out = PUPPET / "frames"
    shutil.rmtree(out, ignore_errors=True)
    for src in sorted((PUPPET / "game").iterdir()):
        (out / src.name).mkdir(parents=True)
        for p in sorted(src.glob("f*.png")):
            shutil.copy(p, out / src.name / p.name[1:])
        meta = {"packed": True, "pingpong": False, "fps": json.loads((src / "meta.json").read_text())["fps"]}
        if src.name in SECONDS:
            meta["seconds"] = SECONDS[src.name]
        (out / src.name / "meta.json").write_text(json.dumps(meta))
    subprocess.run([sys.executable, ROOT / "tools/meshy/pack_sheets.py", "borg", "--frames", str(out.relative_to(ROOT)),
                    "--pages", "--center", "--cols", "8", "--frame-h", "370", "--height", "1.85"], check=True)


def portraits():
    im = Image.open(PUPPET / "render/idle/still.png").convert("RGBA")  # крупный кадр стойки
    im = im.crop(im.getbbox())
    full = im.copy()
    full.thumbnail((470, 600), Image.Resampling.LANCZOS)
    full.save(ASSETS / "ui/full_borg.png", optimize=True)
    w, h = im.size
    bust = im.crop((int(w * 0.30), 0, int(w * 0.30) + int(h * 0.42 * 200 / 243), int(h * 0.42)))
    bust.resize((200, 243), Image.Resampling.LANCZOS).save(ASSETS / "ui/battle/card_borg.png", optimize=True)
    # Медальон: прежнее кольцо, внутри — новое лицо.
    old = Image.open(ASSETS / "ui/hero_borg.png").convert("RGBA")
    side = int(h * 0.27)
    x0 = int(w * 0.36)
    face = im.crop((x0, -int(side * 0.06), x0 + side, side - int(side * 0.06))).resize((152, 152), Image.Resampling.LANCZOS)
    k = 4
    hole = Image.new("L", (192 * k, 192 * k), 0)
    ImageDraw.Draw(hole).ellipse([22 * k, 22 * k, 170 * k, 170 * k], fill=255)
    hole = hole.resize((192, 192), Image.Resampling.LANCZOS)
    yy, xx = np.mgrid[0:192, 0:192]
    r = np.clip(np.hypot(xx - 96, yy - 80) / 100, 0, 1)[..., None]
    back = np.array([176, 192, 214]) * (1 - r) + np.array([84, 98, 124]) * r
    inner = Image.fromarray(np.dstack([back, np.full((192, 192), 255)]).astype(np.uint8), "RGBA")
    layer = Image.new("RGBA", (192, 192))
    layer.paste(face, (20, 22))
    inner.alpha_composite(layer)
    old.paste(inner, (0, 0), hole)
    old.save(ASSETS / "ui/hero_borg.png", optimize=True)


def effects():
    hook = Image.open(PUPPET / "hook.png").convert("RGBA")
    hook = hook.crop(hook.getbbox()).rotate(180)  # кольцо сверху, остриё — к цели
    hook.thumbnail((1000, 900), Image.Resampling.LANCZOS)
    hook.save(VFX / "hook.png", optimize=True)
    print("hook", hook.size)
    shell = Image.open(PUPPET / "shell.png")
    shell.resize((450, 600), Image.Resampling.LANCZOS).save(VFX / "shell.png", optimize=True)
    # Половины витка брони: звенья светлой стали по эллипсу.
    face, edge = (Image.open(PUPPET / f"plate_{n}.png").convert("RGBA").resize(s, Image.Resampling.LANCZOS)
                  for n, s in (("face", (100, 168)), ("edge", (48, 168))))
    ring = {True: Image.new("RGBA", (1488, 874)), False: Image.new("RGBA", (1488, 874))}
    n = 26
    for i in range(n):
        a = 2 * np.pi * i / n
        x, y = 744 + 650 * np.cos(a), 437 + 330 * np.sin(a)
        turn = np.degrees(np.arctan2(330 * np.cos(a), -650 * np.sin(a)))
        im = (face if i % 2 else edge).rotate(90 - turn, expand=True, resample=Image.Resampling.BICUBIC)
        ring[np.sin(a) >= 0].alpha_composite(im, (int(x - im.width / 2), int(y - im.height / 2)))
    both = Image.alpha_composite(ring[False], ring[True])
    both.crop((0, 0, 1488, 437)).save(VFX / "chain_back.png", optimize=True)
    both.crop((0, 437, 1488, 874)).save(VFX / "chain_front.png", optimize=True)
    # Волна от удара ботинком: кольцо по палубе и трещины.
    k, s = 2, 640
    im = Image.new("RGBA", (s * k, s * k))
    d = ImageDraw.Draw(im)
    c = s * k / 2
    rng = np.random.default_rng(7)
    for j in range(11):
        a, r, pts = j * 2 * np.pi / 11 + rng.uniform(-0.2, 0.2), 0, [(c, c)]
        while r < rng.uniform(0.5, 0.75) * c:
            r += 0.16 * c
            b = a + rng.uniform(-0.22, 0.22)
            pts.append((c + r * np.cos(b), c + 0.42 * r * np.sin(b)))
        d.line(pts, fill=(40, 22, 18, 215), width=7 * k, joint="curve")
    for r, w, col in ((0.92, 15, (196, 238, 255, 255)), (0.72, 8, (150, 216, 250, 170))):
        d.ellipse([c - r * c, c - 0.42 * r * c, c + r * c, c + 0.42 * r * c], outline=col, width=w * k)
    glow = im.filter(ImageFilter.GaussianBlur(9 * k))
    Image.alpha_composite(glow, im).resize((s, s), Image.Resampling.LANCZOS).save(VFX / "stomp.png", optimize=True)


if __name__ == "__main__":
    parts = sys.argv[1:] or ["sheets", "portraits", "effects"]
    for name in parts:
        {"sheets": sheets, "portraits": portraits, "effects": effects}[name]()
