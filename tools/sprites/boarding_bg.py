#!/usr/bin/env python3
"""Фоны боя-абордажа: из art/2d/bg/boarding/<этап>.png — в crates/game/assets/battle/board/<этап>.jpg.

  python3 tools/sprites/boarding_bg.py            # все
  python3 tools/sprites/boarding_bg.py 1-1 1-5    # только эти

Все фоны главы нарисованы правкой одного (1-1): палуба одна и та же, меняются небо и вражеский
корабль, поэтому места бойцов (раскладка «boarding» в data/battlefield.json) общие.
Сверху срезается часть неба, чтобы палуба поднялась выше нижней панели боя.
Увеличение — RealESRGAN в ComfyUI (COMFY_URL), без него — Lanczos.
"""
import io
import json
import os
import sys
import time
import urllib.parse
import urllib.request
import uuid
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "art/2d/bg/boarding"
OUT = ROOT / "crates/game/assets/battle/board"
SIZE = (1080, 1920)
# Доля высоты, срезаемая сверху (небо), — палуба поднимается на экране.
CROP_TOP = 0.12
COMFY = os.environ.get("COMFY_URL", "http://192.168.0.116:8188")
# Прокси (VPN-клиенты) не должны перехватывать запросы в локальную сеть.
OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def http(url, data=None, headers=None, timeout=60):
    req = urllib.request.Request(url, data=data, headers=headers or {})
    with OPENER.open(req, timeout=timeout) as r:
        return r.read()


def esrgan(img: Image.Image) -> Image.Image:
    """×4 через RealESRGAN на ComfyUI."""
    buf = io.BytesIO()
    img.save(buf, "PNG")
    boundary = uuid.uuid4().hex
    body = (
        f"--{boundary}\r\nContent-Disposition: form-data; name=\"overwrite\"\r\n\r\ntrue\r\n"
        f"--{boundary}\r\nContent-Disposition: form-data; name=\"image\"; filename=\"board.png\"\r\n"
        f"Content-Type: image/png\r\n\r\n"
    ).encode() + buf.getvalue() + f"\r\n--{boundary}--\r\n".encode()
    name = json.loads(http(f"{COMFY}/upload/image", body,
                           {"Content-Type": f"multipart/form-data; boundary={boundary}"}))["name"]
    graph = {
        "1": {"class_type": "LoadImage", "inputs": {"image": name}},
        "2": {"class_type": "UpscaleModelLoader", "inputs": {"model_name": "RealESRGAN_x4plus.pth"}},
        "3": {"class_type": "ImageUpscaleWithModel", "inputs": {"upscale_model": ["2", 0], "image": ["1", 0]}},
        "4": {"class_type": "SaveImage", "inputs": {"images": ["3", 0], "filename_prefix": "skybound/board"}},
    }
    pid = json.loads(http(f"{COMFY}/prompt", json.dumps({"prompt": graph}).encode(),
                          {"Content-Type": "application/json"}))["prompt_id"]
    for _ in range(300):
        entry = json.loads(http(f"{COMFY}/history/{pid}")).get(pid)
        if entry:
            for out in entry.get("outputs", {}).values():
                for im in out.get("images", []):
                    q = urllib.parse.urlencode({k: im[k] for k in ("filename", "subfolder", "type")})
                    return Image.open(io.BytesIO(http(f"{COMFY}/view?{q}"))).convert("RGB")
        time.sleep(1)
    raise TimeoutError("ComfyUI не ответил")


def frame(img: Image.Image) -> Image.Image:
    """Срезать небо сверху и бока поровну, чтобы осталось 9:16."""
    w, h = img.size
    top = round(h * CROP_TOP)
    ch = h - top
    cw = round(ch * SIZE[0] / SIZE[1])
    left = (w - cw) // 2
    return img.crop((left, top, left + cw, h))


def main() -> int:
    ids = sys.argv[1:] or sorted(p.stem for p in SRC.glob("*.png"))
    OUT.mkdir(parents=True, exist_ok=True)
    for sid in ids:
        img = frame(Image.open(SRC / f"{sid}.png").convert("RGB"))
        try:
            img = esrgan(img)
            how = "RealESRGAN"
        except OSError as e:
            how = f"Lanczos ({e})"
        img.resize(SIZE, Image.Resampling.LANCZOS).save(OUT / f"{sid}.jpg", quality=86)
        print(sid, how)
    return 0


if __name__ == "__main__":
    sys.exit(main())
