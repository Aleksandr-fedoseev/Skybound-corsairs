#!/bin/bash
# draft.sh <облик> <клип> <кадры> — черновые кадры одним листом в ~/.cache/skybound-rec
cd "$(dirname "$0")/../.." || exit 1; mkdir -p ~/.cache/skybound-rec; mkdir -p art/2d/$1/puppet/test
PUPPET_SCALE=0.18 timeout 55 nice blender -b -P tools/blender/puppet.py -- $1 $2 --frame $3 2>&1 | grep -E 'Error|НЕТ|line [0-9]'
python3 - $1 $2 $3 <<'P'
import sys
from PIL import Image, ImageDraw
h,c,fs=sys.argv[1],sys.argv[2],sys.argv[3].split(',')
ims=[Image.open(f'art/2d/{h}/puppet/test/{c}_{int(f):03}.png').convert('RGBA') for f in fs]
w,hh=ims[0].size;n=min(len(ims),7);s=Image.new('RGBA',(w*n,hh*-(-len(ims)//n)),(96,120,140,255))
for i,(im,f) in enumerate(zip(ims,fs)): s.alpha_composite(im,(i%n*w,i//n*hh));ImageDraw.Draw(s).text((i%n*w+5,i//n*hh+5),f'{c} {f}',fill='yellow')
s.convert('RGB').save(__import__('os').path.expanduser(f'~/.cache/skybound-rec/d_{h}_{c}.png'));print(c,s.size)
P
