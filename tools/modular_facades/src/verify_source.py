"""blender -b Facades.blend -t 2 -P src/verify_source.py -- <pack path>"""
import bpy,sys,json,math,struct
from pathlib import Path
from mathutils import Vector
from bpy_extras.object_utils import world_to_camera_view
p=Path(sys.argv[-1]);man=json.loads((p/'manifest.json').read_text())
scene=bpy.context.scene
real=[c for c in bpy.data.collections if c.asset_data]
assert len(real)==20 and len(man['variants'])==20
assert len([o for o in scene.objects if o.instance_collection in real])==20
cam=bpy.data.objects['Building atlas 2:1 projection']
scene.render.resolution_x=128;scene.render.resolution_y=192
xy=world_to_camera_view(scene,cam,Vector((0,0,0)))
assert abs(xy.x*128-64)<.001 and abs((1-xy.y)*192-160)<.001
source={}
def extents(objects):
    xyz=[ob.matrix_world @ Vector(v) for ob in objects for v in ob.bound_box]
    return [[min(v[i] for v in xyz) for i in range(3)],[max(v[i] for v in xyz) for i in range(3)]]
def triangle_count(objects):
    tri=0
    for ob in objects:
        ob.data.calc_loop_triangles();tri+=len(ob.data.loop_triangles)
    return tri
for r in man['variants']:
    c=bpy.data.collections[r['collection']]
    assert c.asset_data and c.use_fake_user and len(c.objects)==r['modules']
    assert all(o.type=='MESH' and len(o.data.uv_layers)==1 for o in c.objects)
    assert all(im.packed_file for im in bpy.data.images if im.name.endswith('.png'))
    assert all(not o.data.validate() for o in c.objects)
    source[r['slug']]=(extents(c.objects),triangle_count(c.objects))
result=[]
for r in man['variants']:
    slug=r['slug'];bpy.ops.wm.read_factory_settings(use_empty=True)
    f=p/r['glb'];raw=f.read_bytes();assert raw[:4]==b'glTF' and len(raw)==struct.unpack_from('<I',raw,8)[0]
    data=json.loads(raw[20:20+struct.unpack_from('<I',raw,12)[0]])
    assert len(data.get('images',[]))>=2 and all('bufferView' in i and 'uri' not in i for i in data['images'])
    assert not data.get('animations')
    bpy.ops.import_scene.gltf(filepath=str(f))
    objects=[o for o in bpy.context.scene.objects if o.type=='MESH'];assert len(objects)==r['modules']
    box=extents(objects);orig,nt=source[slug]
    assert max(abs(box[i][j]-orig[i][j]) for i in (0,1) for j in (0,1,2))<.001,(box,orig)
    assert all(math.isfinite(x) for p3 in box for x in p3) and abs(box[0][2])<=.001
    tri=triangle_count(objects);assert nt==tri
    result.append(dict(slug=slug,modules=len(objects),triangles=tri,bounds_m=box,embedded_textures=len(data['images'])))
(p/'proof'/'source_reimport.json').write_text(json.dumps(result,indent=2)+'\n')
print('ROUNDTRIP_PASS: all 20 collections and GLBs, face counts, AABBs, origins, embedded textures, atlas camera verified')
