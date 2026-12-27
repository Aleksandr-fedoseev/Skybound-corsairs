#!/bin/bash
# tools/blender/render_hero.sh <герой> <клипы…> → кадры и страница показа; готовый клип (есть meta.json новее движений) пропускается
cd "$(dirname "$0")/../.." || exit 1; h=$1; shift
for c in "$@"; do m=art/2d/$h/puppet/frames/$c/meta.json
 [ $m -nt tools/blender/heroes/$h.py ] && [ $m -nt art/2d/$h/puppet/torso.png ] && continue
 # мало памяти — подождать, а не уронить соседей
 while [ "$(awk '/MemAvailable/{print int($2/1024)}' /proc/meminfo)" -lt 1600 ]; do sleep 5; done
 s=$SECONDS; nice blender -b -P tools/blender/puppet.py -- $h $c 2>&1 | grep -E "Error|НЕТ|line [0-9]"
 echo "$h $c: $(ls art/2d/$h/puppet/frames/$c/*.png | wc -l) кадров, $((SECONDS-s)) с"; done
nice python3 tools/sprites/smear.py $h
nice python3 tools/sprites/puppet_show.py $h
