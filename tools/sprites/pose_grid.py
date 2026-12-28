"""Сетка координат поверх рисунков поз — для разметки: python3 tools/sprites/pose_grid.py <выход.png> <облик> <позы…>"""
import sys
from PIL import Image, ImageDraw, ImageFont
S=str(__import__("pathlib").Path(__file__).resolve().parents[2]/"art/2d"/sys.argv[2]/"puppet_src")+"/"
f=ImageFont.load_default(15)
names=sys.argv[3:]
k=.62
W,H=int(1512*k),int(2688*k)
s=Image.new('RGB',(W*len(names),H))
for i,n in enumerate(names):
    im=Image.open(S+n+'.png').convert('RGB').resize((W,H));d=ImageDraw.Draw(im)
    for x in range(0,1512,100):
        d.line([(x*k,0),(x*k,H)],fill=(0,255,0) if x%500==0 else (0,150,60));d.text((x*k+2,2),str(x),fill='white',font=f);d.text((x*k+2,H/2),str(x),fill='yellow',font=f)
    for y in range(0,2688,100):
        d.line([(0,y*k),(W,y*k)],fill=(0,255,0) if y%500==0 else (0,150,60));d.text((2,y*k+1),str(y),fill='white',font=f);d.text((W/2,y*k+1),str(y),fill='yellow',font=f)
    d.text((W-90,20),n,fill='yellow',font=f)
    s.paste(im,(i*W,0))
s.save(sys.argv[1])
