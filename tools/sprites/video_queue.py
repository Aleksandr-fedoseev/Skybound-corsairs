#!/usr/bin/env python3
"""Очередь роликов бойцов через webctl gemini-video с переключением аккаунтов Google.

  python3 tools/sprites/video_queue.py [боец:клип …]      — без списка берётся QUEUE ниже
  GEMINI_ACCOUNTS=0,3 — номера аккаунтов (gemini.google.com/u/<n>), по кругу; WAIT_MIN=20 — пауза,
  когда лимит у всех. Лог: ГОТОВ / ЛИМИТ / ОТКАЗ / ОШИБКА / ВСЁ.

Готов — ролик новее заготовки ref.png и не помечен «переделать» на странице проверки
(tools/sprites/video_review.py, решения в art/2d/video_review.json).
"""
import json
import os
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
REVIEW = ROOT / "art/2d/video_review.json"
WEBCTL = ROOT / "target/release/webctl"

# Старые герои, у которых часть клипов ещё позами (#решение пользователя 2026-12-06: сначала они).
QUEUE = [
    "yarosh:idle", "yarosh:attack", "yarosh:skill", "yarosh:ult",
    "ren:idle", "ren:attack", "ren:block",
    "lira:idle", "tess:idle", "drake:idle",
    "lira:attack", "tess:attack",
    "kaya:skill", "ren:skill", "lira:skill", "tess:skill",
    "kaya:ult", "ren:ult", "mei:ult", "lira:ult", "tess:ult",
    "kaya:victory", "ren:victory", "mei:victory", "sora:victory", "drake:victory", "lira:victory", "tess:victory",
    "kaya:block", "sora:block", "drake:block", "lira:block", "tess:block",
    "kaya:death", "ren:death", "mei:death", "sora:death", "borg:death", "drake:death", "lira:death", "tess:death",
    # Затем новые герои: удары, умения, ульты, потом победы, блоки и поражения.
    "iva:attack",
    "yuna:skill", "iva:skill", "zara:attack", "taras:attack",
    "yuna:ult", "iva:ult", "zara:skill", "taras:skill", "zara:ult", "taras:ult",
    "yarosh:victory", "yuna:victory", "iva:victory", "zara:victory", "taras:victory",
    "yarosh:block", "yuna:block", "iva:block", "zara:block", "taras:block",
    "yarosh:death", "yuna:death", "iva:death", "zara:death", "taras:death",
]


def review():
    try:
        return json.loads(REVIEW.read_text())
    except (OSError, ValueError):
        return {}


def done(unit, clip):
    d = ROOT / "art/2d" / unit / "video"
    bg = json.loads((ROOT / "tools/sprites/video_prompts.json").read_text())[unit].get(f"{clip}_bg")
    mp4, ref = d / f"{clip}.mp4", d / (f"ref_{bg}.png" if bg else "ref.png")
    if not mp4.exists() or mp4.stat().st_mtime <= ref.stat().st_mtime:
        return False
    r = review().get(f"{unit}:{clip}", {})
    # «Переделать» относится к тому ролику, который тогда лежал на диске.
    return not (r.get("status") == "redo" and abs(r.get("mtime", 0) - mp4.stat().st_mtime) < 1)


def log(msg):
    print(time.strftime("%m-%d %H:%M"), msg, flush=True)


def main():
    items = sys.argv[1:] or QUEUE
    accounts = os.environ.get("GEMINI_ACCOUNTS", "0").split(",")
    wait_min = int(os.environ.get("WAIT_MIN", "20"))
    tired = set()  # аккаунты, упёршиеся в лимит в этом круге
    refused = {}  # отказы по клипу: после трёх клип пропускаем до следующего запуска
    errors = 0
    acc = 0
    while True:
        todo = [i for i in items if not done(*i.split(":")) and refused.get(i, 0) < 3]
        if not todo:
            log("ВСЁ: очередь пройдена")
            return
        if len(tired) == len(accounts):
            log(f"ЖДУ: лимит у всех аккаунтов, пауза {wait_min} мин")
            time.sleep(wait_min * 60)
            tired.clear()
        while accounts[acc % len(accounts)] in tired:
            acc += 1
        user = accounts[acc % len(accounts)]
        item = todo[0]
        unit, clip = item.split(":")
        env = dict(os.environ, GEMINI_USER=user)
        p = subprocess.run([str(WEBCTL), "gemini-video", unit, clip], cwd=ROOT, env=env,
                           capture_output=True, text=True)
        out = (p.stdout + p.stderr).strip().splitlines()
        out = out[-1] if out else ""
        if ".mp4" in out:
            log(f"ГОТОВ {item} (u/{user})")
            errors = 0
            acc += 1  # следующий ролик — с другого аккаунта, лимиты расходуются ровно
            time.sleep(30)
        elif "ЛИМИТ" in out or "в меню нет" in out or "Aspect ratio" in out:
            log(f"ЛИМИТ u/{user}: {out[:90]}")
            tired.add(user)
            errors = 0
        elif "ОТКАЗ" in out:
            refused[item] = refused.get(item, 0) + 1
            log(f"ОТКАЗ {item} (u/{user}): {out[:90]}")
            # Отказ бывает и от лимита, и от правил: пробуем другой аккаунт.
            tired.add(user)
            errors = 0
        else:
            errors += 1
            log(f"ОШИБКА {item} (u/{user}): {out[:200]}")
            if errors >= 3:
                log("СТОП: три ошибки подряд")
                sys.exit(1)
            time.sleep(60)


if __name__ == "__main__":
    main()
