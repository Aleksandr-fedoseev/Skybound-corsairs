#!/usr/bin/env python3
"""Страница проверки роликов бойцов: http://localhost:8765

  python3 tools/sprites/video_review.py [порт]

Показывает art/2d/<боец>/video/<клип>.mp4 и кнопки «Принять» / «Переделать» (с заметкой).
Решения — в art/2d/video_review.json; очередь (video_queue.py) переделывает помеченные ролики.
"""
import json
import sys
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ART = ROOT / "art/2d"
REVIEW = ART / "video_review.json"
PROMPTS = ROOT / "tools/sprites/video_prompts.json"
LOG = ROOT / "target/video_queue.log"
PAGE = Path(__file__).with_name("video_review.html")
ASSETS = ROOT / "crates/game/assets"
NAMES = {"yuna": "Юна", "iva": "Ива", "vik": "Вик", "zara": "Зара", "taras": "Тарас", "tess": "Тэсс",
         "lira": "Лира", "kaya": "Кая", "borg": "Борг", "ren": "Рэн", "mei": "Мэй", "sora": "Сора",
         "drake": "Дрейк", "imperial_marine": "Морпех", "imperial_gunner": "Стрелок",
         "storm_ray": "Грозовой скат", "map_ship": "Корабль на карте"}
ORDER = ["lira", "tess", "drake", "kaya", "ren", "mei", "sora", "borg", "yuna", "iva", "vik", "zara", "taras"]
CLIPS = ["idle", "attack", "skill", "ult", "victory", "block", "hit", "death"]


def load_review():
    try:
        return json.loads(REVIEW.read_text())
    except (OSError, ValueError):
        return {}


def game():
    """Клипы героев как в игре: листы и правила показа из data/animated.json."""
    anim = json.loads((ROOT / "data/animated.json").read_text())
    heroes = [h["id"] for h in json.loads((ROOT / "data/heroes.json").read_text())]
    heroes.sort(key=lambda u: ORDER.index(u) if u in ORDER else 99)
    out = []
    for u in heroes:
        a = anim.get(u)
        if not a:
            continue
        clips = []
        for c in CLIPS:
            m = a["clips"].get(c)
            if m:
                clips.append(dict(clip=c, sheet=m.get("sheet", a["sheet"]), columns=m.get("columns", a["columns"]), **{
                    k: m[k] for k in ("row", "frames", "seq", "fps", "seconds", "pingpong") if k in m}))
        out.append({"unit": u, "name": NAMES.get(u, u), "frame": a["frame"], "clips": clips})
    return out


def listing():
    prompts = json.loads(PROMPTS.read_text())
    units = [u for u in prompts if not u.startswith("_")]
    units.sort(key=lambda u: (ORDER.index(u) if u in ORDER else 99, u))
    rev = load_review()
    out = []
    for u in units:
        d = ART / u / "video"
        ref = d / "ref.png"
        clips = []
        known = [c for c in CLIPS if c in prompts[u] or f"{c}_full" in prompts[u] or c == "death" or (c == "hit" and (d / "hit.mp4").exists())]
        for c in known:
            mp4 = d / f"{c}.mp4"
            r = rev.get(f"{u}:{c}", {})
            item = {"clip": c, "note": r.get("note", "")}
            if mp4.exists():
                mt = mp4.stat().st_mtime
                item["video"] = f"/art/{u}/video/{c}.mp4?t={int(mt)}"
                item["stale"] = ref.exists() and mt <= ref.stat().st_mtime
                same = abs(r.get("mtime", 0) - mt) < 1
                item["status"] = r.get("status") if same else "new"
                item["when"] = time.strftime("%d.%m %H:%M", time.localtime(mt))
                prev = d / f"{c}_prev.mp4"
                if prev.exists():
                    item["prev"] = f"/art/{u}/video/{c}_prev.mp4?t={int(prev.stat().st_mtime)}"
            else:
                item["status"] = "none"
            clips.append(item)
        out.append({"unit": u, "name": NAMES.get(u, u), "ref": f"/art/{u}/video/ref.png" if ref.exists() else None,
                    "clips": clips})
    log = LOG.read_text().splitlines()[-8:] if LOG.exists() else []
    return {"units": out, "log": log}


class H(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def send(self, code, body, ctype):
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        path = self.path.split("?")[0]
        if path == "/":
            return self.send(200, PAGE.read_bytes(), "text/html; charset=utf-8")
        if path == "/api/game":
            return self.send(200, json.dumps(game(), ensure_ascii=False).encode(), "application/json")
        if path.startswith("/units/"):
            f = (ASSETS / path[1:]).resolve()
            if (ASSETS / "units").resolve() in f.parents and f.is_file() and f.suffix == ".png":
                return self.send(200, f.read_bytes(), "image/png")
        if path == "/api/list":
            return self.send(200, json.dumps(listing(), ensure_ascii=False).encode(), "application/json")
        if path.startswith("/art/"):
            f = (ART / path[5:]).resolve()
            if ART.resolve() in f.parents and f.is_file() and f.suffix in (".mp4", ".png"):
                ctype = "video/mp4" if f.suffix == ".mp4" else "image/png"
                return self.send(200, f.read_bytes(), ctype)
        self.send(404, b"not found", "text/plain")

    def do_POST(self):
        if self.path != "/api/review":
            return self.send(404, b"", "text/plain")
        req = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        unit, clip = req["unit"], req["clip"]
        if "/" in unit or "/" in clip:
            return self.send(400, b"", "text/plain")
        mp4 = ART / unit / "video" / f"{clip}.mp4"
        if not mp4.exists():
            return self.send(404, b"", "text/plain")
        rev = load_review()
        rev[f"{unit}:{clip}"] = {"status": req["status"], "note": req.get("note", ""),
                                 "mtime": mp4.stat().st_mtime, "at": time.strftime("%Y-%m-%d %H:%M")}
        REVIEW.write_text(json.dumps(rev, ensure_ascii=False, indent=1))
        self.send(200, b"{}", "application/json")


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8765
    print(f"http://localhost:{port}", flush=True)
    ThreadingHTTPServer(("127.0.0.1", port), H).serve_forever()
