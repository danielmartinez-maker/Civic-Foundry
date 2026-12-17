"""Render candidate atlas frames from original editable commercial fleet collections.
Run once per Cargo_Equipment.blend or Passenger_Equipment.blend with -- output-dir.
"""
import bpy
import math
import sys
from pathlib import Path
from mathutils import Vector

out = Path(sys.argv[-1]).resolve()
out.mkdir(parents=True, exist_ok=True)
scene = bpy.context.scene
sets = {c.get('body_type') for c in bpy.data.collections if c.asset_data}
available = set(('van', 'box', 'reefer', 'curtain', 'container', 'tanker', 'dump', 'flatbed', 'logs',
                 'bus', 'artic', 'coach', 'double', 'shuttle', 'tram'))
owners = set()
for o in list(scene.collection.objects):
    if o.type in ('MESH', 'EMPTY'):
        o.hide_render = True
for c in list(scene.collection.children):
    scene.collection.children.unlink(c)
instance = bpy.data.objects.new('Runtime review vehicle', None)
scene.collection.objects.link(instance)
instance.instance_type = 'COLLECTION'
scene.frame_set(1)
scene.render.engine = 'CYCLES'
scene.cycles.samples = 9
scene.cycles.use_denoising = False
scene.render.threads_mode = 'FIXED'
scene.render.threads = 2
scene.render.resolution_x, scene.render.resolution_y = 128, 96
scene.render.resolution_percentage = 100
scene.render.film_transparent = True
scene.render.image_settings.color_mode = 'RGBA'
camera = scene.camera
camera.location = (12, -12, math.sqrt(96))
camera.rotation_euler = (-camera.location).to_track_quat('-Z', 'Y').to_euler()
camera.data.type = 'ORTHO'
camera.data.shift_x = 0
camera.data.shift_y = 0.171875
light = bpy.data.lights.new('Atlas daylight', 'SUN')
ob = bpy.data.objects.new('Atlas daylight', light)
scene.collection.objects.link(ob)
light.energy = 2.5
light.angle = 0.3
ob.rotation_euler = Vector((0.8, 0.6, -1.3)).to_track_quat('-Z', 'Y').to_euler()
world = bpy.data.worlds.new('Atlas fill')
scene.world = world
world.use_nodes = True
world.node_tree.nodes['Background'].inputs['Strength'].default_value = 0.49
world.node_tree.nodes['Background'].inputs['Color'].default_value = (0.66, 0.72, 0.78, 1)
scene.view_settings.view_transform = 'AgX'
for c in sorted(bpy.data.collections, key=lambda x: x.name):
    body = c.get('body_type')
    if not c.asset_data or body not in available or 'length_m' not in c or c.get('equipment_trim'):
        continue
    if c.name.count(' | ') != 1:
        continue
    company = c.name.rsplit(' | ', 1)[1].lower()
    owners.add(company)
    instance.instance_collection = c
    camera.data.ortho_scale = max(18.5, float(c['length_m']) * 2.35)
    for q in range(4):
        instance.rotation_euler.z = q * math.pi / 2
        scene.render.filepath = str(out / f'{body}_{company}_q{q}.png')
        bpy.ops.render.render(write_still=True)
assert len(owners) == 4, owners
print('Atlas source renders', sorted(sets & available), sorted(owners), flush=True)
