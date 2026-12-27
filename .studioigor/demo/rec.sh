#!/bin/bash
# Запись боя: rec.sh <имя> <отряд a|b|c> <с какой секунды> <секунд> [герой:клип] [шаг кадров листа]
# Кадры — на диске (~/.cache/skybound-rec; /tmp — это оперативная память), там же лист <имя>.png.
cd "$(dirname "$0")/../.." || exit 1; R=$HOME/.cache/skybound-rec; rm -rf "${R:?}/$1"; mkdir -p "$R/$1"; cp .studioigor/demo/save_$2.json "$R/$1.save"
[ -n "$5" ] && export SKYBOUND_PLAY=$5
BEVY_ASSET_ROOT=$PWD/crates/game SKYBOUND_SAVE=$R/$1.save SKYBOUND_SCREEN=battle SKYBOUND_STAGE=${STAGE:-3-5} SKYBOUND_SHOT_AT=$3 SKYBOUND_RECORD=$R/$1 SKYBOUND_RECORD_SECONDS=$4 timeout 50 ./target/debug/skybound > "$R/$1.log" 2>&1; echo "код $?"
grep -E 'ERROR|panicked' "$R/$1.log" | cut -c1-200 | sort -u | head -5
python3 -I - "$R/$1" "${6:-10}" <<'P'
import glob, sys
from PIL import Image, ImageDraw
fs = sorted(glob.glob(sys.argv[1] + '/*.png')); print(len(fs), 'кадров'); fs = fs[::int(sys.argv[2])]
w, h = 157, 280; s = Image.new('RGB', (w * 12, h * -(-len(fs) // 12)))
for i, f in enumerate(fs):
    im = Image.open(f).convert('RGB').resize((w, h)); ImageDraw.Draw(im).text((3, 3), f[-8:-4], fill='yellow'); s.paste(im, (i % 12 * w, i // 12 * h))
s.save(sys.argv[1] + '.png')
P
