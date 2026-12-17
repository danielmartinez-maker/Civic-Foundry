"""Blender 4.x editable street furniture kit and deterministic sprite geometry export.

blender -b --factory-startup --python tools/blender_street_furniture.py -- runtime.json source.blend
"""
import json
import math
import sys
from functools import lru_cache
from pathlib import Path
import bpy
from mathutils import Vector

output, blend = map(Path, sys.argv[sys.argv.index('--') + 1:])
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.unit_settings.system = 'METRIC'

@lru_cache
def material(color):
    m = bpy.data.materials.new(color)
    def linear(v):
        return v / 12.92 if v <= .04045 else ((v + .055) / 1.055) ** 2.4
    m.diffuse_color = (*[linear(int(color[i:i+2],16)/255) for i in (1,3,5)],1)
    m['hex_color'] = color
    return m

def rings(col,name,profile,segments,palette,cx=0,cy=0,rotation=0):
    vertices = [(cx+r*math.cos(rotation+2*math.pi*i/segments),cy+r*math.sin(rotation+2*math.pi*i/segments),z)
                for z,r in profile for i in range(segments)]
    n=len(profile)
    faces=[tuple(reversed(range(segments)))]
    faces.extend((j*segments+i,j*segments+(i+1)%segments,(j+1)*segments+(i+1)%segments,(j+1)*segments+i)
                 for j in range(n-1) for i in range(segments))
    faces.append(tuple(range((n-1)*segments,n*segments)))
    me=bpy.data.meshes.new(name)
    me.from_pydata(vertices,[],faces);me.update()
    ob=bpy.data.objects.new(name,me);col.objects.link(ob)
    for color in dict.fromkeys(palette):me.materials.append(material(color))
    for p in me.polygons:
        j=0 if p.index==0 else len(palette)-1 if p.index==len(faces)-1 else min((p.index-1)//segments,len(palette)-1)
        p.material_index=list(dict.fromkeys(palette)).index(palette[j])

stone=('#a09d90','#b0a995','#9e9083','#979b96','#b6b0a9','#b4a28e','#898d89','#a59786','#a2aaa7','#c3b7a6')
leaves=('#667b48','#578062','#758c53','#8b904d','#536d4f','#858851','#477361','#6e8858','#73824b','#778e68')
enamel=('#4d765f','#3b6d75','#627783','#75785c','#416b65','#586c74','#516058','#4e6e7c','#637661','#46636f')
metal=('#626970','#777c80','#555b61','#83898b','#74716b','#687076','#585f61','#7d807d','#747c86','#656864')
accent=('#bca672','#aebb9a','#d2b980','#adbdc2','#c7b18a','#9faeab','#cbbb92','#b5aa91','#d0c4a2','#aab9a8')

def factor(i): return (.88,1,.94,1.07,1.13,.97,1.19,1.04,.91,1.10)[i]
frames=[]
for i in range(10):
    for k,kind in enumerate(('planter','recycling','bollard')):
        col=bpy.data.collections.new(f'{kind.title()} {i+1:02d}')
        scene.collection.children.link(col)
        f=factor(i); sides=(4,6,8,4,6,8,4,6,8,4)[i]
        spin=math.pi/4 if sides==4 else math.pi/8
        if kind=='planter':
            rings(col,'Cast mineral planter',[(0,.53*f),(.07,.58*f),(.44+.035*(i%4),.7*f),(.54+.035*(i%4),.72*f),
                  (.55+.035*(i%4),.58*f)],sides,[metal[i],stone[i],stone[i],stone[i], '#665142'],rotation=spin)
            z=.59+.035*(i%4)
            for n in range(5):
                a=n*2*math.pi/5; r=.23*f if n else 0
                height=z+.3+.08*((i+n)%4)
                rings(col,f'Leaf cluster {n+1}',[(z,.09),(z+.16,.21*f),(height,.025)],5,[leaves[i],leaves[(i+n+2)%10],leaves[i]],r*math.cos(a),r*math.sin(a),a)
        elif kind=='recycling':
            z=.94+.055*(i%5)
            rings(col,'Recycled alloy body',[(0,.275*f),(.07,.32*f),(.17,.36*f),(z-.10,.36*f),(z,.39*f),(z+.04,.32*f)],
                  max(8,sides),[metal[i],metal[i],enamel[i],accent[i],metal[i],enamel[i]],rotation=spin)
            rings(col,'Recessed intake',[(z+.038,.19*f),(z+.044,.19*f)],max(8,sides),['#27302e','#262e2c'],rotation=spin)
            for n in range(8):
                a=n*math.tau/8
                rings(col,f'Exterior folded rib {n+1}',[(.23,.018),(.80,.018)],4,[metal[i],metal[i]],.355*f*math.cos(a),.355*f*math.sin(a),a)
        else:
            z=.8+.075*(i%5)
            rings(col,'Concrete and steel bollard',[(0,.26*f),(.065,.28*f),(.1,.24*f),(z-.18,.14*f),(z-.1,.14*f),(z,.12*f),
                  (z+.038,.066*f)],max(6,sides),[stone[i],stone[i],metal[i],accent[i],metal[i],metal[i],metal[i]],rotation=spin)
        polygons=[]
        for ob in col.objects:
            for p in ob.data.polygons:
                x,y,z=p.normal
                if x+y+.68*z <= .005:continue
                vv=[ob.data.vertices[v].co for v in p.vertices]
                depth=sum(v.x+v.y+.68*v.z for v in vv)/len(vv)
                shade=min(1.19,max(.64,.86-.17*x+.13*y+.32*z))
                src=ob.data.materials[p.material_index]['hex_color']
                rgb='#'+''.join(f'{min(255,round(int(src[c:c+2],16)*shade)):02x}' for c in (1,3,5))
                pts=[round(c,2) for v in vv for c in ((v.x-v.y)*14,(v.x+v.y)*7-v.z*17)]
                polygons.append((depth,rgb,pts))
        assert polygons
        faces=[[color,pts] for _,color,pts in sorted(polygons,key=lambda p:p[0])]
        assert all(-45<=x<=45 and -65<=y<=14 for _,pp in faces for x,y in zip(pp[::2],pp[1::2]))
        frames.append(faces)
        for ob in col.objects:ob.location=(i*2.65,k*2.65,0)

output.write_text(json.dumps({'format':1,'names':['planter','recycling','bollard'],'frames':frames},separators=(',',':'))+'\n')
target=Vector((11.9,2.65,0))
cam=bpy.data.objects.new('Inspection Camera',bpy.data.cameras.new('Inspection Camera'))
scene.collection.objects.link(cam);cam.location=target+Vector((11,-20,23))
cam.rotation_euler=(target-cam.location).to_track_quat('-Z','Y').to_euler();cam.data.type='ORTHO';cam.data.ortho_scale=30
scene.camera=cam
scene.render.resolution_x=1440;scene.render.resolution_y=760
scene.render.resolution_percentage=100
scene.render.engine='BLENDER_WORKBENCH'
scene.display.shading.light='STUDIO';scene.display.shading.color_type='MATERIAL'
scene.display.shading.show_shadows=True;scene.display.shading.show_cavity=True
scene.display.shading.cavity_type='BOTH'
scene.world=bpy.data.worlds.new('Studio')
bpy.context.preferences.filepaths.save_version=0
bpy.ops.wm.save_as_mainfile(filepath=str(blend.resolve()))
