"""Extract Civic Foundry kit-3 Blender pavement inlays, retaining the game atlas' road footprint."""
import argparse,hashlib,json,sys
from pathlib import Path
import bpy
P=argparse.ArgumentParser()
P.add_argument('source',type=Path);P.add_argument('output',type=Path)
P.add_argument('--source-archive',type=Path,required=True)
A=P.parse_args(sys.argv[sys.argv.index('--')+1:])
widths={'local':.275,'collector':.34,'arterial':.41,'highway':.45}
kinds=('patch','repair','crack','rubber','metal')
directions={1:(0,-1),2:(1,0),4:(0,1),8:(-1,0)}
def belongs(x,y,h,m):
    h-=.004
    if max(abs(x),abs(y)) <= h: return True
    return any(m&bit and dx*x+dy*y>=h and abs(dy*x-dx*y)<=h for bit,(dx,dy) in directions.items())
frames={};counts={};dropped=0
for cls,h in widths.items():
    p=A.source/f'CF_Roads_{cls.title()}.blend'
    bpy.ops.wm.open_mainfile(filepath=str(p))
    frames[cls]=[]
    for mask in range(16):
        name=f'road_{cls}_mask_{mask:02d}_kit3_surface2'
        c=bpy.data.collections[name];w=c['width_m']*.5
        a=[]
        assert c['mask']==mask and c['tile_m']==32
        def norm(x):
            q=abs(x)
            v=q*h/w if q<=w else h+(q-w)*(0.5-h)/(16-w)
            return -v if x<0 else v
        for ob in sorted(c.objects,key=lambda v:v.name):
            kind=ob.name.split(' | ')[-1]
            if kind not in kinds:continue
            for p in ob.data.polygons:
                verts=[ob.data.vertices[i].co[:] for i in p.vertices]
                if any(not 0.008<z<.023 for x,y,z in verts): continue
                xy=[(round(norm(x)*10000),round(norm(-y)*10000)) for x,y,z in verts]
                # Verify every polygon footprint is safely inside a single convex atlas rectangle.
                # That also proves edges cannot cross an unpaved corner.
                h0=h-.004
                rects=[(-h0,-h0,h0,h0)]
                for bit,(dx,dy) in directions.items():
                    if not(mask&bit):continue
                    if dx: rects.append((0,-h0,.47,h0) if dx>0 else (-.47,-h0,0,h0))
                    else: rects.append((-h0,0,h0,.47) if dy>0 else (-h0,-.47,h0,0))
                if not any(all(x0<=x/10000<=x1 and y0<=y/10000<=y1 for x,y in xy) for x0,y0,x1,y1 in rects):
                    dropped+=1;continue
                assert all(belongs(x/10000,y/10000,h,mask) for x,y in xy)
                if len(set(xy))<3:continue
                a.append([kind,[n for pt in xy for n in pt]])
        assert len(a)>0,(cls,mask)
        frames[cls].append(sorted(a,key=lambda p:kinds.index(p[0])))
    counts[cls]=sum(map(len,frames[cls]))
out={'format':1,'units_per_tile':10000,'asset':'Civic Foundry six-class road library, kit3_surface2','source_archive_sha256':hashlib.sha256(A.source_archive.read_bytes()).hexdigest(),'frames':frames}
A.output.write_text(json.dumps(out,separators=(',',':'))+'\n')
print('ROAD INLAYS',counts,sum(counts.values()),'discarded outside supported slot',dropped,'bytes',A.output.stat().st_size)
