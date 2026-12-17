"""Original physical-scale masonry, scored precast and built-up roof tiles.
Pure stdlib + Pillow. Opposing edges tile periodically; no sourced imagery."""
from pathlib import Path
from PIL import Image
import random, math
root=Path(__file__).resolve().parent.parent
colors={'red brick':'AB7561','umber brick':'927261','buff brick':'C4A383','ochre brick':'B89162','limestone':'D5C8B3','pale cement':'C1BCAE','bitumen':'605F59','blue gray':'8E9EA4'}
out=root/'textures';out.mkdir(exist_ok=True)
for idx,(name,h) in enumerate(colors.items()):
    rnd=random.Random(956+idx); w,hgt=384,192
    base=tuple(int(h[i:i+2],16) for i in (0,2,4));data=[]
    bx,by=(6,12) if 'brick' in name else (2,3)
    variations={(a,b):rnd.uniform(-.06,.055) for a in range(bx) for b in range(by)}
    for y in range(hgt):
        row=y*by/hgt
        for x in range(w):
            col=(x*bx/w + (int(row)%2)*.5)%bx
            variation=variations[int(col),int(row)]
            seam=min(col%1,1-col%1)*w/bx<1.0 or min(row%1,1-row%1)*hgt/by<.8
            grain=rnd.gauss(0,.013)
            if name=='bitumen':
                crease=((x%96) in (0,1))
                delta=grain + .025*math.sin(y/192*math.tau*3) - (.09 if crease else 0)
                pixel=[z*(1+delta) for z in base]
            elif name=='blue gray':
                crease=((y%24) in (0,1)); delta=grain-.12*crease
                pixel=[z*(1+delta) for z in base]
            elif seam:
                ratio=.62 if 'brick' in name else .22
                pixel=[((1-ratio)*z+ratio*m)*(1+grain) for z,m in zip(base,(166,153,134) if 'brick' in name else (99,95,83))]
            else:pixel=[z*(1+variation+grain) for z in base]
            data.append(tuple(max(0,min(255,round(v))) for v in pixel))
    im=Image.new('RGB',(w,hgt));im.putdata(data);im.save(out/(name.replace(' ','_')+'.png'),optimize=True)
