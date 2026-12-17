"""Original Civic Foundry tower cranes. Run in a factory-startup Blender background session."""
import json
import sys
from pathlib import Path

import bpy
from mathutils import Vector


def paint(obj, color):
    mat = bpy.data.materials.get(color) or bpy.data.materials.new(color)
    mat.diffuse_color = tuple((v / 255) ** 2.2 for v in bytes.fromhex(color[1:])) + (1,)
    obj.data.materials.append(mat)


def crane(height):
    collection = bpy.data.collections.new(f'Tower crane {height}')
    bpy.context.scene.collection.children.link(collection)
    art = []

    def project(v):
        return [round(52 + v.x - v.y, 2), round((v.x + v.y) / 2 - v.z, 2)]

    def beam(a, b, width, color):
        curve = bpy.data.curves.new('Steel', 'CURVE')
        curve.dimensions = '3D'
        curve.bevel_depth = width / 2
        spline = curve.splines.new('POLY')
        spline.points.add(1)
        for p, xyz in zip(spline.points, (a, b)):
            p.co = (*xyz, 1)
        obj = bpy.data.objects.new('Truss', curve)
        collection.objects.link(obj)
        paint(obj, color)
        art.append([color, width, *[project(obj.matrix_world @ p.co.xyz) for p in spline.points]])

    def block(name, center, size, colors):
        bpy.ops.mesh.primitive_cube_add(size=1, location=center)
        obj = bpy.context.object
        obj.name = name
        paint(obj, colors[0])
        obj.dimensions = size
        collection.objects.link(obj)
        bpy.context.collection.objects.unlink(obj)
        bpy.context.view_layer.update()
        for face in obj.data.polygons:
            if max(face.normal) > 0:
                art.append([colors[list(face.normal).index(1)], 0,
                            *[project(obj.matrix_world @ obj.data.vertices[i].co) for i in face.vertices]])

    gold = ('#e59929', '#af591c', '#ffe694')
    steel = ('#53616b', '#334454', '#abbac2')
    block('Ballast', (0, 0, 3), (9, 9, 6), steel)
    for x, y in ((-2, -2), (2, -2), (-2, 2), (2, 2)):
        beam((x, y, 5), (x, y, height), 1.6, '#b56420' if x < 0 else '#ffbc32')
    for z in range(6, height - 7, 8):
        for end in ((2, -2), (-2, 2)):
            beam((*end, z), (2, 2, z + 8), 1.2, '#d8841e')
            beam((*end, z), (2, 2, z), 1, '#ffd85b')
    h = height
    block('Slew deck', (0, 0, h-2), (8, 8, 4), gold)
    block('Operator cab', (2, 6, h-4), (6, 6, 7), gold)
    block('Wraparound glass', (2, 6, h-3), (6.3, 6.3, 4), ('#45859a', '#24485d', '#a1dae3'))
    block('Counterweight', (0, -6, h-1), (5, 5, 8), steel)
    beam((0, -9, h+4), (0, 0, h+16), 1, '#394750')
    beam((0, 0, h+16), (0, 46, h+4), 1, '#465361')
    for y in (-4, 4):
        beam((0, y, h+4), (0, 0, h+16), 2, '#ed981c')
    for y in range(0, 56, 8):
        beam((0, y, h), (0, y+4, h+5), 1.4, '#bc601e')
        beam((0, y+4, h+5), (0, y+8, h), 1.4, '#f5ac24')
    for z, color in ((0, '#c96b16'), (5, '#ffcb42')):
        beam((0, -9, h+z), (0, 56, h+z), 2, color)
    block('Jib tip', (0, 55, h+2), (3, 4, 7), ('#d44c28', '#962e21', '#ffba85'))
    assert all(-64 < x < 64 and -160 < y < 32 for _, _, *points in art for x, y in points)
    return art


def rig(height, offset):
    collection = bpy.data.collections[f'Tower crane {height}']
    for obj in collection.objects:
        obj.location.x += offset

    def part(name, size, color):
        bpy.ops.mesh.primitive_cube_add(size=1)
        obj = bpy.context.object
        obj.name = name
        obj.dimensions = size
        collection.objects.link(obj)
        bpy.context.collection.objects.unlink(obj)
        paint(obj, color)
        return obj

    trolley = part('Trolley', (4, 4, 3), '#334454')
    cable = part('Hoist cable', (.65, .65, 1), '#283944')
    load = part('Timber bundle', (4, 12, 5), '#ce8148')
    for frame, travel, drop in [(0, 14, 48), (60, 14, 10), (120, 52, 10),
                                (150, 52, 26), (180, 52, 10), (240, 14, 48)]:
        cable.scale.z = drop
        cable.keyframe_insert('scale', frame=frame)
        for obj, z in ((trolley, height), (cable, height-drop/2), (load, height-drop-2.5)):
            obj.location = (offset, travel, z)
            obj.keyframe_insert('location', frame=frame)


def save_scene(path):
    scene = bpy.context.scene
    scene.frame_start, scene.frame_end, scene.render.fps = 0, 239, 24
    rig(102, -60)
    rig(140, 60)
    scene.frame_set(0)
    bpy.ops.object.camera_add(location=(210, 230, 230))
    camera = bpy.context.object
    camera.data.type = 'ORTHO'
    camera.data.ortho_scale = 290
    camera.data.clip_end = 1000
    camera.rotation_euler = (Vector((0, 20, 70)) - camera.location).to_track_quat('-Z', 'Y').to_euler()
    scene.camera = camera
    scene.render.engine = 'BLENDER_WORKBENCH'
    scene.display.shading.color_type = 'MATERIAL'
    scene.render.resolution_x = scene.render.resolution_y = 1080
    for area in bpy.context.screen.areas:
        if area.type == 'VIEW_3D':
            area.spaces.active.region_3d.view_perspective = 'CAMERA'
            area.spaces.active.overlay.show_overlays = False
    bpy.ops.wm.save_as_mainfile(filepath=str(path.resolve()), compress=True)


if __name__ == '__main__':
    if not bpy.app.background:
        raise RuntimeError('Run the exporter in a separate background Blender session')
    bpy.ops.wm.read_factory_settings(use_empty=True)
    data = {height: crane(height) for height in (102, 140)}
    Path(__file__).with_suffix('.json').write_text(json.dumps(data) + '\n', encoding='utf8')
    if '--' in sys.argv:
        save_scene(Path(sys.argv[sys.argv.index('--') + 1]))
