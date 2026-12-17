"""Build original walking and cycling rigs and export ten 3D poses for each."""
import json
import math
from pathlib import Path
import sys

import bpy
from mathutils import Vector


def pose(bike, phase):
    # Metres, facing +X. The stance foot travels backwards at a constant speed.
    bob = 0 if bike else -.035 * math.cos(phase * math.tau * 2)
    hip = Vector((0, 0, .92 + bob))
    shoulder = hip + Vector((.29, 0, .42) if bike else (.035, 0, .52))
    yield 'coat', hip, shoulder, .34
    yield 'skin', shoulder + Vector((.07, 0, .21)), None, .36
    yield 'helmet' if bike else 'hair', shoulder + Vector((.055, 0, .32)), None, .38
    for side in (-1, 1):
        t = (phase + (.5 if side < 0 else 0)) % 1
        angle = t * math.tau
        swing = math.cos(angle)
        root = hip + Vector((0, side * .105, 0))
        if bike:
            foot = Vector((.1 + .17 * math.sin(angle), side * .14, .34 + .17 * swing))
        else:
            x = .35 - 1.4 * t if t < .5 else -.35 * math.cos((t - .5) * math.tau)
            foot = Vector((x, side * .105, .065 + .15 * max(0, -math.sin(angle))))
        delta = foot - root
        knee = (root + foot) / 2 + Vector((-delta.z, 0, delta.x)).normalized() * math.sqrt(max(0, .46**2 - delta.length_squared / 4))
        yield 'trouser', root, knee, .165
        yield 'trouser', knee, foot, .14
        yield 'shoe', foot, foot + Vector((.16, 0, 0)), .12
        arm = shoulder + Vector((0, side * .185, 0))
        hand = Vector((.53, side * .22, 1.02)) if bike else arm + Vector((-.29 * swing, 0, -.53 + .09 * swing**2))
        elbow = (arm + hand) / 2 + Vector((-.07, 0, -.07))
        yield 'sleeve', arm, elbow, .155
        yield 'sleeve', elbow, hand, .115
        yield 'skin', hand, None, .14
    if bike:
        rear, front = Vector((-.45, 0, .34)), Vector((.6, 0, .34))
        crank, seat, bar = Vector((.1, 0, .34)), Vector((0, 0, .83)), Vector((.48, 0, .83))
        for center in (rear, front):
            yield 'wheel', center, None, .68
        for a, b in ((rear, seat), (rear, crank), (seat, crank), (seat, bar), (bar, crank),
                     (front, bar), (bar, Vector((.53, 0, 1.02)))):
            yield 'frame', a, b, .07


COLORS = {'coat': 'e24d32', 'sleeve': 'f47938', 'skin': 'dc9565', 'helmet': 'ffdc50',
          'hair': '462936', 'trouser': '26395a', 'shoe': '171c30', 'wheel': '191e2b', 'frame': '28bcb9'}


def animate(bike):
    base = Vector((0, 1.4 if bike else -1.4, 0))
    parts = []
    for frame in range(11):
        for i, (kind, a, b, width) in enumerate(pose(bike, frame / 10)):
            if frame == 0:
                if kind == 'wheel':
                    bpy.ops.mesh.primitive_torus_add(major_radius=.34, minor_radius=.036,
                                                   rotation=(math.pi / 2, 0, 0))
                else:
                    bpy.ops.mesh.primitive_uv_sphere_add(segments=12, ring_count=8)
                obj = bpy.context.object
                obj.name = ('Ride ' if bike else 'Walk ') + kind
                mat = bpy.data.materials.get(kind) or bpy.data.materials.new(kind)
                mat.diffuse_color = tuple((c/255)**2.2 for c in bytes.fromhex(COLORS[kind])) + (1,)
                obj.data.materials.append(mat)
                parts.append((obj, kind, width, b is not None))
            obj = parts[i][0]
            obj.location = base + (a if b is None else (a + b) / 2)
            if kind != 'wheel':
                obj.scale = (width/2, width/2, width/2 if b is None else ((b-a).length + width)/2)
            if b is not None:
                obj.rotation_mode = 'QUATERNION'
                obj.rotation_quaternion = (b-a).to_track_quat('Z', 'Y')
                obj.keyframe_insert('rotation_quaternion', frame=frame*3)
            obj.keyframe_insert('scale', frame=frame*3)
            obj.keyframe_insert('location', frame=frame*3)
    frames = []
    for frame in range(10):
        bpy.context.scene.frame_set(frame*3)
        shapes = []
        for obj, kind, width, line in parts:
            center = obj.matrix_world.translation - base
            axis = obj.rotation_quaternion @ Vector((0, 0, obj.scale.z - width/2)) if line else Vector()
            shapes.append([kind, width, *[round(v, 4) for v in (*center, *axis)]])
        frames.append(shapes)
    return frames


if __name__ == '__main__':
    if not bpy.app.background:
        raise RuntimeError('Use a fresh background Blender process')
    bpy.ops.wm.read_factory_settings(use_empty=True)
    data = {mode: animate(mode == 'cycle') for mode in ('walk', 'cycle')}
    Path(__file__).with_suffix('.json').write_text(json.dumps(data) + '\n', encoding='utf8')
    if '--' in sys.argv:
        scene = bpy.context.scene
        scene.frame_start, scene.frame_end, scene.render.fps = 0, 29, 30
        scene.frame_set(0)
        bpy.ops.object.camera_add(location=(5, -7, 4.5))
        scene.camera = camera = bpy.context.object
        camera.data.type = 'ORTHO'
        camera.data.ortho_scale = 5.5
        camera.rotation_euler = (Vector((0, 0, .85)) - camera.location).to_track_quat('-Z', 'Y').to_euler()
        scene.render.engine = 'BLENDER_WORKBENCH'
        scene.render.resolution_x = scene.render.resolution_y = 1080
        for area in bpy.context.screen.areas:
            if area.type == 'VIEW_3D':
                area.spaces.active.region_3d.view_perspective = 'CAMERA'
                area.spaces.active.overlay.show_overlays = False
        bpy.ops.wm.save_as_mainfile(filepath=str(Path(sys.argv[sys.argv.index('--')+1]).resolve()), compress=True)
