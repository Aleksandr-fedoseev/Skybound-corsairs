#!/usr/bin/env python3
"""Ролик бойца на ПК с видеокартой: Wan 2.2 «картинка → видео» в ComfyUI (вместо Gemini).

    python3 tools/comfy/wan_video.py mei idle
    python3 tools/comfy/wan_video.py mei idle --out art/2d/mei/video/idle_wan.mp4 --seed 2

Заготовка — art/2d/<боец>/video/ref.png, текст — из tools/sprites/video_prompts.json (как у
webctl gemini-video), ролик — art/2d/<боец>/video/<клип>.mp4. Workflow лежит на самом ПК
(wan22_i2v_api.json, настройка — tools/comfy/video_setup/README.md). Генерации по одной:
на ПК 8 ГБ видеопамяти, модели грузятся заново на каждый запуск (5–15 мин).
Только стандартная библиотека Python.
"""
from __future__ import annotations

import argparse
import json
import os
import sys
import time
import urllib.parse
import urllib.request
import uuid
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from generate import OPENER, request  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
PROMPTS = ROOT / "tools/sprites/video_prompts.json"
HOST = os.environ.get("COMFY_URL", "http://192.168.0.116:8188")
WORKFLOW = "/api/userdata/workflows%2Fwan22_i2v_api.json"
# Узлы workflow, которые меняем (см. отчёт с ПК).
N_IMAGE, N_PROMPT, N_SIZE, N_SEED, N_OUT = "1", "3", "6", "13", "16"
N_END = "17"  # своя: конечный кадр для WanFirstLastFrameToVideo
N_HIGH, N_LOW = "13", "14"  # два прохода: high noise — первая половина шагов, low — вторая
N_UNET_HIGH, N_LORA_HIGH, N_SHIFT_HIGH = "7", "8", "9"
N_UNET_LOW, N_LORA_LOW, N_SHIFT_LOW = "10", "11", "12"


def prompt(unit: str, clip: str) -> str:
    """Шаблон клипа + хвост, `{поле}` — из записи бойца (так же, как webctl gemini-video)."""
    data = json.loads(PROMPTS.read_text())
    fields = data[unit]
    tpl = fields.get(f"{clip}_full") or data["_clips"][clip]
    text = f"{tpl} {fields.get('tail') or data.get('_tail', '')}"
    for k, v in fields.items():
        text = text.replace("{" + k + "}", v)
    if "{" in text:
        raise SystemExit(f"у {unit} не заполнено поле: {text[text.index('{'):][:30]}")
    out, cap = [], True
    for ch in text:
        if cap and ch.isalpha():
            out.append(ch.upper())
            cap = False
        else:
            out.append(ch)
            if ch == ".":
                cap = True
            elif not ch.isspace():
                cap = False
    return "".join(out)


def upload(path: Path) -> str:
    boundary = uuid.uuid4().hex
    body = (
        f"--{boundary}\r\nContent-Disposition: form-data; name=\"overwrite\"\r\n\r\ntrue\r\n"
        f"--{boundary}\r\nContent-Disposition: form-data; name=\"image\"; filename=\"{path.name}\"\r\n"
        "Content-Type: image/png\r\n\r\n"
    ).encode() + path.read_bytes() + f"\r\n--{boundary}--\r\n".encode()
    req = urllib.request.Request(
        HOST + "/upload/image", data=body,
        headers={"Content-Type": f"multipart/form-data; boundary={boundary}"},
    )
    with OPENER.open(req, timeout=60) as r:
        return json.loads(r.read())["name"]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("unit")
    ap.add_argument("clip")
    ap.add_argument("--out", type=Path, help="куда сохранить (по умолчанию art/2d/<боец>/video/<клип>.mp4)")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--size", default="480x848", help="ширина×высота, кратно 16")
    ap.add_argument("--length", type=int, default=81, help="кадров, 4k+1 (16 кадров/с)")
    ap.add_argument("--text", help="своя подсказка вместо video_prompts.json (Wan лучше понимает короткие)")
    ap.add_argument("--steps", type=int, default=4, help="шагов всего (чётное; больше — лучше и дольше)")
    ap.add_argument("--no-lora", action="store_true",
                    help="без ускоряющей LoRA Lightx2v: лучше слушается подсказки (с --steps 20, --cfg 3.5), в разы дольше")
    ap.add_argument("--cfg", type=float, default=1.0, help="1 — с LoRA; без неё 3–4 (работает и отрицательная подсказка)")
    ap.add_argument("--end", type=Path, help="конечный кадр: Wan дорисует движение от заготовки к этой позе")
    ap.add_argument("--start", type=Path, help="начальный кадр вместо art/2d/<боец>/video/ref.png")
    a = ap.parse_args()

    ref = a.start or ROOT / "art/2d" / a.unit / "video/ref.png"
    out = (a.out or ROOT / "art/2d" / a.unit / "video" / f"{a.clip}.mp4").resolve()
    wf = json.loads(request(HOST + WORKFLOW))
    w, h = (int(v) for v in a.size.split("x"))
    wf[N_IMAGE]["inputs"]["image"] = upload(ref)
    if a.end:
        # Первый и последний кадр заданы: тот же узел размеров, но с конечной картинкой.
        wf[N_END] = {"class_type": "LoadImage", "inputs": {"image": upload(a.end)}}
        wf[N_SIZE]["class_type"] = "WanFirstLastFrameToVideo"
        wf[N_SIZE]["inputs"]["end_image"] = [N_END, 0]
    wf[N_PROMPT]["inputs"]["text"] = a.text or prompt(a.unit, a.clip)
    if a.no_lora:
        # LoRA (узлы 8 и 11) выпадают: модели идут прямо в ModelSamplingSD3.
        wf[N_SHIFT_HIGH]["inputs"]["model"] = [N_UNET_HIGH, 0]
        wf[N_SHIFT_LOW]["inputs"]["model"] = [N_UNET_LOW, 0]
        del wf[N_LORA_HIGH], wf[N_LORA_LOW]
    for n in (N_HIGH, N_LOW):
        wf[n]["inputs"]["cfg"] = a.cfg
    half = a.steps // 2
    wf[N_HIGH]["inputs"].update(steps=a.steps, end_at_step=half)
    wf[N_LOW]["inputs"].update(steps=a.steps, start_at_step=half, end_at_step=a.steps)
    wf[N_SIZE]["inputs"].update(width=w, height=h, length=a.length)
    wf[N_SEED]["inputs"]["noise_seed"] = a.seed
    wf[N_OUT]["inputs"]["filename_prefix"] = f"wan22/{a.unit}_{a.clip}"

    t0 = time.time()
    pid = json.loads(request(HOST + "/prompt", {"prompt": wf}))["prompt_id"]
    print(f"{a.unit} {a.clip}: задача {pid}", flush=True)
    lost = 0
    while True:
        time.sleep(10)
        try:
            hist = json.loads(request(HOST + f"/history/{pid}")).get(pid)
            queue = request(HOST + "/queue").decode()
        except OSError:
            continue  # сервис перезапускается — подождём
        if not hist:
            # Ни в истории, ни в очереди: сервис упал (обычно нехватка памяти) и забыл задачу.
            lost = 0 if pid in queue else lost + 1
            if lost >= 3:
                raise SystemExit("ОШИБКА: задача пропала — ComfyUI на ПК перезапустился (нехватка памяти?)")
            continue
        status = hist.get("status", {})
        if status.get("status_str") == "error":
            msgs = [m for m in status.get("messages", []) if m[0] == "execution_error"]
            raise SystemExit(f"ОШИБКА: {msgs[-1][1].get('exception_message', '?') if msgs else status}")
        if status.get("completed"):
            break
    f = hist["outputs"][N_OUT]["gifs"][0]
    q = urllib.parse.urlencode({"filename": f["filename"], "subfolder": f["subfolder"], "type": f["type"]})
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_bytes(request(HOST + "/view?" + q, timeout=120))
    print(f"{out.relative_to(ROOT)} ({out.stat().st_size // 1024} КБ, {(time.time() - t0) / 60:.1f} мин)")


if __name__ == "__main__":
    main()
