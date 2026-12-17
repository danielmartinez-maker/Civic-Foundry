"""Render exact authored District Life Blender geometry to existing structure slots."""
import math,sys,json,hashlib
from pathlib import Path
import bpy
from mathutils import Vector
root=Path(sys.argv[-1]).resolve(); root.mkdir(exist_ok=True,parents=True)
s=bpy.context.scene
c=s.camera
for o in list(s.objects):
    if o!=c and o.type!='LIGHT': o.hide_render=True
model=bpy.data.objects.new('Single collection bake',None);s.collection.objects.link(model); model.instance_type='COLLECTION'
u=100.0;c.location=(u,-u,math.sqrt(2*u*u/3))
c.rotation_euler=(-c.location).to_track_quat('-Z','Y').to_euler()
c.data.type='ORTHO'; c.data.ortho_scale=56.5;c.data.shift_x=0;c.data.shift_y=1/3
s.render.resolution_x=128;s.render.resolution_y=192;s.render.resolution_percentage=100
s.render.film_transparent=True;s.render.image_settings.color_mode='RGBA'
s.render.engine='CYCLES';s.cycles.samples=18;s.cycles.use_denoising=False
s.render.threads_mode='FIXED';s.render.threads=2
styles={3:6,7:16}
mapping=[('res_mid_courtyard_01','D01','Courtyard Fourplex'),('res_mid_rowhouse_01','D02','Narrow Rowhouse'),
         ('com_low_corner_01','D03','Corner Grocery'),('com_low_strip_01','D04','Main Street Arcade'),
         ('com_mid_block_01','D05','Bookshop Loft')]
meta=[]
for family,did,name in mapping:
    for style,variant in styles.items():
        exact=f'{did}_{variant:02} | {name}'
        collection=bpy.data.collections[exact]
        model.instance_collection=collection
        file=f'{family}_s{style}.png'
        s.render.filepath=str(root/file);bpy.ops.render.render(write_still=True)
        meta.append(dict(family=family,style=style,collection=exact,image=file))
(root/'meta.json').write_text(json.dumps(meta,indent=2)+'\n')
