"""Страница движений новых героев: кадры Blender на палубе → mp4, плюс записи боя."""
import json, subprocess, sys, os
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from PIL import Image, ImageDraw
ROOT=Path(__file__).resolve().parents[2];O=ROOT/'.studioigor/captures/new_heroes';R=Path.home()/'.cache/skybound-rec'
CLIPS=[('idle','Стойка'),('attack','Удар'),('skill','Умение'),('ult','Ульта'),('guard','Блок'),('hit','Попадание'),('wounded','Ранен'),('death','Поражение'),('victory','Победа'),('entry','Выход в бой')]
HEROES=[('knight','Дрейк','эфирный рыцарь',{'attack':'Удар мечом с разбега','skill':'Вызов: мечом о щит','ult':'Эфирная стена'},[('dr1','Вызов в бою'),('dr2','Удар в обычном бою')]),
 ('shade','Тэсс','крышная тень',{'attack':'Кинжал: два разреза','skill':'Удар из тени','ult':'Тысяча теней'},[('tess1','Ульта в бою'),('tess2','Обычный бой')]),
 ('lantern','Ива','лекарь с медузой',{'attack':'Разряд','skill':'Оберег','ult':'Второе дыхание'},[('iva1','Ульта в бою'),('iva2','Оберег в бою')]),
 ('bard','Юна','бард с гитарой',{'attack':'Искристый аккорд','skill':'Шанти абордажа','ult':'Абордажный марш'},[('yuna1','Ульта в бою'),('yuna2','Шанти в бою')]),
 ('navigator','Лира','штурман',{'attack':'Сигнальный выстрел','skill':'Туманная завеса','ult':'Штурманский манёвр'},[('lira1','Ульта в бою'),('lira2','Обычный бой')])]
def deck(w,h,path):
    im=Image.new('RGB',(w,h));d=ImageDraw.Draw(im);top=round(h*.80)
    for y in range(h):
        k=y/h;d.line([(0,y),(w,y)],fill=tuple(round(a+(b-a)*k) for a,b in((34,120),(62,150),(96,168))))
    d.rectangle([0,top,w,h],fill=(104,74,52))
    for i in range(1,8):
        y=top+(h-top)*(i/8)**1.4;d.line([(0,y),(w,y)],fill=(82,56,40),width=2)
    d.line([(0,top),(w,top)],fill=(206,164,96),width=3);im.save(path)
def clip(art,c):
    f=ROOT/f'art/2d/{art}/puppet/frames/{c}';m=f/'meta.json'
    if not m.exists():return None
    out=O/f'{art}_{c}.mp4'
    if out.exists() and out.stat().st_mtime>m.stat().st_mtime:return out.name
    fps=json.loads(m.read_text()).get('fps',24);n=sorted(f.glob('[0-9]*.png'));w,h=Image.open(n[0]).size;H=460;W=round(w*H/h/2)*2
    bg=O/f'bg_{W}.png'
    if not bg.exists():deck(W,H,bg)
    tail='' if c in('idle','wounded','victory') else ',tpad=stop_mode=clone:stop_duration=0.6'
    subprocess.run(['ffmpeg','-v','error','-y','-loop','1','-i',bg,'-framerate',str(fps),'-pattern_type','glob','-i',str(f/'[0-9]*.png'),'-filter_complex',f'[1]scale={W}:{H}:flags=lanczos[a];[0][a]overlay=shortest=1{tail},format=yuv420p','-c:v','libx264','-crf','19','-r',str(fps),out],check=True)
    return out.name
def fight(name):
    d=R/name
    if not any(d.glob('*.png')):return None
    out=O/f'fight_{name}.mp4'
    if not out.exists() or out.stat().st_mtime<d.stat().st_mtime:subprocess.run(['ffmpeg','-v','error','-y','-framerate','30','-i',str(d/'%04d.png'),'-c:v','libx264','-crf','21','-pix_fmt','yuv420p',out],check=True)
    return out.name
h='''<!doctype html><html lang="ru"><meta charset="utf-8"><title>Новые герои в Blender</title><style>
body{margin:0;background:#0b1424;color:#e9e2d0;font:16px/1.45 system-ui,sans-serif;padding:26px}h1{color:#ffdf96;margin:0 0 6px}h2{color:#ffdf96;margin:0;font-size:30px}section{margin-top:34px;border-top:1px solid #2b3c5c;padding-top:20px}
.sub{color:#9fb3d3;margin:0 0 14px}.row{display:flex;gap:14px;flex-wrap:wrap}figure{margin:0}figcaption{padding:5px 2px;color:#c8d4ea}video{border-radius:10px;display:block;height:330px;background:#223}.big video{height:460px}.fight video{height:620px}p.wait{color:#ffb877}</style>
<h1>Новые герои после Тараса</h1><p class="sub">Движения собраны в Blender из рисованных поз. Сверху главное, ниже остальные клипы, в конце запись из игры.</p>'''
with ThreadPoolExecutor(3) as ex:
    for art,name,title,names,fights in HEROES:
        done=dict(zip([c for c,_ in CLIPS],ex.map(lambda c:clip(art,c[0]),CLIPS)))
        have=[(c,names.get(c,t),done[c]) for c,t in CLIPS if done[c]]
        fig=lambda v,t:f'<figure><video src="{v}" autoplay loop muted playsinline></video><figcaption>{t}</figcaption></figure>'
        h+=f'<section><h2>{name}</h2><p class="sub">{title}</p><div class="row big">'+''.join(fig(v,t) for c,t,v in have if c in('idle','attack','skill','ult'))+'</div><div class="row">'+''.join(fig(v,t) for c,t,v in have if c not in('idle','attack','skill','ult'))+'</div>'
        fs=[(fight(n),t) for n,t in fights];fs=[(v,t) for v,t in fs if v]
        h+='<div class="row fight">'+''.join(fig(v,t) for v,t in fs)+'</div>' if fs else '<p class="wait">Запись боя ещё готовится.</p>'
        h+='</section>';print(name,len(have),'клипов,',len(fs),'записей боя')
old=''.join(f'<div class="row big" style="margin-bottom:14px"><figure><video src="old_{c}.mp4" autoplay loop muted playsinline></video><figcaption>Было: {t}</figcaption></figure><figure><video src="knight_{c}.mp4" autoplay loop muted playsinline></video><figcaption>Стало: {t}</figcaption></figure></div>' for c,t in (('idle','стойка'),('attack','удар с разбега'),('skill','вызов')))
i=h.index('<section>');h=h[:i]+'<section><h2>Дрейк: было и стало</h2><p class="sub">Переделано по твоему отзыву</p>'+old+'</section>'+h[i:]
(O/'index.html').write_text(h+'</html>')
