"""Sample the already-authored move/stop clips at one sixtieth of their duration.
Run with Blender on the Civilian Driving source .blend, then pass -- output.json.
The game uses normalized progress between actual adjacent simulation snapshots.
"""
import bpy
import json
import sys
from pathlib import Path
from mathutils import Vector

out = Path(sys.argv[-1])
data = {}
for label, title in [('pullAway', 'Sedan | Pull away'), ('brake', 'Sedan | Brake to stop')]:
    s = bpy.data.scenes[title]
    bpy.context.window.scene = s
    root = next(o for o in s.objects if 'Chassis travel' in o.name)
    fs = []
    for i in range(61):
        fr = s.frame_start + (s.frame_end - s.frame_start) * i / 60
        s.frame_set(int(fr), subframe=fr - int(fr))
        ds = s.view_layers[0].depsgraph
        ds.update()
        fs.append(root.evaluated_get(ds).matrix_world.translation.copy())
    d = fs[-1] - fs[0]
    if d.length < .1:
        raise ValueError(f'No travel in {title}')
    norm = [max(0., min(1., (p - fs[0]).dot(d) / d.length_squared)) for p in fs]
    name = [round(x * 10000) for x in norm]
    assert name[0] == 0 and name[-1] == 10000 and sorted(name) == name
    data[label] = name
out.write_text(json.dumps(data, indent=2) + '\n', encoding='utf-8')
