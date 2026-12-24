"""Hands the models of prism-art to Blender, which has no interface for Rust.

All shapes, colors and light come from Rust; see src/job.rs. `render <job>...` turns models
into raw pictures, `save <raw> <png>...` compresses finished sheets, and `load <png> <raw>...`
reads them again.
"""

import json
import struct
import sys
import zlib
from pathlib import Path


def save(raw, png):
    data = Path(raw).read_bytes()
    chunks = (b'IHDR', data[:8] + bytes((8, 6, 0, 0, 0))), (b'IDAT', zlib.compress(data[8:], 9)), (b'IEND', b'')
    packed = b''.join(struct.pack('>I', len(it)) + kind + it + struct.pack('>I', zlib.crc32(kind + it)) for kind, it in chunks)
    Path(png).write_bytes(b'\x89PNG\r\n\x1a\n' + packed)


def render(path):
    import bpy
    import numpy as np
    from mathutils import Matrix, Vector

    job = json.loads(Path(path).read_text())
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene, objects = bpy.context.scene, bpy.data.objects

    def link(name, data):
        ob = objects.new(name, data)
        scene.collection.objects.link(ob)
        return ob

    def shader(name, color, rough=0.78, shine=0.15):
        material = bpy.data.materials.new(name)
        material.use_nodes = True
        node = next(it for it in material.node_tree.nodes if it.type == 'BSDF_PRINCIPLED')
        node.inputs['Base Color'].default_value = (*color, 1)
        node.inputs['Roughness'].default_value = rough
        node.inputs['Specular IOR Level'].default_value = shine
        return material, node, material.node_tree.nodes.new, material.node_tree.links.new

    def paint(coat):
        finish, color = coat['finish'], coat['color']
        rough = {'satin': 0.35, 'metal': 0.32, 'glass': 0.08, 'water': 0.06}.get(finish, 0.78)
        shine = {'glass': 0.9, 'water': 0.7, 'satin': 0.5}.get(finish, 0.15)
        material, node, new, join = shader(finish, color, rough, shine)
        if finish == 'metal':
            node.inputs['Metallic'].default_value = 0.6
        if finish == 'glow':
            node.inputs['Emission Color'].default_value = (*color, 1)
            node.inputs['Emission Strength'].default_value = 0.6
        if finish in ('siding', 'brick'):
            place, mix = new('ShaderNodeTexCoord').outputs['Object'], new('ShaderNodeMix')
            if finish == 'siding':
                pattern = new('ShaderNodeTexWave')
                pattern.bands_direction, pattern.wave_profile = 'Z', 'SAW'
                pattern.inputs['Scale'].default_value = 15
                share = pattern.outputs['Fac']
            else:
                pattern, size, split = new('ShaderNodeTexVoronoi'), new('ShaderNodeMapping'), new('ShaderNodeSeparateColor')
                size.inputs['Scale'].default_value = (34, 34, 78)
                join(place, size.inputs['Vector'])
                join(pattern.outputs['Color'], split.inputs['Color'])
                place, share = size.outputs['Vector'], split.outputs['Red']
            join(place, pattern.inputs['Vector'])
            mix.data_type = 'RGBA'
            for socket, tone in zip((it for it in mix.inputs if it.type == 'RGBA'), coat['tones']):
                socket.default_value = (*tone, 1)
            join(share, mix.inputs[0])
            join(next(it for it in mix.outputs if it.type == 'RGBA'), node.inputs['Base Color'])
        return material

    def lawn(file):
        pixels = np.fromfile(file, np.uint8).astype(np.float32) / 255
        side = round((len(pixels) / 4) ** 0.5)
        image = bpy.data.images.new('Lawn', side, side)
        image.pixels.foreach_set(pixels)
        material, node, new, join = shader('Lawn', (0, 0, 0), 1, 0)
        picture, shift = new('ShaderNodeTexImage'), new('ShaderNodeVectorMath')
        picture.image, picture.extension = image, 'EXTEND'
        shift.inputs[1].default_value = (0.5, 0.5, 0)
        join(new('ShaderNodeTexCoord').outputs['Object'], shift.inputs[0])
        join(shift.outputs[0], picture.inputs['Vector'])
        join(picture.outputs['Color'], node.inputs['Base Color'])
        return material

    leaves, node, new, join = shader('Leaves', (0, 0, 0), 0.6, 0.2)
    tint = new('ShaderNodeAttribute')
    tint.attribute_name = 'tint'
    join(tint.outputs['Color'], node.inputs['Base Color'])

    def mark(color, panes=None):
        material = bpy.data.materials.new('Mark')
        material.use_nodes = True
        nodes, join = material.node_tree.nodes, material.node_tree.links.new
        light = nodes.new('ShaderNodeEmission')
        light.inputs['Color'].default_value = (*color, 1)
        if panes:
            place, noise, tone = nodes.new('ShaderNodeTexCoord').outputs['Object'], nodes.new('ShaderNodeTexWhiteNoise'), nodes.new('ShaderNodeValToRGB')
            for action, value in (('SUBTRACT', panes['from']), ('DIVIDE', panes['size']), ('FLOOR', None), ('ADD', (panes['seed'],) * 3)):
                step = nodes.new('ShaderNodeVectorMath')
                step.operation = action
                join(place, step.inputs[0])
                if value:
                    step.inputs[1].default_value = value
                place = step.outputs[0]
            join(place, noise.inputs['Vector'])
            join(noise.outputs['Value'], tone.inputs[0])
            levels, stops = panes['levels'], tone.color_ramp.elements
            tone.color_ramp.interpolation = 'CONSTANT'
            stops.remove(stops[1])
            for at, level in enumerate(levels):
                stop = stops[0] if at == 0 else stops.new(at / len(levels))
                stop.color = (level, level, level, 1)
            most = nodes.new('ShaderNodeVectorMath')
            most.operation = 'MAXIMUM'
            join(tone.outputs['Color'], most.inputs[0])
            most.inputs[1].default_value = color
            join(most.outputs[0], light.inputs['Color'])
        join(light.outputs[0], next(it for it in nodes if it.type == 'OUTPUT_MATERIAL').inputs['Surface'])
        return material

    marks = [mark(it['dye'], it['panes']) for it in job['paints']]
    no_mark = mark((0, 0, 0))
    paints, lawns = [paint(it) for it in job['paints']], [lawn(it) for it in job['lawns']]

    pivot = link('Pivot', None)
    parts = []
    for part in job['parts']:
        mesh = bpy.data.meshes.new('Part')
        mesh.from_pydata(part['corners'], [], part['faces'])
        mesh.materials.append(leaves if part['leaves'] else lawns[part['lawn']] if part['lawn'] is not None else paints[part['paint']])
        if part['leaves']:
            colors = np.ones((len(part['leaves']), 4), np.float32)
            colors[:, :3] = part['leaves']
            mesh.color_attributes.new('tint', 'FLOAT_COLOR', 'POINT').data.foreach_set('color', colors.ravel())
        mesh.polygons.foreach_set('use_smooth', [part['smooth']] * len(mesh.polygons))
        ob = link('Part', mesh)
        ob.parent = pivot
        if part['bevel']:
            edge = ob.modifiers.new('Edge', 'BEVEL')
            edge.width, edge.segments, edge.limit_method = part['bevel'], 2, 'ANGLE'
        parts.append((ob, part['flat'], mesh.materials[0], no_mark if part['paint'] is None else marks[part['paint']]))
    ground = bpy.data.meshes.new('Catcher')
    ground.from_pydata([(-6, -6, 0), (6, -6, 0), (6, 6, 0), (-6, 6, 0)], [], [(0, 1, 2, 3)])
    catcher = link('Catcher', ground)
    catcher.is_shadow_catcher = True

    light = job['light']
    camera = scene.camera = link('Camera', bpy.data.cameras.new('Camera'))
    camera.data.type, camera.data.sensor_fit, camera.data.clip_end = 'ORTHO', 'HORIZONTAL', 100
    camera.rotation_euler = Matrix(light['camera']).transposed().to_euler()
    sun = link('Sun', bpy.data.lights.new('Sun', 'SUN'))
    sun.data.angle, sun.data.color, sun.data.energy = 0.0384, light['sun_color'], light['sun_energy']
    sun.rotation_euler = Vector(light['sun']).to_track_quat('-Z', 'Y').to_euler()
    scene.world = bpy.data.worlds.new('Sky')
    scene.world.use_nodes = True
    sky = next(it for it in scene.world.node_tree.nodes if it.type == 'BACKGROUND')
    sky.inputs['Color'].default_value = (*light['sky'], 1)

    scene.render.engine = 'CYCLES'
    cycles = scene.cycles
    cycles.device, cycles.use_denoising, cycles.denoiser = 'CPU', True, 'OPENIMAGEDENOISE'
    cycles.max_bounces, cycles.filter_width, cycles.seed = 5, 1.1, 7
    cycles.caustics_reflective = cycles.caustics_refractive = False
    scene.render.threads_mode, scene.render.threads = 'FIXED', 1
    scene.render.film_transparent = True
    scene.render.image_settings.file_format, scene.render.image_settings.color_mode = 'PNG', 'RGBA'
    scene.view_settings.view_transform = 'Standard'
    for shot in job['shots']:
        layer = shot['layer']
        pivot.rotation_euler = (0, 0, shot['turn'])
        for ob, is_flat, material, own_mark in parts:
            ob.data.materials[0] = own_mark if layer == 'dyes' else material
            is_shown = is_flat == (layer == 'flat')
            # The ground still reflects light on to walls while the camera ignores it.
            ob.hide_render = not is_shown and layer != 'solid'
            ob.visible_camera = is_shown and layer != 'shadow'
        catcher.hide_render = layer != 'shadow'
        camera.location, camera.data.ortho_scale = shot['from'], shot['width']
        scene.render.resolution_x, scene.render.resolution_y = shot['size']
        cycles.samples, cycles.use_denoising = shot['samples'], layer != 'dyes'
        scene.view_settings.view_transform = 'Raw' if layer == 'dyes' else 'Standard'
        scene.render.filepath = shot['file'] + '.png'
        bpy.ops.render.render(write_still=True)
        load(scene.render.filepath, shot['file'])
        Path(scene.render.filepath).unlink()


def load(png, raw):
    import bpy
    import numpy as np

    image = bpy.data.images.load(png)
    pixels = np.empty(len(image.pixels), np.float32)
    image.pixels.foreach_get(pixels)
    rows = pixels.reshape(image.size[1], -1)[::-1]
    (rows * 255 + 0.5).astype(np.uint8).tofile(raw)
    bpy.data.images.remove(image)


if __name__ == '__main__':
    action, *files = sys.argv[1:]
    if action == 'render':
        for file in files:
            render(file)
    else:
        for source, target in zip(files[::2], files[1::2]):
            (load if action == 'load' else save)(source, target)
