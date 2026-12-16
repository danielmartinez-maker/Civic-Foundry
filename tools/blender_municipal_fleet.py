"""Civic Foundry municipal fleet. Run in Blender 4.3+ as --background --python build_fleet.py."""
import bpy
from mathutils import Vector
from math import radians, cos, sin, pi
from pathlib import Path
import json
import os
import sys

OUT = Path(os.environ.get("CF_FLEET_OUT", "fleet-authoring"))
OUT.mkdir(parents=True, exist_ok=True)
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.unit_settings.system = 'METRIC'

def color(hex_rgb):
    v = [int(hex_rgb[i:i+2], 16) / 255 for i in (0,2,4)]
    return tuple(x / 12.92 if x <= .04045 else ((x + .055)/1.055)**2.4 for x in v)

def mat(name, rgb, metal=0, rough=.4, emiss=0):
    m = bpy.data.materials.new(name); m.diffuse_color = (*color(rgb), 1)
    m.use_nodes = True
    p = m.node_tree.nodes.get('Principled BSDF')
    p.inputs['Base Color'].default_value = m.diffuse_color
    p.inputs['Metallic'].default_value = metal
    p.inputs['Roughness'].default_value = rough
    if emiss:
        p.inputs['Emission Color'].default_value = m.diffuse_color
        p.inputs['Emission Strength'].default_value = emiss
    return m

M = {k:mat(k,*v) for k,v in {
    'Tire':('24292c',0,.83), 'Tread':('383d3e',0,.83), 'Hub':('a8adb0',.63,.39),
    'Chassis':('444d51',.18,.6), 'Glass':('244452',.20,.24), 'Glass highlight':('568193',.1,.27),
    'Ivory':('eee5d6',.03,.37), 'Scarlet':('ba4035',.15,.39), 'Navy':('233b51',.2,.38),
    'Warm yellow':('e5bf62',.12,.4), 'Olive':('657058',.15,.47), 'Leaf':('88917a',.09,.5),
    'Lamp':('fbebc7',.02,.25,.35), 'Amber':('df922f',.02,.3,.45),
    'Red lamp':('d03933',.1,.29,.28), 'Blue lamp':('3a81cd',.1,.31,.22),
    'Asphalt':('555953',0,.91), 'Concrete':('a0a192',0,.77), 'Letters':('e7deca',0,.62)
}.items()}

CURRENT = scene.collection
ROOT = None
def move(obj, name, material=None):
    obj.name = name
    for col in tuple(obj.users_collection): col.objects.unlink(obj)
    CURRENT.objects.link(obj)
    if ROOT is not None: obj.parent = ROOT
    if material: obj.data.materials.append(M[material])
    return obj

def bevel(obj, width, seg=2):
    if width:
        b=obj.modifiers.new('Beveled edges', 'BEVEL'); b.width=width; b.segments=seg
        n=obj.modifiers.new('Weighted normals', 'WEIGHTED_NORMAL'); n.keep_sharp=True
    return obj

def raw_mesh(name, vertices, faces, material):
    mesh=bpy.data.meshes.new(name+" geometry")
    mesh.from_pydata(vertices,[],faces);mesh.update()
    return move(bpy.data.objects.new(name,mesh),name,material)

def box(name, xyz, dims, material, radius=.022):
    u,v,w=(d/2 for d in dims)
    vertices=[(-u,-v,-w),(u,-v,-w),(u,v,-w),(-u,v,-w),(-u,-v,w),(u,-v,w),(u,v,w),(-u,v,w)]
    faces=[(3,2,1,0),(4,5,6,7),(0,1,5,4),(1,2,6,5),(2,3,7,6),(3,0,4,7)]
    obj=raw_mesh(name,vertices,faces,material);obj.location=xyz
    return bevel(obj,radius)

def profile(name, points, width, material, radius=.04, offset=0):
    n=len(points); vertices=[(x,offset-width/2,z) for x,z in points]+[(x,offset+width/2,z) for x,z in points]
    faces=[tuple(range(n)), tuple(range(2*n-1,n-1,-1))]
    faces += [(i,i+n,(i+1)%n+n,(i+1)%n) for i in range(n)]
    mesh=bpy.data.meshes.new(name+' geometry'); mesh.from_pydata(vertices,[],faces); mesh.update()
    obj=bpy.data.objects.new(name,mesh); move(obj,name,material)
    # The perimeter is counterclockwise in XZ, giving ±Y faces; check normal direction.
    import bmesh
    bm=bmesh.new(); bm.from_mesh(mesh); bmesh.ops.recalc_face_normals(bm,faces=list(bm.faces)); bm.to_mesh(mesh);bm.free()
    return bevel(obj,radius)

def cyl(name, xyz, radius, depth, material, yaw=0, sides=16, edge=.012):
    v=[(radius*cos(2*pi*k/sides),radius*sin(2*pi*k/sides),z) for z in (-depth/2,depth/2) for k in range(sides)]
    f=[tuple(reversed(range(sides))),tuple(range(sides,2*sides))]
    f += [(k,(k+1)%sides,(k+1)%sides+sides,k+sides) for k in range(sides)]
    obj=raw_mesh(name,v,f,material);obj.location=xyz;obj.rotation_euler.x=yaw
    return bevel(obj,edge)

def wheel(x,y,r,w):
    s=1 if y>0 else -1
    cyl('Tire', (x,y,r),r,w,'Tire',radians(90),20,.029)
    cyl('Sidewall', (x,y+s*w*.51,r),r*.74,.018,'Tread',radians(90),16,.008)
    cyl('Steel wheel', (x,y+s*w*.56,r),r*.52,.045,'Hub',radians(90),12,.01)
    cyl('Hub cap',(x,y+s*w*.63,r),r*.20,.04,'Chassis',radians(90),10,.01)

def cross(x,y,z):
    box('Medical cross horizontal',(x,y,z),(.42,.026,.13),'Scarlet',.008)
    box('Medical cross vertical',(x,y,z),(.13,.026,.42),'Scarlet',.008)

def start(name, purpose):
    global CURRENT,ROOT
    CURRENT=bpy.data.collections.new(name); scene.collection.children.link(CURRENT)
    ROOT=bpy.data.objects.new(name+' | ground pivot',None); CURRENT.objects.link(ROOT)
    ROOT.empty_display_size=.4;ROOT['Game']='Civic Foundry';ROOT['Purpose']=purpose; ROOT['Forward']='+X';ROOT['Pivot']='Centre at road level'
    return CURRENT,ROOT

def bar(x,z,w):
    box('Light bar mount',(x,0,z),(.19,w,.08),'Chassis')
    for s,m in [(-1,'Red lamp'),(1,'Blue lamp')]:
        box('Light lens',(x,s*w*.25,z+.09),(.15,w*.45,.145),m,.028)

def bumper(x,z,w):
    box('Bumper beam',(x,0,z),(.18,w,.16),'Chassis',.038)
    for s in (-1,1): box('Bumper corner',(x,s*w*.43,z+.045),(.24,.22,.18),'Chassis',.045)

def lamp_pair(x,z,offset,matl):
    for s in (-1,1): box(matl,(x,s*offset,z),(.035,.25,.13),matl,.014)

def ambulance():
    out=start('01 Ambulance','Type I municipal ambulance, unbranded')
    for x in (-1.82,1.57):
        for y in (-.91,.91): wheel(x,y,.39,.27)
    box('Frame',(0,0,.49),(5.7,1.55,.29),'Chassis')
    box('Medical module',(-1.21,0,1.48),(3.75,2.17,1.68),'Ivory',.105)
    profile('Rounded cab', [(.59,.69),(2.74,.69),(2.83,1.21),(2.39,1.43),(1.93,2.02),(.62,2.02)],1.92,'Ivory')
    profile('Windscreen',[(2.05,1.94),(2.37,1.52),(2.30,1.51),(1.98,1.93)],1.64,'Glass',.017)
    for s in (-1,1):
        y=s*1.095
        box('Red belt',(-1.2,y,1.10),(3.35,.041,.23),'Scarlet')
        box('Reflective lower band',(-1.2,y,.95),(3.35,.025,.06),'Warm yellow',.004)
        cross(-1.34,y+s*.027,1.73)
        box('Side patient glass',(-.09,y,1.78),(.75,.049,.45),'Glass',.055)
        box('Cab door window',(1.48,s*.966,1.73),(.63,.03,.37),'Glass',.056)
        box('Equipment locker',(-2.32,y+s*.027,1.62),(.44,.045,.62),'Ivory',.025)
        box('Locker latch',(-2.13,y+s*.057,1.64),(.06,.04,.2),'Chassis',.009)
        box('Side warning light',(-2.67,y,2.16),(.31,.07,.11),'Red lamp')
        box('Mirror arm',(1.87,s*1.07,1.66),(.09,.37,.06),'Chassis')
        box('Mirror pod',(1.94,s*1.26,1.68),(.19,.14,.22),'Chassis',.03)
        box('Rear door glass',(-3.087,s*.47,1.75),(.045,.63,.44),'Glass',.045)
        for k in range(4):
            mark=box('Rear chevron',(-3.10,s*(k+.5)*.21,1.09),(.039,.26,.17),'Warm yellow',.008)
            mark.rotation_euler.x=s*radians(27)
    box('Rear door seam',(-3.10,0,1.59),(.034,.033,1.12),'Chassis',.007)
    box('Rooftop ventilation',(-1.07,0,2.36),(1.04,.66,.17),'Ivory',.051)
    for i in range(5): box('Vent slot',(-1.40+i*.15,0,2.449),(.043,.50,.012),'Chassis',.004)
    bar(.45,2.31,1.61); bumper(2.85,.61,1.94); bumper(-3.09,.58,2.06)
    box('Front grille',(2.845,0,1.13),(.04,.91,.31),'Chassis',.029)
    for z in (1.05,1.14,1.23): box('Grille slat',(2.875,0,z),(.024,.70,.027),'Hub',.005)
    lamp_pair(2.88,1.1,.74,'Lamp'); lamp_pair(-3.11,1.89,.85,'Red lamp')
    return out

def patrol():
    out=start('02 Patrol','Four-door municipal patrol sedan, unbranded')
    for x in (-1.49,1.43):
        for y in (-.79,.79): wheel(x,y,.326,.24)
    profile('Body sill', [(-2.43,.42),(2.45,.42),(2.48,.75),(2.26,1.01),(-2.29,1.04),(-2.43,.94)],1.86,'Navy',.1)
    profile('Passenger cabin',[(-1.36,.97),(1.45,.97),(.70,1.61),(-.61,1.66)],1.61,'Navy',.065)
    profile('Raked windshield',[(1.39,1.06),(.82,1.55),(.74,1.54),(1.31,1.05)],1.35,'Glass',.018)
    profile('Rear glass',[(-1.36,1.04),(-.68,1.61),(-.59,1.58),(-1.25,1.00)],1.31,'Glass',.014)
    for s in (-1,1):
        box('Cream front door',(.31,s*.938,.78),(.95,.025,.49),'Ivory',.027)
        box('Cream rear door',(-.59,s*.938,.78),(.76,.025,.49),'Ivory',.027)
        box('Door stripe',(-.14,s*.956,.63),(1.74,.02,.095),'Warm yellow',.008)
        profile('Side glass', [(-1.21,1.07),(1.21,1.07),(.61,1.55),(-.59,1.56)],.04,'Glass',.015,s*.809)
        box('B pillar',(-.10,s*.834,1.33),(.10,.041,.50),'Navy',.012)
        box('Handle',(-.36,s*.976,.91),(.19,.037,.029),'Chassis',.008)
        box('Handle',(.73,s*.976,.91),(.19,.037,.029),'Chassis',.008)
        box('Mirror',(1.00,s*.954,1.16),(.22,.22,.13),'Navy',.045)
    bar(.05,1.70,1.35)
    bumper(2.44,.53,1.84); bumper(-2.42,.52,1.84)
    box('Grille',(2.473,0,.83),(.028,.70,.24),'Chassis',.022)
    lamp_pair(2.49,.83,.63,'Lamp'); lamp_pair(-2.48,.86,.68,'Red lamp')
    return out

def refuse():
    out=start('03 Refuse Truck','Rear loading municipal solid-waste truck, unbranded')
    for x in (-2.36,-1.33,2.11):
        for y in (-1.08,1.08): wheel(x,y,.52,.33)
    box('Frame',(0,0,.58),(7.70,1.82,.31),'Chassis')
    profile('Curved compactor', [(-3.83,1.00),(1.01,1.00),(1.01,2.81),(.62,3.12),(-3.04,3.15),(-3.80,2.72)],2.34,'Olive',.114)
    profile('Cab',[(1.28,.85),(3.74,.85),(3.86,2.34),(3.52,2.90),(1.43,2.90),(1.20,2.48)],2.30,'Ivory',.09)
    profile('Tilted windscreen',[(3.59,2.81),(3.85,2.39),(3.80,2.19),(3.60,2.19),(3.40,2.80)],1.99,'Glass',.024)
    box('Cab grille',(3.856,0,1.49),(.065,1.43,.56),'Chassis',.04)
    for z in (1.35,1.48,1.61): box('Radiator fin',(3.90,0,z),(.024,1.21,.038),'Hub',.007)
    for s in (-1,1):
        y=s*1.185
        box('Service stripe',(-1.46,y,1.58),(3.64,.043,.26),'Warm yellow',.028)
        for x in (-3.12,-2.44,-1.75,-1.06,-.37):
            box('Steel ribs',(x,y,2.29),(.108,.115,1.12),'Leaf',.039)
        box('Cab glass',(2.60,s*1.16,2.37),(1.66,.037,.57),'Glass',.065)
        box('Cab divider',(2.94,s*1.192,2.36),(.105,.044,.60),'Ivory',.016)
        box('Entrance step',(2.47,s*1.22,.83),(.83,.28,.11),'Hub',.019)
        box('Mirror mount',(3.38,s*1.26,2.37),(.13,.28,.075),'Chassis',.019)
        box('Mirror',(3.41,s*1.45,2.34),(.19,.15,.35),'Chassis',.023)
        box('Rear light bracket',(-3.91,s*.91,1.35),(.23,.22,.38),'Chassis',.025)
        box('Rear warning light',(-4.04,s*.91,1.43),(.07,.15,.15),'Red lamp',.023)
    profile('Loader jaw',[(-4.14,.88),(-3.23,.88),(-3.24,1.47),(-3.81,1.92),(-4.30,1.33)],1.87,'Chassis',.08)
    box('Rear pivot bar',(-4.20,0,.98),(.27,2.14,.25),'Olive',.04)
    box('Loading lip',(-4.24,0,1.23),(.16,1.77,.14),'Hub',.023)
    cyl('Exhaust stack',(1.23,1.11,2.28),.10,1.62,'Hub',0,12)
    bumper(3.91,.78,2.29); lamp_pair(3.912,1.17,.9,'Lamp')
    for y in (-.85,0,.85): box('Roof marker',(3.38,y,2.94),(.115,.12,.085),'Amber',.021)
    return out

from math import cos, sin, pi

for k,data in {
    'Primer':('33383c',.19,.61),'Rubber seal':('191c20',0,.72),
    'Rotor':('747879',.75,.48),'Brake caliper':('442e28',.15,.57),
    'Sign white':('d7d6c7',0,.53),'Sign gold':('c7b372',.1,.49),
    'Front glass':('1e343e',.08,.16),'Window trim':('202628',.25,.33),
    'Tread groove':('141919',0,.78),'Dry mud':('5e5749',0,.77),
    'Road grain':('545753',0,.88),'Wall panel':('888778',0,.65),
    'Mortar':('7a7b73',0,.82),'Tinted window':('6d8184',.28,.24),
    'Safety teal':('235c68',.07,.50),'Hose rubber':('1b2222',0,.79)
}.items():
    M[k]=mat(k,*data)

def weather(matname, lo, hi, scale=34, bump=.015, coat=.0):
    m=M[matname]; n=m.node_tree.nodes; link=m.node_tree.links
    surface=n.get('Principled BSDF')
    coord=n.new('ShaderNodeTexCoord')
    noise=n.new('ShaderNodeTexNoise');noise.label='Measured paint variation';noise.inputs['Scale'].default_value=scale
    noise.inputs['Detail'].default_value=3.3
    link.new(coord.outputs['Object'],noise.inputs['Vector'])
    ramp=n.new('ShaderNodeValToRGB')
    ramp.color_ramp.elements[0].position=.18
    ramp.color_ramp.elements[0].color=(*color(lo),1)
    ramp.color_ramp.elements[1].position=.84
    ramp.color_ramp.elements[1].color=(*color(hi),1)
    link.new(noise.outputs['Fac'],ramp.inputs['Fac'])
    link.new(ramp.outputs['Color'],surface.inputs['Base Color'])
    if bump:
        grain=n.new('ShaderNodeTexNoise');grain.inputs['Scale'].default_value=scale*8
        link.new(coord.outputs['Object'],grain.inputs['Vector'])
        bs=n.new('ShaderNodeBump');bs.inputs['Strength'].default_value=.23;bs.inputs['Distance'].default_value=bump
        link.new(grain.outputs['Fac'],bs.inputs['Height']);link.new(bs.outputs['Normal'],surface.inputs['Normal'])
    surface.inputs['Coat Weight'].default_value=coat
    surface.inputs['Coat Roughness'].default_value=.28
    m.diffuse_color=(*color(hi),1)

weather('Navy','152332','354b60',8,.002,.35)
weather('Ivory','bab6ad','e8e5d8',16,.002,.38)
weather('Olive','4b524a','6f7566',13,.002,.24)
weather('Chassis','2c3032','535554',17,.008)
weather('Tire','191b1c','2f3030',17,.008)
weather('Glass','122531','283b44',12,0,.40)
weather('Front glass','12252c','263b45',10,0,.55)
weather('Road grain','2c2d2b','6a6c68',19,.039)
weather('Concrete','798078','b4b3a7',18,.022)
weather('Wall panel','77776b','a29f90',12,.018)
for n in ('Lamp','Red lamp','Blue lamp','Amber'):
    p=M[n].node_tree.nodes.get('Principled BSDF')
    p.inputs['Emission Strength'].default_value=.09
    p.inputs['Coat Weight'].default_value=.42
    p.inputs['Roughness'].default_value=.15

def line_segment(name,a,b,thickness,material):
    av,bv=Vector(a),Vector(b); delta=bv-av
    obj=box(name,(av+bv)*.5,(thickness,thickness,delta.length),material,thickness*.24)
    obj.rotation_euler=delta.to_track_quat('Z','Y').to_euler()
    return obj

def label(name, text, xyz, size, material, axis):
    c=bpy.data.curves.new(name,'FONT'); c.body=text
    c.size=size; c.align_x='CENTER'; c.space_character=1.08
    c.extrude=.0003
    o=bpy.data.objects.new(name,c); move(o,name,material);o.location=xyz
    if axis==-1: o.rotation_euler=(pi/2,0,0)
    elif axis==1: o.rotation_euler=(pi/2,0,pi)
    elif axis==2: o.rotation_euler=(pi/2,0,pi/2)
    else: o.rotation_euler=(pi/2,0,-pi/2)
    bpy.ops.object.select_all(action='DESELECT'); o.select_set(True);bpy.context.view_layer.objects.active=o
    bpy.ops.object.convert(target='MESH');return bpy.context.object

def cut_arch(body,x,r,z):
    global ROOT
    tool=cyl('Temporary wheel well cutter',(x,0,z),r,3.6,'Primer',pi*.5,40,0)
    # The notch must be evaluated before small sheet-metal finishing bevels.
    bpy.ops.object.select_all(action='DESELECT');body.select_set(True);bpy.context.view_layer.objects.active=body
    mod=body.modifiers.new('Wheel arch clearance','BOOLEAN');mod.operation='DIFFERENCE';mod.object=tool
    bpy.ops.object.modifier_move_up(modifier=mod.name)
    bpy.ops.object.modifier_move_up(modifier=mod.name)
    bpy.ops.object.modifier_apply(modifier=mod.name)
    bpy.data.objects.remove(tool,do_unlink=True)

def axle_details(x,y,r,w):
    s=1 if y>0 else -1
    shell=y+s*(w*.5+.035)
    cyl('Inboard brake rotor',(x,shell,r),r*.41,.036,'Rotor',pi/2,24,.005)
    cyl('Alloy rim lip',(x,shell+s*.022,r),r*.49,.018,'Hub',pi/2,32,.006)
    cyl('Recessed rim pocket',(x,shell+s*.034,r),r*.42,.015,'Chassis',pi/2,24,.004)
    cyl('Wheel centre cap',(x,shell+s*.064,r),r*.16,.037,'Hub',pi/2,18,.006)
    for k in range(6):
        a=k*pi/3
        ov=box('Recessed wheel spoke',(x+cos(a)*r*.31,shell+s*.053,r+sin(a)*r*.31),(r*.27,.018,r*.095),'Hub',.007)
        ov.rotation_euler.y=-a
        cyl('Wheel nut',(x+cos(a)*r*.12,shell+s*.087,r+sin(a)*r*.12),r*.036,.015,'Rotor',pi/2,6,.002)
    # Narrow sipes in three bands. Overlays sit nearly flush on the tire crown.
    for k in range(28):
        a=k*pi/14
        for off in (-.31,.31):
            o=box('Tire tread siping',(x+cos(a)*r*.995,y+w*off,r+sin(a)*r*.995),(.009,w*.20,.048),'Tread groove',.0015)
            o.rotation_euler.y=-a

def badge_plate(x,z,serial):
    box('Pressed license plate bracket',(x,0,z),(.045,.31,.18),'Rubber seal',.016)
    box('Municipal plate enamel',(x+.027,0,z),(.012,.28,.126),'Sign white',.010)
    label('Municipal unit plate',serial,(x+.036,0,z-.022),.055,'Primer',2)

def louvers(x,y,z,width,rows):
    for i in range(rows):
        box('Formed louver',(x,y,z+i*.043),(width,.034,.017),'Chassis',.004)

for assets, model in ((ambulance(),'medical'),(patrol(),'patrol'),(refuse(),'refuse')):
    col,root=assets
    print('REFINING',model,flush=True)
    CURRENT,ROOT=col,root
    # Remove the existing model's broad candy-like chamfers; leave only shallow panel radii.
    for ob in list(col.objects):
        if ob.type != 'MESH': continue
        for mod in ob.modifiers:
            if mod.type=='BEVEL':
                mod.width *= .57
                mod.segments = 3
        if ob.name.startswith('Medical cross'):
            ob.data.materials.clear();ob.data.materials.append(M['Safety teal'])
    if model=='medical':
        ground=[(-1.82,.91,.39,.27),(1.57,.91,.39,.27)]
        cut_arch(col.objects['Medical module'],-1.82,.465,.40)
        cut_arch(col.objects['Rounded cab'],1.57,.445,.38)
        for s in (-1,1):
            for x in (-2.57,-2.02,-.62,.38):
                box('Recessed service door parting line',(x,s*1.088,1.59),(.014,.013,1.16),'Primer',.003)
            box('Running step',(.84,s*1.02,.61),(.75,.19,.11),'Chassis')
            louvers(-2.37,s*1.124,1.31,.35,4)
            label('Paramedic door marking','EMS',(-1.21,s*1.142,1.84),.25,'Safety teal',s)
            label('Rear ambulance dispatch number','UNIT 217',(-2.15,s*1.12,1.32),.135,'Chassis',s)
            box('Handle recess',(.98,s*.973,1.37),(.27,.024,.079),'Rubber seal',.014)
            box('Cab door handle',(.99,s*.991,1.37),(.18,.022,.037),'Hub',.011)
        for y in (-.44,.44):
            line_segment('Wiper arm',(2.364,y,1.559),(2.20,y+.26,1.76),.026,'Rubber seal')
            line_segment('Wiper blade',(2.20,y-.08,1.767),(2.20,y+.25,1.767),.028,'Window trim')
        badge_plate(2.948,.68,'MF 217')
    elif model=='patrol':
        ground=[(-1.49,.79,.326,.24),(1.43,.79,.326,.24)]
        for x in (-1.49,1.43):cut_arch(col.objects['Body sill'],x,.392,.32)
        for s in (-1,1):
            for x in (-1.045,-.15,.795):
                box('Stamped door shut line',(x,s*.948,.83),(.018,.019,.34),'Rubber seal',.004)
            box('Lower rocker trim',(-.1,s*.935,.495),(1.80,.028,.055),'Window trim',.008)
            label('Vehicle unit number','CITY PATROL',(-.18,s*.962,.74),.145,'Navy',s)
            label('Rear quarter unit number','42',(-1.91,s*.916,.84),.13,'Sign white',s)
        for y in (-.40,.40):
            line_segment('Wiper arm',(1.399,y,1.073),(1.201,y+.20,1.257),.020,'Rubber seal')
            line_segment('Wiper blade',(1.203,y-.08,1.260),(1.203,y+.25,1.260),.023,'Window trim')
        badge_plate(2.58,.58,'CF 042')
        for h in (.77,.82,.87,.92):
            box('Inset grille rib',(2.492,0,h),(.018,.66,.017),'Rotor',.004)
    else:
        ground=[(-2.36,1.08,.52,.33),(-1.33,1.08,.52,.33),(2.11,1.08,.52,.33)]
        cut_arch(col.objects['Cab'],2.11,.603,.50)
        for s in (-1,1):
            box('Stamped front door seam',(2.97,s*1.156,1.78),(.019,.018,.69),'Window trim',.005)
            box('Door hardware',(2.76,s*1.172,1.91),(.22,.04,.073),'Chassis',.012)
            box('Back loader guard',(-3.73,s*1.08,1.15),(.40,.13,.71),'Window trim',.038)
            line_segment('Loading ram',(-3.76,s*.98,1.29),(-3.33,s*.98,2.24),.11,'Rotor')
            line_segment('Hydraulic line',(-3.67,s*.95,1.45),(-3.22,s*.95,2.28),.049,'Hose rubber')
            label('Municipal department sign','SANITATION',(-1.43,s*1.228,1.51),.19,'Primer',s)
        badge_plate(4.015,.87,'PW 631')
        for y in (-.44,.44):
            line_segment('Wiper blade',(3.855,y-.25,2.37),(3.855,y+.22,2.40),.035,'Window trim')
    for x,y,r,w in ground:
        for s in (-1,1):axle_details(x,y*s,r,w)
    for sign in (-1,1):
        box('Front marker lamp bezel',(max(o.location.x for o in col.objects)+.008,sign*.61,.98),(.025,.07,.057),'Amber',.009)
    # Leave model-root transform neutral for editable mesh export.
    globals().setdefault('models',[]).append(assets)

ROOT=None
CURRENT=bpy.data.collections.new('04 Review stage (not exported)');scene.collection.children.link(CURRENT)
box('Municipal depot apron',(0,0,-.14),(120,110,.26),'Road grain',.055)
for i in range(-14,15):
    for y in (-2.11,2.3):
        box('Painted parking dash',(i*2.35,y,.003),(1.02,.092,.012),'Letters',.002)
box('Loading depot sidewalk',(-10.2,0,.045),(2.8,42,.14),'Concrete',.015)
for k in range(-21,21):
    box('Precast curb block',(-8.77,k*.91,.12),(.28,.8,.25),'Concrete',.025)
box('Warehouse brushed concrete shell',(-15,0,3.3),(8.1,74,6.6),'Wall panel',.035)
for k in range(-8,9):
    y=k*4.1
    box('Loading door steel frame',(-10.92,y,1.72),(.18,3.0,3.42),'Chassis',.028)
    box('Dove gray rolling door',(-10.805,y,1.77),(.08,2.73,3.14),'Wall panel',.04)
    for j in range(14):
        box('Roller shutter panel',(-10.754,y,.32+j*.211),(.026,2.65,.021),'Mortar',.004)
    box('Clerestory glazing',(-10.91,y,4.55),(.18,2.6,.65),'Tinted window',.02)
    for j in (-1,0,1):box('Window mullion',(-10.81,y+j*.71,4.55),(.11,.05,.65),'Chassis',.006)
    for j in (-1,1):
        cyl('Safety bollard',(-9.75,y+j*1.59,.59),.097,1.18,'Warm yellow',0,16,.019)

def lights(name,place,energy,size,tint):
    data=bpy.data.lights.new(name,'AREA');data.energy=energy;data.shape='DISK';data.size=size;data.color=tint
    o=bpy.data.objects.new(name,data);CURRENT.objects.link(o);o.location=place
    o.rotation_euler=(-o.location).to_track_quat('-Z','Y').to_euler()
    return o

def camera(name,position,target,lens):
    obj=bpy.data.objects.new(name,bpy.data.cameras.new(name));CURRENT.objects.link(obj)
    obj.location=position;obj.data.lens=lens
    obj.rotation_euler=(Vector(target)-obj.location).to_track_quat('-Z','Y').to_euler()
    return obj

data=bpy.data.lights.new('Sun','SUN');data.energy=2.3;data.angle=radians(5.4);data.color=(1,.91,.78)
sun=bpy.data.objects.new('Low pale afternoon sun',data);CURRENT.objects.link(sun)
sun.rotation_euler=Vector((-1,.76,-.76)).to_track_quat('-Z','Y').to_euler()
lights('Skylight',(-1,-5,14),1600,16,(.75,.85,1))
world=bpy.data.worlds.new('Pale overcast with afternoon sun');world.use_nodes=True
bg=world.node_tree.nodes.get('Background'); bg.inputs['Color'].default_value=(.48,.61,.76,1)
bg.inputs['Strength'].default_value=.62;scene.world=world
wn=world.node_tree.nodes;wl=world.node_tree.links
v=wn.new('ShaderNodeTexCoord'); sep=wn.new('ShaderNodeSeparateXYZ'); wl.new(v.outputs['Generated'],sep.inputs['Vector'])
# A broad reflected sky band rather than a uniform, plastic-looking reflection.
wl.remove(sep.inputs['Vector'].links[0]);wl.new(v.outputs['Normal'],sep.inputs['Vector'])
ramp=wn.new('ShaderNodeValToRGB');ramp.color_ramp.elements[0].position=.01;ramp.color_ramp.elements[0].color=(.27,.34,.41,1)
ramp.color_ramp.elements[1].position=.62;ramp.color_ramp.elements[1].color=(.64,.74,.86,1)
wl.new(sep.outputs['Z'],ramp.inputs['Fac']);wl.new(ramp.outputs['Color'],bg.inputs['Color'])

hero=camera('A | Depot lineup, 50mm',(19.2,-18.7,7.2),(.0,.6,1.35),46)
alt=camera('B | Ground-level angle, 46mm',(18.2,-16.9,2.74),(.45,.3,1.27),44)
scene.camera=hero
scene.render.engine='CYCLES';scene.cycles.samples=72;scene.cycles.use_denoising=False
scene.render.resolution_x=1600;scene.render.resolution_y=1000;scene.render.resolution_percentage=100
scene.view_settings.view_transform='AgX'
scene.render.image_settings.file_format='PNG'
scene.render.filepath='//Civic_Foundry_Fleet_Field_Realism.png'
scene.render.threads_mode='FIXED';scene.render.threads=8
print('EXPORTING',flush=True)
stats={}
for col, root in models:
    bpy.ops.object.select_all(action='DESELECT')
    for obj in col.objects: obj.select_set(True)
    bpy.context.view_layer.objects.active=root
    filename=col.name[3:].lower().replace(' ','_')+'.glb'
    bpy.ops.export_scene.gltf(filepath=str(OUT/filename),export_format='GLB',use_selection=True,export_apply=True,export_yup=True)
    dg=bpy.context.evaluated_depsgraph_get()
    tris=0
    for obj in col.objects:
        if obj.type != 'MESH': continue
        v=obj.evaluated_get(dg); mesh=v.to_mesh();mesh.calc_loop_triangles();tris+=len(mesh.loop_triangles);v.to_mesh_clear()
    stats[filename]={'objects':len(col.objects)-1,'triangles':tris}
for (_,root),(x,y) in zip(models,((1.6,-6.50),(.4,.3),(-.35,6.60))): root.location.x=x;root.location.y=y
bpy.ops.object.select_all(action='DESELECT')
for _,root in models: root.select_set(True)
bpy.context.view_layer.objects.active=models[0][1]
for screen in bpy.data.screens:
    for area in screen.areas:
        if area.type == 'VIEW_3D':
            area.spaces.active.region_3d.view_perspective='CAMERA'
scene['Civic Foundry']='Source candidates. Original unbranded meshes. Export vehicle collections only at local origin.'
scene['Asset scale']='Meters; vehicle fronts point along +X; pivots at road level. Stage spacing is not part of any GLB.'
bpy.context.preferences.filepaths.save_version=0
bpy.ops.wm.save_as_mainfile(filepath=str(OUT/'Civic_Foundry_Fleet_Field_Realism.blend'),compress=True)
(OUT/'fleet_stats.json').write_text(json.dumps(stats,indent=2)+'\n')
if os.environ.get('CF_BUILD_ONLY') != '1':
    bpy.ops.render.render(write_still=True)
