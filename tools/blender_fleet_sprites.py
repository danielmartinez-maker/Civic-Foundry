"""Render four fixed-camera orientations from each editable municipal fleet mesh."""
import bpy
import os
from pathlib import Path
from mathutils import Vector
from math import pi, sqrt
out = Path(os.environ.get('CF_FLEET_OUT', 'fleet-authoring')).resolve()
sprites = out/'sprite_candidates'
sprites.mkdir(exist_ok=True)
bpy.ops.wm.open_mainfile(filepath=str(out/'Civic_Foundry_Fleet_Field_Realism.blend'))
s = bpy.context.scene
s.render.resolution_x,s.render.resolution_y=128,96
s.render.resolution_percentage=100
s.render.film_transparent=True
s.render.image_settings.color_mode='RGBA'
s.cycles.samples=24
s.cycles.use_denoising=False
cam=s.camera
cam.data.type="ORTHO"
cam.data.shift_x=0
cam.location=(12,-12,sqrt(96))
cam.rotation_euler=(-cam.location).to_track_quat('-Z','Y').to_euler()
cam.data.ortho_scale=18.5
cam.data.shift_y=.171875
for o in bpy.data.collections['04 Review stage (not exported)'].objects:
    if o.type=='MESH': o.hide_render=True
    if o.type=="LIGHT" and o.data.type=="SUN": o.rotation_euler=Vector((-1,.76,-1.25)).to_track_quat("-Z","Y").to_euler()
models=[('ambulance','01 Ambulance'),('patrol','02 Patrol'),('refuse_truck','03 Refuse Truck')]
for slug, collection in models:
    cam.data.ortho_scale=20.5 if slug == "refuse_truck" else 18.5
    for other,name in models:
        bpy.data.collections[name].hide_render=(other!=slug)
    root=next(o for o in bpy.data.collections[collection].objects if o.type=='EMPTY')
    root.location=Vector((0,0,0))
    for step in range(4):
        root.rotation_euler.z=step*pi/2
        s.render.filepath=str(sprites/f'{slug}_q{step}.png')
        bpy.ops.render.render(write_still=True)
