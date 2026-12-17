"""Produce native frames, anchor-aligned atlas, coverage checks, contact sheet."""
import json, hashlib
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
from collections import Counter
P=Path(__file__).resolve().parent.parent
data=json.loads((P/'manifest.json').read_text()); rows=data['variants'];assert len(rows)==20
source=json.loads((P/'proof'/'source_reimport.json').read_text())
small=Image.new('RGBA',(640,768)); hashes=set(); qa=[]
try:
    font=lambda size:ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf',size)
    bold=lambda size:ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf',size)
except OSError:
    font=bold=lambda size:ImageFont.load_default()
board=Image.new('RGB',(1224,1108),'#e4e2d9');draw=ImageDraw.Draw(board)
draw.rectangle((0,0,1224,110),fill='#1d3032')
draw.text((30,16),'CIVIC FOUNDRY    /    BUILT ENVIRONMENT',font=bold(14),fill='#a8c5b9',stroke_width=0)
draw.text((28,42),'The street fronts',font=bold(40),fill='#f2ead6')
draw.text((838,45),'FIELD CATALOGUE  03',font=bold(22),fill='#e3ba82')
draw.text((838,75),'20 editable building assemblies',font=font(14),fill='#d3d7cc')
for i,r in enumerate(rows):
    slug=r['slug'];hi=Image.open(P/'proof'/'supersamples'/(slug+'.png')).convert('RGBA')
    im=hi.resize((128,192),Image.Resampling.LANCZOS)
    assert im.getchannel('A').getbbox()
    im.save(P/r['png'],optimize=True)
    bx=im.getchannel('A').point(lambda a:255 if a>=16 else 0).getbbox()
    assert 1<=bx[0]<64<bx[2]<=127 and 1<=bx[1]<160<bx[3]<=191 and im.getpixel((64,160))[3]>=200,(r,bx)
    dig=hashlib.sha256(im.tobytes()).hexdigest();assert dig not in hashes;hashes.add(dig)
    x=i%5*128;y=i//5*192;small.paste(im,(x,y))
    row=dict(slug=slug,alpha16_bounds=list(bx),ground_anchor_alpha=im.getpixel((64,160))[3],pixel_sha256=dig,atlas_xy=[x,y],triangles=source[i]['triangles'])
    if 'candidate_slot' in r:row['candidate_slot']=r['candidate_slot']
    qa.append(row);r.update(atlas_xy=[x,y],bounds_alpha16=list(bx))
    col=i%5;rank=i//5;x=23+col*238;y=127+rank*236
    draw.rounded_rectangle((x,y,x+225,y+223),radius=5,fill='#f3f1e9',outline='#c9cabd',width=1)
    color={'housing':'#916947','retail':'#426b61','industrial':'#566579'}[r['program']]
    draw.text((x+11,y+11),f"{i+1:02d}   /   {r['program'].upper()}",font=bold(11),fill=color)
    crop=hi.crop(hi.getchannel('A').point(lambda a:255 if a>=16 else 0).getbbox())
    ratio=min(188/crop.width,135/crop.height);crop=crop.resize((int(crop.width*ratio),int(crop.height*ratio)),Image.Resampling.LANCZOS)
    board.paste(crop,(int(x+112-crop.width/2),int(y+158-crop.height)),crop)
    draw.line((x+11,y+169,x+214,y+169),fill='#c9cabd')
    draw.text((x+10,y+178),r['name'],font=bold(14),fill='#233538')
    draw.text((x+11,y+199),f"{r['levels']}F  ·  {r['width_m']:g} × {r['depth_m']:g} m  ·  {r['finish']}",font=font(11),fill='#455953')
small.save(P/'FacadeAtlas.png',optimize=True)
draw.text((26,1080),'Registered at lot centre • 128 × 192 px per sprite • dark + light at street scale • 7 retail / 7 housing / 6 industry',font=font(13),fill='#41554f')
board.save(P/'FacadeContactSheet.png',optimize=True)
(P/'proof'/'frame_validation.json').write_text(json.dumps(qa,indent=2)+'\n')
(P/'manifest.json').write_text(json.dumps(data,indent=2)+'\n')
print('FRAME QA PASS',len(hashes),Counter(r['program'] for r in rows), min(a['triangles'] for a in qa),max(a['triangles'] for a in qa))
