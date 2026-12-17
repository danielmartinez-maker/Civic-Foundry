"""Original Blender 4.x pocket recreation kit and runtime mesh-face export.

blender -b -t 2 --factory-startup --python-exit-code 1 \
  --python tools/blender_pocket_recreation.py -- runtime.json source.blend

Each editable collection is a 6 m-wide module. Runtime scenery is projected
from those meshes, not flattened screenshots or a simulation representation.
"""
import json
import math
import sys
from functools import lru_cache
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

output, blend = (Path(p).resolve() for p in sys.argv[sys.argv.index('--') + 1:])
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.unit_settings.system = 'METRIC'
scene.unit_settings.scale_length = 2
scene['asset_kit'] = 'Civic Foundry / Pocket Recreation'
scene['license'] = 'Original, authored for Civic Foundry'

FAMILIES = ('playground', 'picnic', 'court', 'fitness', 'bike-parking', 'trailhead', 'pocket-park', 'dog-run')
STEEL = '#5e6a6f'
ALLOY = '#9ba8a8'
TIRE = '#30363a'
WOOD = '#957c62'
STONE = '#a6a397'
LIGHT = '#d0c8b4'
LEAF = ('#63784b', '#516b4f', '#78834f', '#60775d', '#76825f')
ACCENT = ('#397479', '#8d5945', '#5f7191', '#a67d4a', '#547758')

@lru_cache
def material(color):
    def linear(x):
        return x / 12.92 if x < .04045 else ((x + .055) / 1.055) ** 2.4
    rgb = tuple(linear(int(color[i:i+2], 16) / 255) for i in (1, 3, 5))
    mat = bpy.data.materials.new(color)
    mat.diffuse_color = (*rgb, 1)
    mat.use_nodes = True
    bsdf = next(n for n in mat.node_tree.nodes if n.type == 'BSDF_PRINCIPLED')
    bsdf.inputs['Base Color'].default_value = mat.diffuse_color
    bsdf.inputs['Roughness'].default_value = .39 if color in (STEEL, ALLOY) else .71
    bsdf.inputs['Metallic'].default_value = .56 if color in (STEEL, ALLOY) else .0
    mat['srgb'] = color
    return mat


def mesh(col, name, vs, faces, color):
    m = bpy.data.meshes.new(name)
    m.from_pydata(vs, [], faces)
    m.update()
    obj = bpy.data.objects.new(name, m)
    col.objects.link(obj)
    m.materials.append(material(color))
    return obj


def box(col, name, xyz, size, color, yaw=0):
    x, y, z = xyz
    a, b, c = (s / 2 for s in size)
    rot = Matrix.Rotation(yaw, 3, 'Z')
    pts = [(rot @ Vector((dx*a,dy*b,dz*c))) + Vector((x,y,z))
           for dz in (-1,1) for dx,dy in ((-1,-1),(1,-1),(1,1),(-1,1))]
    return mesh(col, name, pts, ((3,2,1,0),(0,1,5,4),(1,2,6,5),(2,3,7,6),(3,0,4,7),(4,5,6,7)), color)


def rod(col, name, start, end, r, color, n=6):
    a, b = Vector(start), Vector(end)
    q = (b-a).to_track_quat('Z','Y')
    vs = [p + q @ Vector((r*math.cos(j*math.tau/n), r*math.sin(j*math.tau/n), 0))
          for p in (a,b) for j in range(n)]
    fs = [tuple(reversed(range(n)))] + [(j,(j+1)%n,(j+1)%n+n,j+n) for j in range(n)] + [tuple(range(n,2*n))]
    return mesh(col, name, vs, fs, color)


def wheel(col, name, x, y, z, radius):
    n, sides = 14, 4
    def p(j, k):
        t, w = j*math.tau/n, k*math.tau/sides
        return (x+(radius+.032*math.cos(w))*math.cos(t), y+.032*math.sin(w),
                z+(radius+.032*math.cos(w))*math.sin(t))
    mesh(col,name,[p(j,k) for j in range(n) for k in range(sides)],
         [(j*sides+k, j*sides+(k+1)%sides, (j+1)%n*sides+(k+1)%sides, (j+1)%n*sides+k)
          for j in range(n) for k in range(sides)],TIRE)
    for k in range(3):
        t = k*math.pi/3
        dx, dz = radius*.88*math.cos(t), radius*.88*math.sin(t)
        rod(col,'Spoke',(x-dx,y,z-dz),(x+dx,y,z+dz),.012,ALLOY,4)


def bicycle(col, x, y, color, model):
    r = .195 + .009*(model % 3)
    rear, front = x-.345, x+.345
    for cx, name in ((rear,'Rear pneumatic tire'),(front,'Front pneumatic tire')):
        wheel(col,name,cx,y,r+.045,r)
    crank=(x-.12,y,.21)
    seat=(x-.225,y,.53)
    fork=(x+.218,y,.515)
    offset=(-.05 if model in (1,4) else .014)
    for name, a, b in (
        ('Chainstay',(rear,y,r+.045),crank),('Seatstay',(rear,y,r+.045),seat),
        ('Seat tube',crank,seat),('Top tube',(seat[0],y,seat[2]+offset),fork),
        ('Downtube',crank,fork),('Fork blade',fork,(front,y,r+.045)),
        ('Handlebar stem',fork,(x+.21,y,.63))):
        rod(col,name,a,b,.023,color)
    box(col,'Saddle',(seat[0]-.02,y,.563),(.16,.10,.043),TIRE)
    rod(col,'Handlebars',(x+.21,y-.1,.63),(x+.21,y+.1,.63),.023,STEEL)
    rod(col,'Crank spindle',(crank[0],y-.08,.21),(crank[0],y+.08,.21),.029,STEEL)
    if model in (2,4):
        box(col,'Rear parcel rack',(rear+.03,y,.46),(.30,.165,.027),STEEL)
    elif model == 3:
        box(col,'Front cargo basket',(front-.015,y,.48),(.20,.17,.13),WOOD)


def base(col, color, width=2.45, length=2.15):
    box(col,'Curb slab',(0,0,.025),(width,length,.05),STONE)
    box(col,'Surfacing',(0,0,.061),(width-.11,length-.11,.032),color)


def bench(col,x,y,style):
    for dx in (-.30,.30):
        rod(col,'Cast bench leg',(x+dx,y,.06),(x+dx,y,.25),.036,STEEL)
        rod(col,'Back support',(x+dx,y-.127,.22),(x+dx,y-.17,.43),.027,STEEL)
    for dy in (-.07,.0,.07):
        box(col,'Seat slat',(x,y+dy,.245),(.82,.066,.045),WOOD)
    if style not in (1,4):
        box(col,'Backrest',(x,y-.166,.39),(.82,.045,.10),WOOD)


def planting(col,x,y,style):
    box(col,'Stone planter',(x,y,.17),(.39,.39,.24),STONE, math.pi/4)
    for j, (dx,dy) in enumerate(((0,0),(.12,.04),(-.09,-.06))):
        rod(col,'Pruned foliage',(x+dx,y+dy,.27),(x+dx,y+dy,.40+.035*j),.12,LEAF[(style+j)%5],6)


def playground(col,i):
    base(col,('#b69b76','#a88a74','#aa8062','#89917a','#a58776')[i])
    z=.80+.07*i
    for x in (-.58,.08):
        for y in (-.53,.03):
            rod(col,'Play tower leg',(x,y,.07),(x,y,z+.43),.044,STEEL)
    box(col,'Textured play deck',(-.25,-.25,z),(.76,.69,.076),WOOD)
    box(col,'Shade top',(-.25,-.25,z+.46),(.86,.77,.065),ACCENT[i], (i%2)*.09)
    for n in range(4+i%2):
        box(col,'Ladder tread',(-.72-.065*n,-.23,z-.14*n),(.19,.36,.036),ALLOY)
    # Chute, side rails and low run-out. Each is a physical solid.
    a,b=Vector((.05,.08,z+.04)),Vector((.83,.48,.17))
    d=b-a; p=Vector((-d.y,d.x,0)).normalized()*.17
    vs=[a-p,a+p,b+p,b-p,a-p-Vector((0,0,.036)),a+p-Vector((0,0,.036)),
        b+p-Vector((0,0,.036)),b-p-Vector((0,0,.036))]
    mesh(col,'Folded steel chute',vs,((3,2,1,0),(0,1,5,4),(1,2,6,5),(2,3,7,6),(3,0,4,7),(4,5,6,7)),ALLOY)
    # Mark both sides of the slide with enamel rolled rails.
    for sign in (-1,1):
        rod(col,'Rolled chute edge',a+sign*p,b+sign*p,.036,ACCENT[i])
    planting(col,-.79,.64,i)


def picnic(col,i):
    base(col,('#a29f88','#9e998a','#a2a497','#9c9e87','#b0a48b')[i])
    for x in (-.37,.37):
        for y in (-.25,.20):
            rod(col,'Trestle',(x,y,.07),(x,y*.3,.51),.04,STEEL)
    for y in (-.23,-.115,0,.115,.23):
        box(col,'Table plank',(0,y,.515),(1.12,.108,.045),WOOD)
    for y in (-.49,.47):
        bench(col,0,y,1)
    for x in (-.87,.87):
        planting(col,x,-.50,i)
    if i in (0,2,4):
        rod(col,'Parasol post',(0,0,.52),(0,0,1.31),.036,STEEL)
        n = 8 if i != 4 else 6
        vs=[(.62*math.cos(j*math.tau/n), .62*math.sin(j*math.tau/n),1.17) for j in range(n)]
        for j in range(n):
            mesh(col,'Stitched canvas panel',(vs[j],vs[(j+1)%n],(0,0,1.42)),((0,1,2),),ACCENT[i] if j%2 else LIGHT)


def court(col,i):
    base(col,('#887662','#687c76','#7a8e72','#94887b','#71848e')[i],2.55,2.28)
    for y in (-.96,.96):
        box(col,'Court side line',(0,y,.083),(2.28,.042,.008),LIGHT)
    for x in (-1.14,0,1.14):
        box(col,'Playing line',(x,0,.083),(.038,1.92,.008),LIGHT)
    for n in (-1,1):
        box(col,'Lane marker',(n*.8,0,.083),(.035,.86,.008),LIGHT)
    if i in (1,3):
        for y in (-.96,.96):
            rod(col,'Net post',(0,y,.07),(0,y,.50),.041,STEEL)
        for z in (.24,.35,.48):
            rod(col,'Net strands',(0,-.94,z),(0,.94,z),.018,LIGHT)
        for j in range(9):
            y=-.92+j*.23
            rod(col,'Net tie',(0,y,.23),(0,y,.48),.013,ALLOY,4)
    else:
        x=-.98
        rod(col,'Backboard support',(x,0,.07),(x,0,1.22),.055,STEEL)
        box(col,'Backboard',(x+.07,0,1.13),(.056,.52,.31),LIGHT)
        vs=[(x+.24+.14*math.cos(j*math.tau/8),.14*math.sin(j*math.tau/8),.99) for j in range(8)]
        for j in range(8):
            rod(col,'Basket rim',vs[j],vs[(j+1)%8],.026,ACCENT[i])


def fitness(col,i):
    base(col,('#777774','#8a897c','#747f71','#83756c','#707c80')[i])
    for x,z in ((-.73,.94+i*.05),(.34,1.16+i*.03)):
        for y in (-.58,.21):
            rod(col,'Powder coated upright',(x,y,.07),(x,y,z+.035),.056,ACCENT[i])
        rod(col,'Pull-up crossbar',(x,-.58,z),(x,.21,z),.039,ALLOY)
    for x in (-.48,.46):
        rod(col,'Parallel rail foot',(x,.61,.07),(x,.61,.42),.037,STEEL)
    rod(col,'Balance rail',(-.58,.61,.42),(.61,.61,.42),.047,WOOD)
    bench(col,.79,.08,i)


def cycle_rack(col,i):
    base(col,('#aaa79a','#9c9b93','#a6a698','#9d9d9a','#a6a18e')[i])
    for j in range(2+i%2):
        y=-.65+j*.59
        rod(col,'Rack post',(-.14,y,.08),(-.14,y,.57),.038,ALLOY)
        rod(col,'Rack crown',(-.14,y,.57),(.22,y,.57),.038,ALLOY)
        rod(col,'Rack post',(.22,y,.57),(.22,y,.08),.038,ALLOY)
        if j != 1 or i in (1,3,4):
            bicycle(col,-.36+.28*j,y+.15,ACCENT[(i+j)%5],(i+j)%5)
    if i in (2,4):
        for x in (-1.03,1.03):
            for y in (-.79,.78):
                rod(col,'Shelter column',(x,y,.08),(x,y,1.03),.039,STEEL)
        # A small rear shelter canopy leaves the bicycles legible from the front.
        box(col,'Rear canopy',(0,-.53,1.03),(2.18,.63,.052),ACCENT[i])


def trailhead(col,i):
    base(col,('#9c8e72','#a89e85','#929e83','#a69d83','#959985')[i])
    for x in (-.93,-.35):
        rod(col,'Kiosk timber upright',(x,-.47,.07),(x,-.47,1.12),.062,WOOD)
    box(col,'Wayfinding panel',(-.64,-.45,.86),(.65,.082,.43),ACCENT[i])
    box(col,'Inset route map',(-.64,-.402,.86),(.54,.021,.32),LIGHT)
    for j in range(3):
        box(col,'Trail route stripe',(-.67+.07*j,-.389,.80+.059*j),(.25,.015,.026),LEAF[(i+j)%5])
    box(col,'Kiosk cap',(-.64,-.45,1.17),(.77,.40,.062),STEEL)
    bench(col,.33,.50,i)
    planting(col,.79,-.42,i)
    if i in (1,3):
        bicycle(col,.35,.0,ACCENT[(i+1)%5],i)


def park_tree(col, x, y, style):
    h=.75+style*.075
    rod(col,'Street tree trunk',(x,y,.075),(x,y,h+.25),.065,'#665744')
    for j in range(5):
        a=j*math.tau/5
        mid=(x+.25*math.cos(a),y+.25*math.sin(a),h+.10*(j%3))
        rod(col,'Scaffold branch',(x,y,h*.67),mid,.033,'#705c46')
        ring=(.12,.30,.19,.025)
        vs=[(mid[0]+r*math.cos(a+k*math.pi/3),
             mid[1]+r*math.sin(a+k*math.pi/3),
             mid[2]+level*.15) for level,r in enumerate(ring) for k in range(6)]
        faces=[(level*6+n,level*6+(n+1)%6,(level+1)*6+(n+1)%6,(level+1)*6+n)
               for level in range(3) for n in range(6)]
        faces.append(tuple(range(18,24)))
        mesh(col,'Faceted canopy cluster',vs,faces,LEAF[(style+j)%5])


def pocket_park(col,i):
    base(col,LEAF[i],2.56,2.30)
    # Cut a walk into the lawn. Offset a connecting path by variant.
    y=-.12+.07*i
    box(col,'Main gravel path',(0,y,.084),(2.42,.425,.018),'#b3a895')
    x=.51-.29*i
    box(col,'Garden walk',(x,.46,.082),(.32,1.22,.016),'#b0a691')
    park_tree(col,-.75,-.60,i)
    bench(col,.47,-.52,i)
    if i in (1,3):
        park_tree(col,.79,.63,(i+1)%5)
    else:
        planting(col,.78,.61,(i+1)%5)
    planting(col,-.77,.58,i)


def dog_run(col,i):
    base(col,('#a28e6f','#9e8b70','#a19378','#8b9276','#a8977e')[i])
    for x in (-1.10,1.10):
        for y in (-.96,0,.96):
            rod(col,'Fence post',(x,y,.07),(x,y,.43),.035,STEEL)
        for z in (.22,.405):
            rod(col,'Side fence rail',(x,-.96,z),(x,.96,z),.021,ALLOY)
    for x in (-.55,0,.55):
        rod(col,'Rear fence post',(x,-.96,.07),(x,-.96,.43),.033,STEEL)
    for z in (.22,.405):
        rod(col,'Rear fence rail',(-1.1,-.96,z),(1.1,-.96,z),.021,ALLOY)
    # Open front access between two half-panels; no simulation gate.
    for x in (-.52,.52):
        rod(col,'Entry post',(x,.96,.07),(x,.96,.43),.031,STEEL)
        rod(col,'Entry rail',(x,.96,.39),(math.copysign(1.1,x),.96,.39),.022,ALLOY)
    x=.13-.11*i
    box(col,'Agility deck',(x,.15,.34),(.67,.41,.085),WOOD)
    for y in (-.025,.32):
        rod(col,'Deck support',(x,y,.07),(x,y,.32),.039,STEEL)
    for j in range(4):
        rod(col,'Slalom pole',(-.75+j*.39,-.43,.07),(-.75+j*.39,-.43,.36),.036,ACCENT[i])


def project(col):
    faces=[]
    for ob in col.objects:
        for p in ob.data.polygons:
            x,y,z=p.normal
            if x+y+.72*z <= .001:
                continue
            vs=[ob.data.vertices[k].co for k in p.vertices]
            depth=sum(v.x+v.y+.72*v.z for v in vs)/len(vs)
            shade=max(.64,min(1.2,.87-.19*x+.11*y+.29*z))
            rgb=ob.data.materials[p.material_index]['srgb']
            color='#'+''.join(f'{min(255,round(int(rgb[k:k+2],16)*shade)):02x}' for k in (1,3,5))
            coords=[round(k,1) for v in vs for k in ((v.x-v.y)*15,(v.x+v.y)*6-v.z*23)]
            if abs(sum(coords[j]*coords[(j+3)%len(coords)]-coords[(j+2)%len(coords)]*coords[j+1]
                       for j in range(0,len(coords),2))) < .06:
                continue
            assert all(-42 <= rx <= 42 and -68 <= ry <= 14.7 for rx,ry in zip(coords[::2],coords[1::2]))
            faces.append((depth,color,coords))
    assert len(faces)>18
    return [[color,' '.join(f'{v:g}' for v in coords)] for _,color,coords in sorted(faces,key=lambda item:item[0])]


frames=[]
for i in range(5):
    for j,(family,create) in enumerate(zip(FAMILIES,(playground,picnic,court,fitness,cycle_rack,trailhead,pocket_park,dog_run))):
        c = bpy.data.collections.new(f'{family.replace("-", " ").title()} {i+1:02d}')
        scene.collection.children.link(c)
        c.asset_mark()
        c.asset_data.description=f'Civic Foundry pocket recreation, {family} variant {i+1}'
        create(c,i)
        frames.append(project(c))
        for o in c.objects:
            o.location=(j*3.28,i*3.10,0)

# One compact JSON line per asset keeps diffs and source review tractable.
header=json.dumps({'format':1,'names':FAMILIES},separators=(',',':'))[:-1]
output.write_text(header+',"frames":[\n'+',\n'.join(json.dumps(f,separators=(',',':')) for f in frames)+'\n]}\n',encoding='utf8')
look = Vector((11.48,6.2,.1))
camera=bpy.data.objects.new('Kit inspection',bpy.data.cameras.new('Kit inspection'))
scene.collection.objects.link(camera)
camera.location=look+Vector((13, -21, 26))
camera.rotation_euler=(look-camera.location).to_track_quat('-Z','Y').to_euler()
camera.data.type='ORTHO'
camera.data.ortho_scale=33.2
scene.camera=camera
scene.render.resolution_x=1620
scene.render.resolution_y=1240
scene.render.resolution_percentage=100
scene.render.engine='BLENDER_WORKBENCH'
ds=scene.display.shading
ds.light='STUDIO'
ds.color_type='MATERIAL'
ds.show_shadows=True
ds.show_cavity=True
ds.cavity_type='BOTH'
ds.background_type='WORLD'
scene.world=bpy.data.worlds.new('Slate studio')
scene.world.color=(.08,.10,.12)
bpy.context.preferences.filepaths.save_version=0
bpy.ops.wm.save_as_mainfile(filepath=str(blend))
