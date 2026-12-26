#!/usr/bin/env python3
"""Бесшовная панорама неба для главной через ComfyUI (Flux 2 Klein 4B).

1. Генерация широкой панорамы сразу в высоту экрана (2048×960).
2. Шов кольца: картинка сдвигается по кругу на половину ширины — стык оказывается в середине, —
   полоса вокруг стыка перерисовывается инпейнтом. Правый край теперь продолжает левый по-настоящему,
   без наложения и двоения.

    python3 tools/comfy/sky_pano.py --variants 3            # новые панорамы + шов
    python3 tools/comfy/sky_pano.py --fix art/2d/sky/x.png  # только шов готовой картинки

Результат: art/2d/sky/comfy/pano_<seed>.png (сырая) и pano_<seed>_ring.png (замкнутая).
"""
from __future__ import annotations

import argparse
import json
import os
import random
import sys
import time
import urllib.request
import uuid
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

sys.path.insert(0, str(Path(__file__).parent))
import generate  # noqa: E402
from generate import DEFAULT_URL, OPENER, run  # noqa: E402


def _patient(url, data=None, timeout=30, _plain=generate.request):
    """Сервер может минутами не отвечать, пока грузит модель или декодирует: ждём, а не падаем."""
    for _ in range(60):
        try:
            return _plain(url, data, timeout=max(timeout, 60))
        except (TimeoutError, OSError):
            time.sleep(10)
    return _plain(url, data, timeout=120)


generate.request = _patient

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "art" / "2d" / "sky" / "comfy"
BAND = 384          # ширина перерисованной полосы вокруг стыка, px
FEATHER = 64        # мягкий край полосы при вклейке, px

PROMPT = (
    "Ultra wide panoramic background painting for an anime mobile game about sky pirates. "
    "High above an endless sea of soft fluffy cumulus clouds lit by warm sunrise: peach, pink and cream "
    "cloud tops with lavender-blue shadows filling the lower half of the picture. A glowing golden sun "
    "halo low on the horizon line at middle height, fading into a clear deep cerulean blue sky at the top "
    "with a few thin wispy cirrus streaks. Far away small floating rock islands drift above the clouds: "
    "grassy tops, round trees, tiny cottages, a windmill, a thin waterfall falling into the clouds. Calm, "
    "airy, spacious. Painterly anime background art in the style of a high budget anime film, soft "
    "volumetric light, hand painted brush texture, crisp details, no characters, no people, no ships, "
    "no text, no watermark, no logo, no UI, no border."
)
SEAM_PROMPT = (
    "Seamless continuation of the painting: dense sea of fluffy peach, pink and lavender cumulus clouds "
    "filling the lower half, soft warm haze where the clouds meet the sky, clear blue sky above with thin "
    "wispy cirrus. Painterly anime background art, soft light, hand painted brush texture, no sun, "
    "no islands, no text, no people, no ships."
)
NEGATIVE = (
    "text, letters, watermark, logo, UI, frame, border, people, characters, airship, boat, blurry, "
    "low quality, photorealistic, photo, dark, night, storm, vignette, seam, split, vertical line"
)


def loaders() -> dict:
    return {
        "1": {"class_type": "UNETLoader",
              "inputs": {"unet_name": "flux-2-klein-base-4b-fp8.safetensors", "weight_dtype": "default"}},
        "2": {"class_type": "CLIPLoader",
              "inputs": {"clip_name": "qwen_3_4b_fp4_flux2.safetensors", "type": "flux2"}},
        "3": {"class_type": "VAELoader", "inputs": {"vae_name": "flux2-vae.safetensors"}},
    }


def sampler(prompt: str, seed: int, w: int, h: int, steps: int, cfg: float, latent: list, sigmas: list) -> dict:
    return {
        "4": {"class_type": "CLIPTextEncode", "inputs": {"text": prompt, "clip": ["2", 0]}},
        "5": {"class_type": "CLIPTextEncode", "inputs": {"text": NEGATIVE, "clip": ["2", 0]}},
        "7": {"class_type": "Flux2Scheduler", "inputs": {"steps": steps, "width": w, "height": h}},
        "8": {"class_type": "KSamplerSelect", "inputs": {"sampler_name": "euler"}},
        "9": {"class_type": "RandomNoise", "inputs": {"noise_seed": seed}},
        "10": {"class_type": "CFGGuider",
               "inputs": {"model": ["1", 0], "positive": ["4", 0], "negative": ["5", 0], "cfg": cfg}},
        "11": {"class_type": "SamplerCustomAdvanced",
               "inputs": {"noise": ["9", 0], "guider": ["10", 0], "sampler": ["8", 0],
                          "sigmas": sigmas, "latent_image": latent}},
        "12": {"class_type": "VAEDecode", "inputs": {"samples": ["11", 0], "vae": ["3", 0]}},
        "13": {"class_type": "SaveImage", "inputs": {"images": ["12", 0], "filename_prefix": "skybound/sky"}},
    }


def generate_wf(seed: int, w: int, h: int, steps: int, cfg: float) -> dict:
    wf = loaders()
    wf["6"] = {"class_type": "EmptyFlux2LatentImage", "inputs": {"width": w, "height": h, "batch_size": 1}}
    wf.update(sampler(PROMPT, seed, w, h, steps, cfg, ["6", 0], ["7", 0]))
    return wf


def seam_wf(image: str, mask: str, seed: int, w: int, h: int, steps: int, cfg: float, denoise: float) -> dict:
    wf = loaders()
    wf.update({
        "30": {"class_type": "LoadImage", "inputs": {"image": image}},
        "31": {"class_type": "LoadImageMask", "inputs": {"image": mask, "channel": "red"}},
        "32": {"class_type": "VAEEncode", "inputs": {"pixels": ["30", 0], "vae": ["3", 0]}},
        "33": {"class_type": "SetLatentNoiseMask", "inputs": {"samples": ["32", 0], "mask": ["31", 0]}},
        "34": {"class_type": "SplitSigmasDenoise", "inputs": {"sigmas": ["7", 0], "denoise": denoise}},
    })
    wf.update(sampler(SEAM_PROMPT, seed, w, h, steps, cfg, ["33", 0], ["34", 1]))
    return wf


def upscale_wf(image: str) -> dict:
    return {
        "40": {"class_type": "LoadImage", "inputs": {"image": image}},
        "41": {"class_type": "UpscaleModelLoader", "inputs": {"model_name": "RealESRGAN_x4plus.pth"}},
        "42": {"class_type": "ImageUpscaleWithModel", "inputs": {"upscale_model": ["41", 0], "image": ["40", 0]}},
        "43": {"class_type": "SaveImage", "inputs": {"images": ["42", 0], "filename_prefix": "skybound/sky_up"}},
    }


def upscale(url: str, src: Path) -> Path:
    """RealESRGAN ×4, затем вниз до 2× высоты экрана — чётче простого растягивания."""
    # Кольцо: по бокам подкладываем противоположный край, иначе увеличитель зеркалит края и стык виден.
    pad = 64
    a = np.asarray(Image.open(src).convert("RGB"))
    tmp = OUT / "_seam" / "wrap.png"
    tmp.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray(np.concatenate([a[:, -pad:], a, a[:, :pad]], axis=1)).save(tmp)
    dst = src.with_name(src.stem + "_x4.png")
    dst.write_bytes(run(url, upscale_wf(upload(url, tmp)), 1200)[0])
    big = Image.open(dst)
    k = big.width // (a.shape[1] + 2 * pad)
    img = big.crop((pad * k, 0, big.width - pad * k, big.height))
    h = 960
    img.resize((round(img.width * h / img.height), h), Image.Resampling.LANCZOS).save(dst)
    return dst


def upload(url: str, path: Path) -> str:
    """Кладёт картинку во входную папку ComfyUI, возвращает её имя там."""
    boundary = uuid.uuid4().hex
    body = (
        f"--{boundary}\r\nContent-Disposition: form-data; name=\"overwrite\"\r\n\r\ntrue\r\n"
        f"--{boundary}\r\nContent-Disposition: form-data; name=\"image\"; filename=\"{path.name}\"\r\n"
        f"Content-Type: image/png\r\n\r\n"
    ).encode() + path.read_bytes() + f"\r\n--{boundary}--\r\n".encode()
    req = urllib.request.Request(f"{url}/upload/image", data=body,
                                 headers={"Content-Type": f"multipart/form-data; boundary={boundary}"})
    with OPENER.open(req, timeout=60) as r:
        return json.loads(r.read())["name"]


def match_sky(img: np.ndarray, soft: np.ndarray, mid: int) -> np.ndarray:
    """Небо в перерисованной полосе чуть другого тона — тянем его цвет от краёв полосы.

    Для каждой строки цвет неба у левого и правого края полосы интерполируется через полосу, разница
    с размытым небом полосы прибавляется. Облака (не голубые пиксели) не трогаем."""
    h, w, _ = img.shape
    x0, x1 = mid - BAND // 2 - 16, min(w - 9, mid + BAND // 2 + 16)
    blur = lambda a, r: np.asarray(  # noqa: E731
        Image.fromarray(a.clip(0, 255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(r))).astype(float)
    lo = blur(img, 24)
    left, right = lo[:, x0 - 8: x0].mean(1), lo[:, x1: x1 + 8].mean(1)
    t = np.clip((np.arange(w) - x0) / (x1 - x0), 0, 1)[None, :, None]
    corr = left[:, None] * (1 - t) + right[:, None] * t - lo
    sky = np.clip((lo[..., 2] - lo[..., 0] - 20) / 40, 0, 1)
    return img + corr * (sky * soft)[..., None]


def crossfade_ring(a: np.ndarray, k: int) -> np.ndarray:
    """Кольцо смешиванием краёв: последние `k` столбцов плавно переходят в первые. Горизонт и цвета
    сходятся сами, но на участке смешивания — двоение; его потом чистит img2img."""
    w = a.shape[1]
    t = np.linspace(0, 1, k)
    t = (t * t * (3 - 2 * t))[None, :, None]
    ring = a[:, : w - k].astype(float)
    ring[:, :k] = a[:, :k] * t + a[:, w - k:] * (1 - t)
    return ring.clip(0, 255).astype(np.uint8)


def close_ring(url: str, src: Path, seed: int, steps: int, cfg: float, denoise: float, blend: int = 0) -> Path:
    """Замкнуть кольцо. `blend` = 0: стык в середину, полоса вокруг перерисовывается заново (denoise 1).
    `blend` > 0: края смешиваются на `blend` px, участок смешивания мягко чистится (denoise ~0.5):
    горизонт, дымка и цвета остаются как у соседей — полосы не видно."""
    a = np.asarray(Image.open(src).convert("RGB"))
    band = BAND
    if blend:
        a = crossfade_ring(a, blend)
        # Участок смешивания — в середину кадра.
        a = np.roll(a, a.shape[1] // 2 - blend // 2, axis=1)
        band = blend + 2 * FEATHER
    else:
        a = np.roll(a, a.shape[1] // 2, axis=1)
    h, w = a.shape[:2]
    mid = w // 2
    # В ComfyUI — только окно вокруг полосы (стороны кратны 16): кольцо целиком не обрезается.
    win_w = min(w - w % 16, (band + 384) // 16 * 16)
    h16 = h - h % 16
    x0 = mid - win_w // 2
    window = np.ascontiguousarray(a[:h16, x0: x0 + win_w])
    wm = win_w // 2
    mask = np.zeros((h16, win_w), np.uint8)
    mask[:, wm - band // 2: wm + band // 2] = 255
    tmp = OUT / "_seam"
    tmp.mkdir(parents=True, exist_ok=True)
    Image.fromarray(window).save(tmp / "rolled.png")
    Image.fromarray(mask).convert("RGB").save(tmp / "mask.png")
    name_img, name_mask = upload(url, tmp / "rolled.png"), upload(url, tmp / "mask.png")
    png = run(url, seam_wf(name_img, name_mask, seed, win_w, h16, steps, cfg, denoise), 1200)[0]
    (tmp / "fixed.png").write_bytes(png)
    fixed = np.asarray(Image.open(tmp / "fixed.png").convert("RGB")).astype(float)
    # Вклеиваем только полосу с мягким краем: остальное без лишнего прохода через VAE.
    soft = np.zeros((h16, win_w), np.uint8)
    soft[:, wm - band // 2 + FEATHER // 2: wm + band // 2 - FEATHER // 2] = 255
    soft = np.asarray(Image.fromarray(soft).filter(ImageFilter.GaussianBlur(FEATHER / 3))).astype(float) / 255
    part = window * (1 - soft[..., None]) + fixed * soft[..., None]
    if not blend:
        part = match_sky(part, soft, wm)
    out = a.copy()
    out[:h16, x0: x0 + win_w] = part.clip(0, 255).astype(np.uint8)
    out = Image.fromarray(out)
    dst = src.with_name(src.stem + "_ring.png")
    out.save(dst)
    return dst


def main() -> int:
    p = argparse.ArgumentParser()
    p.add_argument("--variants", type=int, default=1)
    p.add_argument("--seed", type=int)
    p.add_argument("--fix", type=Path, help="только замкнуть шов готовой картинки")
    p.add_argument("--up", type=Path, help="только увеличить картинку через RealESRGAN")
    p.add_argument("--width", type=int, default=2048)
    p.add_argument("--height", type=int, default=960)
    p.add_argument("--steps", type=int, default=30)
    p.add_argument("--cfg", type=float, default=4.0)
    p.add_argument("--denoise", type=float, default=1.0, help="сила перерисовки полосы шва")
    p.add_argument("--blend", type=int, default=0, help="смешать края на столько px и почистить (вместо перерисовки)")
    a = p.parse_args()
    url = os.environ.get("COMFY_URL", DEFAULT_URL).rstrip("/")
    OUT.mkdir(parents=True, exist_ok=True)
    if a.up:
        print(upscale(url, a.up), flush=True)
        return 0
    if a.fix:
        seed = a.seed if a.seed is not None else random.randrange(2**32)
        print(close_ring(url, a.fix, seed, a.steps, a.cfg, a.denoise, a.blend), flush=True)
        return 0
    for v in range(a.variants):
        seed = a.seed + v if a.seed is not None else random.randrange(2**32)
        t = time.time()
        print(f"вариант {v + 1}/{a.variants}, seed {seed} ...", flush=True)
        png = run(url, generate_wf(seed, a.width, a.height, a.steps, a.cfg), 1200)[0]
        raw = OUT / f"pano_{seed}.png"
        raw.write_bytes(png)
        print(f"  {raw} ({time.time() - t:.0f} с), шов ...", flush=True)
        print(f"  {close_ring(url, raw, seed, a.steps, a.cfg, a.denoise)} ({time.time() - t:.0f} с)", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
