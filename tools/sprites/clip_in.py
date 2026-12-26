#!/usr/bin/env python3
"""Принятый ролик бойца → клип в игре: кадры (video_frames.py), листы (pack_sheets.py), превью.

  python3 tools/sprites/clip_in.py <боец> <клип> [--start S] [--end S] [--frames N] [--seconds S]

Ролик блока (block.mp4) становится клипом попадания (hit). Превью — полоса кадров в
.studioigor/captures/clips/<боец>_<клип>.png, по ней проверяем вырезку и позу.
"""
import argparse
import json
import subprocess
import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
# Отрезок ролика, сколько кадров взять, сколько секунд клип идёт в игре.
CLIP = {
    "idle": dict(frames=28, loop=True, fps=12),
    "attack": dict(frames=24, end=2.4, seconds=1.8),
    "skill": dict(frames=28, end=2.8, seconds=2.0),
    "ult": dict(frames=32, end=3.2, seconds=2.4),
    "block": dict(frames=10, end=1.2, seconds=0.8),
    "hit": dict(frames=12, end=1.2, seconds=1.0),
    "death": dict(frames=16, end=3.2, seconds=1.4),
    "victory": dict(frames=20, start=0.6, end=3.0, fps=10, pingpong=True),
}
# Как собраны листы бойца (аргументы pack_sheets.py, кроме имени и --frames): у старых героев свои.
NEW_STYLE = ["--pages", "--center", "--cols", "10"]
PACK = {
    "yuna": NEW_STYLE + ["--height", "1.55", "--frame-h", "490"],
    "iva": NEW_STYLE + ["--height", "1.55", "--frame-h", "490"],
    "zara": NEW_STYLE + ["--height", "1.5", "--frame-h", "440"],
    "taras": NEW_STYLE + ["--height", "1.8", "--frame-h", "440"],
    "tess": NEW_STYLE + ["--height", "1.5", "--frame-h", "490"],
    "lira": NEW_STYLE + ["--height", "1.55", "--frame-h", "490"],
    "yarosh": NEW_STYLE + ["--height", "1.75", "--frame-h", "490"],
    "drake": ["--pages", "--center", "--cols", "8", "--height", "1.68", "--frame-h", "490"],
    "sora": ["--pages", "--cols", "8", "--height", "1.55", "--frame-h", "600"],
    "mei": ["--pages", "--cols", "8", "--height", "1.5", "--frame-h", "384"],
    "borg": ["--pages", "--cols", "9", "--height", "1.85", "--frame-h", "352", "--white-holes"],
    "kaya": ["--cols", "8", "--height", "1.45", "--frame-h", "384"],
    "ren": ["--cols", "10", "--height", "1.6", "--frame-h", "368"],
}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("unit")
    ap.add_argument("clip")
    ap.add_argument("--start", type=float)
    ap.add_argument("--end", type=float)
    ap.add_argument("--frames", type=int)
    ap.add_argument("--seconds", type=float)
    a = ap.parse_args()
    cfg = dict(CLIP[a.clip])
    for k in ("start", "end", "frames", "seconds"):
        if getattr(a, k) is not None:
            cfg[k] = getattr(a, k)
    target = "hit" if a.clip == "block" else a.clip
    folder = ROOT / "art/2d" / a.unit
    fields = json.loads((ROOT / "tools/sprites/video_prompts.json").read_text())[a.unit]
    bg = fields.get(f"{a.clip}_bg", fields.get("bg", "green"))
    out = folder / "frames" / target
    # Прежнюю позу video_frames сам сохраняет в <клип>_key и по ней подгоняет масштаб.
    cmd = [sys.executable, "tools/sprites/video_frames.py", str(folder / "video" / f"{a.clip}.mp4"), str(folder), target,
           "--frames", str(cfg["frames"]), "--bg", bg, "--unmix",
           "--room-left", "400", "--room-top", "120", "--room-bottom", "40"]
    if cfg.get("loop"):
        cmd.append("--loop")
    else:
        cmd += ["--align", "idle"]
    for k in ("start", "end", "fps"):
        if k in cfg:
            cmd += [f"--{k}", str(cfg[k])]
    subprocess.run(cmd, cwd=ROOT, check=True)
    meta_path = out / "meta.json"
    meta = json.loads(meta_path.read_text())
    if "seconds" in cfg:
        meta["seconds"] = cfg["seconds"]
    if cfg.get("pingpong"):
        meta["pingpong"] = True
    meta_path.write_text(json.dumps(meta, ensure_ascii=False) + "\n")

    before = json.loads((ROOT / "data/animated.json").read_text()).get(a.unit, {})
    subprocess.run([sys.executable, "tools/meshy/pack_sheets.py", a.unit, "--frames", str(folder / "frames"), *PACK[a.unit]],
                   cwd=ROOT, check=True, stdout=subprocess.DEVNULL)
    after = json.loads((ROOT / "data/animated.json").read_text())[a.unit]
    # Рост и линия ног на поле не должны прыгать от нового клипа — иначе боец «вырастет» или провалится.
    for k in ("height", "foot"):
        if before.get(k) and abs(after[k] - before[k]) > 0.05 * max(abs(before[k]), 0.05):
            print(f"ВНИМАНИЕ: {k} {before[k]} → {after[k]}, проверить в бою")

    # Превью: каждый второй кадр на сером, чтобы видны были зелёные края.
    frames = sorted(out.glob("*.png"))[::2]
    ims = [Image.open(f).convert("RGBA") for f in frames]
    box = None
    for im in ims:
        b = im.getbbox()
        if b:
            box = b if box is None else (min(box[0], b[0]), min(box[1], b[1]), max(box[2], b[2]), max(box[3], b[3]))
    ims = [im.crop(box) for im in ims]
    h = 300
    ims = [im.resize((max(1, round(im.width * h / im.height)), h)) for im in ims]
    strip = Image.new("RGBA", (sum(i.width for i in ims), h), (70, 74, 82, 255))
    x = 0
    for im in ims:
        strip.alpha_composite(im, (x, 0))
        x += im.width
    cap = ROOT / ".studioigor/captures/clips"
    cap.mkdir(parents=True, exist_ok=True)
    path = cap / f"{a.unit}_{a.clip}.png"
    strip.convert("RGB").save(path)
    print(path)


if __name__ == "__main__":
    main()
