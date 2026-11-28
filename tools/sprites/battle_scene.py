#!/usr/bin/env python3
"""Сцена боя заново (решение №116): ракурс 3/4 как у бойцов, 2K, враги на своей палубе у трапа.

  python3 tools/sprites/battle_scene.py 1-1          # → art/2d/bg/scene/1-1-vN.png (следующий N)

Рисует Gemini через webctl (Firefox должен быть запущен: target/release/webctl start).
Образцы: фон меню (стиль и палитра), наш корабль «Ласточка», строй бойцов (ракурс и рост).
Правка последнего варианта в том же чате: webctl gemini-edit <выход.png> <текст.txt>.
"""
import subprocess
import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "art/2d/bg/scene"
REFS = OUT / "refs"
STYLE = ROOT / "assets/first_island.jpg"
OUR_SHIP = ROOT / "art/2d/ship/exterior.png"
LINEUP = ["borg", "ren", "kaya", "mei", "imperial_marine", "imperial_gunner"]

SCENE = """
Paint a vertical 9:16 battle background for my mobile anime sky-pirate gacha game, in exactly the
painted art style, palette and detail level of the first picture. ABSOLUTELY NO people, soldiers,
figures or creatures anywhere, no text, no UI — fighters will be added by the game later.
Camera: three-quarter view looking down at about 30 degrees, the same angle the fighters in the third
picture are drawn at. Mild perspective.
Two airships are moored side by side, almost touching, connected by one short wide boarding gangway
with grappling hooks.
Composition (describe it with the picture, never draw guide lines, numbers or labels):
- The top sixth of the picture: open bright sky with soft clouds and small distant floating islands only.
- Upper half, right side: the ENEMY imperial warship, close and big, hull white with navy-blue and gold
trim, blue imperial flags on its masts at the right edge. Its main deck is a LARGE flat EMPTY wooden area
across most of the width — a clear stage for five soldiers, no cannons, hatches, crates or ropes on it.
- Lower half, left side: OUR airship from the second picture — its hull and railings are warm BROWN WOOD
with dark GREEN stripes and brass fittings (never white or blue). Its main deck is a LARGE flat EMPTY
wooden area across most of the width — a clear stage for four fighters, no hatches, gratings, crates or
ropes in the middle; a few barrels and coils of rope only at the far left edge.
- The bottom sixth: the near brown wooden railing and upper hull of our ship in the foreground, with ropes.
Both decks are at about the same height and the same scale, so fighters on them look the same size.
Golden afternoon light from the top-left, soft shadows. High detail, sharp, no blur, no vignette, no
dark borders, the picture fills the whole frame edge to edge.
"""


def lineup() -> Image.Image:
    """Бойцы на белом в одну строку — образец ракурса и роста."""
    ims = []
    for u in LINEUP:
        im = Image.open(next((ROOT / "art/2d" / u).glob("idle.*"))).convert("RGB")
        im.thumbnail((600, 700))
        ims.append(im)
    sheet = Image.new("RGB", (sum(i.width for i in ims), max(i.height for i in ims)), "white")
    x = 0
    for im in ims:
        sheet.paste(im, (x, sheet.height - im.height))
        x += im.width
    return sheet


def refs() -> list[Path]:
    REFS.mkdir(parents=True, exist_ok=True)
    out = []
    for name, im in [("style", Image.open(STYLE)), ("our_ship", Image.open(OUR_SHIP)), ("lineup", lineup())]:
        im = im.convert("RGB")
        im.thumbnail((1536, 1536))
        p = REFS / f"{name}.jpg"
        im.save(p, quality=90)
        out.append(p)
    return out


def main():
    stage = sys.argv[1] if len(sys.argv) > 1 else "1-1"
    n = 1
    while (OUT / f"{stage}-v{n}.png").exists():
        n += 1
    out = OUT / f"{stage}-v{n}.png"
    prompt = REFS / "scene.txt"
    files = refs()
    prompt.write_text(SCENE.strip() + "\n")
    r = subprocess.run([ROOT / "target/release/webctl", "gemini-image", out, prompt, *files],
                       cwd=ROOT, capture_output=True, text=True)
    print((r.stdout or r.stderr).strip())
    sys.exit(r.returncode)


if __name__ == "__main__":
    main()
