#!/usr/bin/env python3
"""Клип бойца из ключевых поз: новые позы Gemini и готовые позы листа — в одной рамке с роликами.

  python3 tools/sprites/keyclip.py drake skill --bg green --seq 0,0,0,0,1,1,1,1,1,1,1,1,1,1 \\
      --seconds 1.0 new:skill_wind pose:skill
  python3 tools/sprites/keyclip.py drake death --bg green --seq 0,0,0,0,1,1,1,1,1,1,1,1,2 \\
      --seconds 0.65 pose:hit new:death_buckle pose:death

new:<имя> — art/2d/<боец>/new/<имя>.png на ровном фоне, в рамке заготовки video/ref.png (вырезка и
подгонка — video_frames.py --like). pose:<клип> — исходная поза клипа (frames/<клип>_key или
frames/<клип>, в рамке листа), сдвинутая на тот же запас холста. Пока лимит роликов не снят — так
закрываются замах, умение, ульта и поражение; ролик потом заменит клип целиком.
"""
import argparse
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
ROOM_RIGHT = 400  # как в video_frames.py


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("unit")
    ap.add_argument("clip")
    ap.add_argument("sources", nargs="+")
    ap.add_argument("--bg", choices=["green", "magenta"], default="green")
    ap.add_argument("--unmix", action="store_true")
    ap.add_argument("--seq", required=True, help="порядок показа кадров, через запятую")
    ap.add_argument("--seconds", type=float, required=True)
    ap.add_argument("--room", default="400,120,40", help="запас слева, сверху, снизу (как у роликов)")
    a = ap.parse_args()
    left, top, bottom = (int(v) for v in a.room.split(","))
    folder = ROOT / "art/2d" / a.unit
    frames = folder / "frames"
    clip_dir, backup = frames / a.clip, frames / f"{a.clip}_key"
    if clip_dir.exists() and not backup.exists():
        shutil.copytree(clip_dir, backup)

    def pose(name):
        d = frames / f"{name}_key" if (frames / f"{name}_key").exists() else frames / name
        return Image.open(d / "0000.png").convert("RGBA")

    cell = pose("idle")
    W, H = cell.width + ROOM_RIGHT + left, cell.height + top + bottom
    out = []
    for src in a.sources:
        kind, _, name = src.partition(":")
        if kind == "pose":
            can = Image.new("RGBA", (W, H))
            can.paste(pose(name), (left, top))
            out.append(can)
            continue
        with tempfile.TemporaryDirectory(dir=frames) as tmp:
            tmp_clip = Path(tmp).name
            cmd = [sys.executable, str(ROOT / "tools/sprites/video_frames.py"), str(folder / "new" / f"{name}.png"),
                   str(folder), tmp_clip, "--frames", "1", "--bg", a.bg, "--align", "idle",
                   "--like", str(folder / "video/ref.png"), "--room-left", str(left), "--room-top", str(top),
                   "--room-bottom", str(bottom)] + (["--unmix"] if a.unmix else [])
            subprocess.run(cmd, check=True, capture_output=True)
            out.append(Image.open(frames / tmp_clip / "0000.png").convert("RGBA").copy())
            shutil.rmtree(frames / tmp_clip, ignore_errors=True)
            shutil.rmtree(frames / f"{tmp_clip}_key", ignore_errors=True)

    clip_dir.mkdir(parents=True, exist_ok=True)
    for p in clip_dir.iterdir():
        # свечение поз (glow/ от keypose.py) относится к старым кадрам — убрать вместе с ними
        shutil.rmtree(p) if p.is_dir() else p.unlink()
    for i, im in enumerate(out):
        im.save(clip_dir / f"{i:04d}.png")
    seq = [int(v) for v in a.seq.split(",")]
    meta = {"source": "ключевые позы: " + ", ".join(a.sources), "seq": seq, "seconds": a.seconds,
            "top_pad": top, "left_pad": left}
    (clip_dir / "meta.json").write_text(json.dumps(meta, ensure_ascii=False) + "\n")
    print(f"{clip_dir.relative_to(ROOT)}: {len(out)} поз, {len(seq)} шагов, {a.seconds} с")


if __name__ == "__main__":
    main()
