"""Turn authored structure PNG coverage into bounded textual SVG spans."""
from collections import defaultdict
from pathlib import Path
import hashlib,json
from PIL import Image
p=Path('png')
f=json.loads((p/'meta.json').read_text())
frames={}
sha=lambda a:hashlib.sha256(a).hexdigest()
for row in f:
    path=p/row['image']
    with Image.open(path) as source:
        assert source.mode=='RGBA' and source.size==(128,192)
        a=source.getchannel('A')
        mask=a.point(lambda opacity: 255 if opacity>=16 else 0)
        x0,y0,x1,y1=bb=mask.getbbox()
        assert 0<x0<x1<128 and 0<y0<y1<192, (row,bb)
        crop=source.crop(bb)
    q=crop.convert('RGB').quantize(colors=24,dither=Image.Dither.NONE)
    p8=q.load(); a8=crop.getchannel('A').load(); palette=q.getpalette()
    groups=defaultdict(list)
    for y in range(crop.height):
        def sample(x): return (p8[x,y],min(8,(a8[x,y]+16)//32))
        x=0
        while x<crop.width:
            color=sample(x); end=x+1
            while end<crop.width and sample(end)==color: end+=1
            if color[1]:
                groups[color].append(f'M{x+x0-64},{y+y0-160}h{end-x}v1h-{end-x}z')
            x=end
    layers=[['#'+bytes(palette[i*3:i*3+3]).hex(),a,''.join(paths)] for (i,a),paths in sorted(groups.items())]
    frames.setdefault(row['family'],{})[str(row['style'])]={
        'collection':row['collection'],'input_sha256':sha(path.read_bytes()),
        'bounds':[x0-64,y0-160,x1-64,y1-160],'layers':layers}
payload={'format':1,'frame_anchor':[64,160],'source_zip_sha256':'555c6f70a4814233473113b916524fab920d9a4397ce143641c5cd7dd5767947','frames':frames}
Path('blender_building_paths.json').write_text(json.dumps(payload,separators=(',',':'))+'\n')
assert len(f)==10 and len({item['input_sha256'] for groups in frames.values() for item in groups.values()})==10
print('Baked exact collection frames',len(f))
