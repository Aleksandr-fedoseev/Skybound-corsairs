#!/bin/bash
# render_fast.sh <облик> [клипы…] — чистовые кадры по два клипа сразу (память!); готовое новее движений пропускает
cd "$(dirname "$0")/../.." || exit 1; h=$1; shift
one() { m=art/2d/$1/puppet/frames/$2/meta.json
 [ $m -nt tools/blender/heroes/$1.py ] && [ $m -nt art/2d/$1/puppet/areas.json ] && return
 while [ "$(awk '/MemAvailable/{print int($2/1024)}' /proc/meminfo)" -lt 1800 ]; do sleep 2; done
 s=$SECONDS; nice blender -b -P tools/blender/puppet.py -- $1 $2 2>&1 | grep -E "Error|НЕТ|line [0-9]"
 echo "$1 $2: $(ls art/2d/$1/puppet/frames/$2/*.png | wc -l) кадров, $((SECONDS-s)) с"; }
export -f one; [ $# = 0 ] && set -- idle attack skill ult hit guard wounded death victory entry
printf '%s\n' "$@" | xargs -P 2 -I{} bash -c "one $h {}"
