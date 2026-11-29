#!/usr/bin/env python3
"""Генерация референсов через ComfyUI (модель Flux 2 Klein 4B).

Промпты лежат в JSON (например, art/prompts/heroes.json): общий стиль + описание каждого
персонажа. Скрипт отправляет задания в ComfyUI, ждёт результата и сохраняет PNG.

Примеры:
    python3 tools/comfy/generate.py art/prompts/heroes.json
    python3 tools/comfy/generate.py art/prompts/heroes.json --only ren sora --variants 3
    COMFY_URL=http://192.168.0.116:8188 python3 tools/comfy/generate.py ...

Только стандартная библиотека Python, ничего ставить не нужно.
"""

from __future__ import annotations

import argparse
import json
import os
import random
import sys
import time
import urllib.parse
import urllib.request
import uuid
from pathlib import Path

DEFAULT_URL = "http://192.168.0.116:8188"

# Прокси (VPN-клиенты) не должны перехватывать запросы в локальную сеть.
OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def request(url: str, data: dict | None = None, timeout: float = 30) -> bytes:
    body = json.dumps(data).encode() if data is not None else None
    req = urllib.request.Request(url, data=body, headers={"Content-Type": "application/json"})
    with OPENER.open(req, timeout=timeout) as resp:
        return resp.read()


def build_workflow(
    prompt: str, negative: str, width: int, height: int, steps: int, cfg: float, seed: int, prefix: str
) -> dict:
    """Граф ComfyUI в API-формате для Flux 2 Klein (base, не дистиллированной)."""
    return {
        "1": {"class_type": "UNETLoader",
              "inputs": {"unet_name": "flux-2-klein-base-4b-fp8.safetensors", "weight_dtype": "default"}},
        "2": {"class_type": "CLIPLoader",
              "inputs": {"clip_name": "qwen_3_4b_fp4_flux2.safetensors", "type": "flux2"}},
        "3": {"class_type": "VAELoader", "inputs": {"vae_name": "flux2-vae.safetensors"}},
        "4": {"class_type": "CLIPTextEncode", "inputs": {"text": prompt, "clip": ["2", 0]}},
        "5": {"class_type": "CLIPTextEncode", "inputs": {"text": negative, "clip": ["2", 0]}},
        "6": {"class_type": "EmptyFlux2LatentImage",
              "inputs": {"width": width, "height": height, "batch_size": 1}},
        "7": {"class_type": "Flux2Scheduler", "inputs": {"steps": steps, "width": width, "height": height}},
        "8": {"class_type": "KSamplerSelect", "inputs": {"sampler_name": "euler"}},
        "9": {"class_type": "RandomNoise", "inputs": {"noise_seed": seed}},
        "10": {"class_type": "CFGGuider",
               "inputs": {"model": ["1", 0], "positive": ["4", 0], "negative": ["5", 0], "cfg": cfg}},
        "11": {"class_type": "SamplerCustomAdvanced",
               "inputs": {"noise": ["9", 0], "guider": ["10", 0], "sampler": ["8", 0],
                          "sigmas": ["7", 0], "latent_image": ["6", 0]}},
        "12": {"class_type": "VAEDecode", "inputs": {"samples": ["11", 0], "vae": ["3", 0]}},
        "13": {"class_type": "SaveImage", "inputs": {"images": ["12", 0], "filename_prefix": prefix}},
    }


def run(base_url: str, workflow: dict, timeout: float) -> list[bytes]:
    client_id = str(uuid.uuid4())
    resp = json.loads(request(f"{base_url}/prompt", {"prompt": workflow, "client_id": client_id}))
    if resp.get("node_errors"):
        raise RuntimeError(f"ComfyUI отклонил граф: {resp['node_errors']}")
    prompt_id = resp["prompt_id"]

    deadline = time.time() + timeout
    while time.time() < deadline:
        history = json.loads(request(f"{base_url}/history/{prompt_id}"))
        entry = history.get(prompt_id)
        if entry:
            status = entry.get("status", {})
            if status.get("status_str") == "error":
                raise RuntimeError(f"ошибка генерации: {status.get('messages')}")
            images = []
            for node_out in entry.get("outputs", {}).values():
                for img in node_out.get("images", []):
                    query = urllib.parse.urlencode(
                        {"filename": img["filename"], "subfolder": img["subfolder"], "type": img["type"]}
                    )
                    images.append(request(f"{base_url}/view?{query}", timeout=60))
            if images:
                return images
        time.sleep(2)
    raise TimeoutError(f"генерация не завершилась за {timeout:.0f} с")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("prompts", type=Path, help="JSON с промптами")
    parser.add_argument("--only", nargs="*", help="id персонажей (по умолчанию все)")
    parser.add_argument("--variants", type=int, default=1, help="вариантов на персонажа")
    parser.add_argument("--seed", type=int, help="seed первого варианта (по умолчанию случайный)")
    parser.add_argument("--out", type=Path, help="папка для PNG (по умолчанию из JSON)")
    parser.add_argument("--timeout", type=float, default=900, help="ожидание одной картинки, с")
    args = parser.parse_args()

    base_url = os.environ.get("COMFY_URL", DEFAULT_URL).rstrip("/")
    spec = json.loads(args.prompts.read_text(encoding="utf-8"))
    settings = spec["settings"]
    out_dir = args.out or (args.prompts.parent / spec["output_dir"]).resolve()
    out_dir.mkdir(parents=True, exist_ok=True)

    items = [i for i in spec["items"] if not args.only or i["id"] in args.only]
    if not items:
        print("Нет подходящих персонажей", file=sys.stderr)
        return 1

    for item in items:
        prompt = spec["style"].replace("{subject}", item["prompt"])
        # Размер, шаги и cfg можно переопределить у отдельного пункта.
        s = {**settings, **item.get("settings", {})}
        for v in range(args.variants):
            seed = (args.seed + v) if args.seed is not None else random.randrange(2**32)
            started = time.time()
            print(f"{item['id']}: вариант {v + 1}/{args.variants}, seed {seed} ...", flush=True)
            wf = build_workflow(
                prompt, spec.get("negative", ""), s["width"], s["height"],
                s["steps"], s["cfg"], seed, f"skybound/{item['id']}",
            )
            for n, png in enumerate(run(base_url, wf, args.timeout)):
                path = out_dir / f"{item['id']}_{seed}{'' if n == 0 else f'_{n}'}.png"
                path.write_bytes(png)
                print(f"  сохранено {path} ({time.time() - started:.0f} с)", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
