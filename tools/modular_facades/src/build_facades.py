"""Civic Foundry: original, metre-scale facade modules; Blender 4.x.
blender -b -t 2 -P src/build_facades.py -- <pack_directory>
The collection origin is the centre of the lot at street grade. No game writes.
"""
import bpy, math, sys, json, random
from pathlib import Path
from mathutils import Vector
from collections import defaultdict
from bpy_extras.object_utils import world_to_camera_view
OUT=Path(sys.argv[sys.argv.index('--')+1]).resolve()
for name in ('exports','frames','proof'): (OUT/name).mkdir(parents=True,exist_ok=True)
bpy.ops.wm.read_factory_settings(use_empty=True)
s=bpy.context.scene; s.unit_settings.system='METRIC'; s.unit_settings.scale_length=1
s.render.engine='CYCLES'; s.cycles.samples=32; s.cycles.use_denoising=False
s.render.threads_mode='FIXED'; s.render.threads=2; s.render.film_transparent=True
s.render.resolution_x=256; s.render.resolution_y=384; s.render.resolution_percentage=100
s.render.image_settings.file_format='PNG'; s.render.image_settings.color_mode='RGBA'
s.view_settings.view_transform='Standard'
def lin(c):
    c=c/255; return c/12.92 if c<=.04045 else ((c+.055)/1.055)**2.4
pal={
'red brick':'AB7561','umber brick':'927261','buff brick':'C4A383','ochre brick':'B89162','blue gray':'8E9EA4',
'limestone':'D5C8B3','pale cement':'C1BCAE','gravel':'888579','bitumen':'605F59','roof tin':'82928F',
'cream enamel':'E4DBC4','iron':'394746','galvanized':'99A4A1','copper':'A37452','oak':'96714C',
'pine enamel':'476B63','wine enamel':'934E51','slate enamel':'516C7C','ochre enamel':'BE904D',
'dusk glass':'577482','sea glass':'769396','lit glass':'C4B39A','recess':'364248','leaf':'6F8066',
'leaf light':'88915E','mortar':'B7A392','terra cotta':'AA6D50','warning':'D6A54F','asphalt':'555B59'}
mats={}
for k,h in pal.items():
    col=tuple(lin(int(h[j:j+2],16)) for j in (0,2,4))+(1,)
    m=bpy.data.materials.new(k); m.diffuse_color=col; m.use_nodes=True; p=m.node_tree.nodes['Principled BSDF']
    p.inputs['Base Color'].default_value=col
    p.inputs['Roughness'].default_value=.31 if 'glass' in k else (.43 if k in ('galvanized','copper','roof tin') else .75)
    if k in ('galvanized','copper','roof tin','iron'):p.inputs['Metallic'].default_value=.32
    texpath=OUT/'textures'/(k.replace(' ','_')+'.png')
    if texpath.exists():
        tex=m.node_tree.nodes.new('ShaderNodeTexImage');tex.image=bpy.data.images.load(str(texpath));tex.image.pack()
        tex.extension='REPEAT';m.node_tree.links.new(tex.outputs['Color'],p.inputs['Base Color'])
    mats[k]=m
def prism(corners,mat,name):
    vs,fs,ms=geom[name]; start=len(vs); vs.extend(corners); n=len(corners)//2
    fs.extend([[start+i for i in range(n-1,-1,-1)],[start+n+i for i in range(n)]])
    fs.extend([[start+i,start+(i+1)%n,start+n+(i+1)%n,start+n+i] for i in range(n)])
    ms.extend([mat]*(n+2))
def box(x,y,z,w,d,h,mat,group):
    if min(w,d,h)<=0:raise ValueError((group,w,d,h))
    xy=[(x-w/2,y-d/2),(x+w/2,y-d/2),(x+w/2,y+d/2),(x-w/2,y+d/2)]
    prism([(u,v,a) for a in (z-h/2,z+h/2) for u,v in xy],mat,group)
def pipe(x,y,z,r,h,mat,group,n=12):
    xy=[(x+r*math.cos(i*2*math.pi/n),y+r*math.sin(i*2*math.pi/n)) for i in range(n)]
    prism([(u,v,a) for a in (z-h/2,z+h/2) for u,v in xy],mat,group)
def face(side,u,v,z,w,d,h,mat,g):
    if side==0:box(u,-D/2-v,z,w,d,h,mat,g)
    elif side==1:box(W/2+v,u,z,d,w,h,mat,g)
    elif side==2:box(-u,D/2+v,z,w,d,h,mat,g)
    else:box(-W/2-v,-u,z,d,w,h,mat,g)
def beam(a,b,r,mat,g):
    a,b=Vector(a),Vector(b); direct=(b-a).normalized(); n=direct.cross(Vector((0,0,1)))
    if n.length<.01:n=direct.cross(Vector((0,1,0)))
    n.normalize(); k=direct.cross(n)
    prism([tuple(o+r*(n*math.cos(t*math.pi/4)+k*math.sin(t*math.pi/4))) for o in (a,b) for t in range(8)],mat,g)
def loc(side,u,v,z):return ((u,-D/2-v,z),(W/2+v,u,z),(-u,D/2+v,z),(-W/2-v,-u,z))[side]
def window(side,u,bottom,w,h,style,accent,floor,g):
    c=bottom+h/2; face(side,u,.035,c,w+.08,.08,h+.08,'recess',g)
    face(side,u,.094,c,w-.14,.05,h-.14,'sea glass' if (floor+int((u+14)*10))%4 else 'dusk glass',g)
    face(side,u,.13,c+.02,.08,.065,h-.08,accent,g)
    face(side,u,.13,bottom+h*(.68 if style%2 else .47),w-.07,.065,.08,accent,g)
    for dz in (bottom-.015,bottom+h+.06):face(side,u,.13,dz,w+.28,.3,.13,'limestone',g)
    if style==2:
        for sg in (-1,1):
            face(side,u+sg*(w*.5+.21),.09,c,.29,.12,h,'pine enamel',g)
            for k in range(5):face(side,u+sg*(w*.5+.21),.16,bottom+.18+k*h/5,.235,.055,.038,'iron',g)
    if style==1:
        for ix in range(5):face(side,u+(.2*ix-.4)*(w+.12),.175,bottom+h+.18,(w+.1)*.18,.12,.16,'buff brick',g)
def balcony(side,u,z,w,g):
    face(side,u,.46,z,w,.92,.13,'pale cement',g)
    for h in (.28,.72,1):face(side,u,.88,z+h,w,.05,.05,'iron',g)
    for i in range(9):face(side,u+w*(i/8-.5),.88,z+.54,.045,.05,.98,'iron',g)
    for k in (-1,1):
        face(side,u+k*(w/2-.03),.45,z+1,.052,.9,.055,'iron',g)
    face(side,u+.15,.75,z+.3,w*.4,.2,.31,'terra cotta',g)
    face(side,u+.15,.75,z+.49,w*.44,.27,.16,'leaf',g)
def awning(u,w,z,accent,style,g):
    n=7 if style%2 else 5
    # Sloped sheet built from two stepped levels, crisp valance edge.
    for i in range(n):
        x=u+w*((i+.5)/n-.5); col=accent if i%2==0 else 'cream enamel'
        xy=[(x-w/n/2,-D/2-.02),(x+w/n/2,-D/2-.02),(x+w/n/2,-D/2-1.01),(x-w/n/2,-D/2-1.01)]
        # CCW corners around underside looking from above.
        xy=xy[::-1]
        prism([(a,b,z+(.0 if b< -D/2-.5 else .32)+delta) for delta in (0,.055) for a,b in xy],col,g)
        face(0,x,1.01,z-.095,w/n,.055,.19,col,g)
    for k in (-1,1):beam(loc(0,u+k*w*.42,.03,z-.44),loc(0,u+k*w*.42,.92,z),.027,'iron',g)
def cornice(top,style):
    for dz,ext,h,col in ((.02,.12,.20,'limestone'),(.22,.25,.12,'pale cement'),(.39,.18,.17,wall)):
        for side in range(4):
            span=(W if side%2==0 else D); face(side,0,ext/2,top+dz,span+.25,ext+.09,h,col,'06 Cornice & trim')
    if style%3==1:
        for side,span in [(0,W),(1,D)]:
            for j in range(int(span/1.0)):face(side,-span/2+.55+j,.16,top-.16,.22,.30,.26,'limestone','06 Cornice & trim')
def roof(top,kind,style):
    g='08 Roof service';box(0,0,top+.08,W-.08,D-.08,.13,'bitumen',g)
    if kind=='industrial' and style in (0,2,4):
        for j in range(2+(style==4)):
            y=-D*.27+j*D*.21
            for k in range(6):box(-W*.06,y+k*.18,top+.19+k*.095,W*.67,.19,.12,'roof tin',g)
            box(-W*.06,y+.96,top+.38,W*.67,.08,.56,'sea glass',g)
            for a in range(6):box(W*(-.37+.12*a),y+1,top+.38,.06,.08,.56,'iron',g)
    else:
        for k in range(1+(style%2)):
            x=(k-.3)*W*.31; y=D*.13;box(x,y,top+.40,1.85,1.26,.63,'galvanized',g)
            pipe(x,y,top+.76,.40,.09,'iron',g)
            for j in range(6):box(x-.65+j*.25,y-.655,top+.43,.09,.05,.36,'recess',g)
    for j in range(2):
        x=-W*.32+j*.87;y=D*.3
        pipe(x,y,top+.55,.09,.90,'galvanized',g);pipe(x,y,top+1.03,.14,.075,'iron',g)
def make(index,record):
    global geom,W,D,wall
    slug,kind,var,W,D,levels,wall,accent=record
    geom=defaultdict(lambda:[[],[],[]]); rnd=random.Random(928+index)
    H=3.10; ground=3.5 if kind=='retail' else (4.7 if kind=='industrial' else 2.9)
    z0=.28; top=z0+ground+(levels-1)*H
    g='01 Foundations'; box(0,0,.06,W+1.48,D+1.48,.12,'pale cement',g)
    box(0,0,.17,W+.22,D+.22,.22,'limestone',g)
    for j in range(max(2,int(W/2))):
        x=-W/2+j*2+.45
        box(x,-D/2-.43,.122,.024,.57,.008,'gravel',g)
    for j in range(max(2,int(D/2))):
        y=-D/2+j*2+.45
        box(W/2+.43,y,.122,.57,.024,.008,'gravel',g)
    box(W/2+.44,D*.21,.127,.36,.65,.015,'iron',g)
    for k in range(5):box(W/2+.44,D*.21-.23+k*.11,.14,.29,.035,.012,'galvanized',g)
    box(0,0,(top+z0)/2,W,D,top-z0,wall,'02 Facade shell')
    if kind!='industrial':
        for floor in range(1,levels):
            z=z0+ground+(floor-1)*H
            for side in range(4):face(side,0,.04,z,W if side%2==0 else D,.16,.13,'limestone','06 Cornice & trim')
    for side in range(4):
        dim=W if side%2==0 else D; bays=max(2,round(dim/(3.0 if kind=='retail' else 3.35)))
        spacing=dim/bays
        for j in range(bays):
            u=(j+.5)*spacing-dim/2; g='03 '+('Street bays' if side==0 else 'Side bays' if side==1 else 'Rear bays')
            isdoor=side==0 and j==(var%bays if kind!='industrial' else bays-1)
            if kind=='retail' and side in (0,1):
                if isdoor:
                    face(side,u,.10,1.52,1.37,.15,2.62,'recess',g)
                    face(side,u,.21,1.65,1.12,.06,2.23,'dusk glass',g)
                    face(side,u+.39,.27,1.45,.055,.07,.51,'cream enamel',g)
                else:
                    face(side,u,.085,1.77,spacing-.49,.14,2.35,'recess',g)
                    for k in (-1,1):face(side,u+k*(spacing-.70)/4,.18,1.86,(spacing-.84)/2,.06,1.84,'sea glass',g)
                    face(side,u,.22,.72,spacing-.40,.28,.2,'limestone',g)
                face(side,u+spacing/2-.10,.12,1.98,.20,.26,3.36,'limestone',g)
                face(side,u,.11,3.38,spacing-.28,.22,.48,accent,g)
                if side==0 and not isdoor and var not in (3,5):awning(u,spacing-.2,2.85,accent,var,g)
                if side==0 and var in (3,5):face(side,u,.64,3.02,spacing,1.30,.15,'galvanized',g)
            elif kind=='industrial' and side in (0,2):
                if isdoor:
                    face(side,u,.1,1.55,1.34,.15,2.44,accent,g)
                    face(side,u,.20,1.94,.62,.05,.55,'sea glass',g)
                else:
                    doorw=spacing-.48
                    face(side,u,.08,2.13,doorw,.15,3.57,'recess',g)
                    for q in range(12):face(side,u,.18,.48+q*.284,doorw-.15,.085,.236,'roof tin' if q!=8 else 'sea glass',g)
                    for sg in (-1,1):
                        a,b,c=loc(side,u+sg*(doorw/2-.05),.52,.72)
                        pipe(a,b,c,.09,1.25,'warning',g)
            elif isdoor:
                face(side,u,.09,1.62,1.44,.17,2.49,'limestone',g)
                face(side,u,.195,1.57,1.18,.07,2.32,accent,g)
                face(side,u,.24,1.96,.85,.035,.86,'sea glass',g)
                for q in range(3):face(side,u,.19+q*.21,.22-q*.059,1.62,.80,.15,'pale cement',g)
                if var%2:awning(u,1.75,2.72,accent,var,g)
            else:window(side,u,.9,spacing*.53,1.64,var%3,accent,0,g)
            for floor in range(1,levels):
                z=z0+ground+(floor-1)*H
                window(side,u,z+.63,spacing*(.65 if kind=='industrial' else .53),1.75,var%3,accent,floor,'04 Upper-floor bays')
                if kind=='housing' and side in (0,1) and (var+floor+j)%3==0:
                    balcony(side,u,z+.4,spacing*.82,'05 Balcony assemblies')
            if kind=='industrial' and side in (1,3):
                for k in range(5):
                    face(side,u+(k-2)*spacing/5,.06,(top+z0)/2,.05,.07,top-z0,'galvanized','06 Cornice & trim')
    for side in (0,1,2,3):
        span=W if side%2==0 else D
        a,b,c=loc(side,span*.48,.16,top/2)
        pipe(a,b,c,.07,top-.26,'copper','07 Drainage')
        for k in range(1,int(top/2)):pipe(a,b,k*2,.089,.07,'iron','07 Drainage')
    cornice(top,var); roof(top,kind,var)
    if kind=='retail' and var%3==0:
        # blade sign on wrought brackets, interpretable as signage without branding
        x=-W*.35
        beam(loc(0,x,.12,3.92),loc(0,x,1.07,3.92),.048,'iron','09 Sign & canopy')
        face(0,x,.75,3.51,.115,.71,.56,accent,'09 Sign & canopy')
    if (kind=='housing' and var>=3) or (kind=='retail' and var in (1,5)):
        for j in range(3):face(0,0,.06,top+.46+.14*j,W*(.55-.12*j),.29,.17,wall,'06 Cornice & trim')
    if kind=='industrial' and var in (1,3,5):
        x=-W*.37;y=D*.31; pipe(x,y,top+1.37,.32,2.74,'umber brick','08 Roof service')
        for zz in (.57,1.58,2.7):pipe(x,y,top+zz,.37,.13,'galvanized','08 Roof service')
    col=bpy.data.collections.new(f'{index+1:02d} · '+slug.replace('_',' ').title())
    col.use_fake_user=True;col.asset_mark();col.asset_data.description=f"Metre-scale {kind} facade kit; {levels} floors; front = -Y; origin on grade."
    for g,(verts,faces,materials) in sorted(geom.items()):
        mesh=bpy.data.meshes.new(slug+' / '+g); mesh.from_pydata(verts,[],faces);mesh.update()
        assert not mesh.validate(), (slug,g)
        matkeys=list(dict.fromkeys(materials))
        for m in matkeys:mesh.materials.append(mats[m])
        mesh.polygons.foreach_set('material_index',[matkeys.index(m) for m in materials])
        # True-scale planar mesh UVs; glTF keeps the packed seamless tiles.
        uv=mesh.uv_layers.new(name='Metre facade UV')
        for poly in mesh.polygons:
            n=poly.normal; mi=matkeys[poly.material_index]
            tile=(1.35,.9) if 'brick' in mi else ((2.8,1.8) if mi in ('limestone','pale cement') else (2.5,1.25))
            for li in poly.loop_indices:
                v=mesh.vertices[mesh.loops[li].vertex_index].co
                xy=(v.x,v.y) if abs(n.z)>.65 else ((v.y,v.z) if abs(n.x)>.65 else (v.x,v.z))
                uv.data[li].uv=(xy[0]/tile[0],xy[1]/tile[1])
        obj=bpy.data.objects.new(slug+' / '+g,mesh);col.objects.link(obj)
    return col,top
# Deliberately different masses, ground-floor bay counts, fenestration, cornices,
# access, trim and service features. Colour is not the only differentiator.
records=[
('corner_bakery','retail',0,10.8,9.4,1,'buff brick','wine enamel'),
('green_grocer','retail',1,11.4,10.3,2,'red brick','pine enamel'),
('bookseller','retail',2,8.65,11.8,2,'umber brick','ochre enamel'),
('arcade_pharmacy','retail',3,13.65,9.45,2,'limestone','slate enamel'),
('coastal_outfitter','retail',4,10.0,12.6,1,'blue gray','pine enamel'),
('print_exchange','retail',5,12.9,10.35,3,'red brick','wine enamel'),
('tram_stop_flower_shop','retail',6,8.45,8.9,1,'limestone','ochre enamel'),
('ochre_steps','housing',0,11.9,9.4,3,'ochre brick','cream enamel'),
('elm_court','housing',1,10.25,12.7,4,'umber brick','pine enamel'),
('blue_shutter_house','housing',2,9.8,10.25,3,'limestone','slate enamel'),
('market_walkup','housing',3,13.75,10.6,4,'red brick','iron'),
('copper_court','housing',4,10.5,10,5,'buff brick','wine enamel'),
('terrace_flats','housing',5,12.95,9.7,3,'blue gray','cream enamel'),
('station_tenement','housing',6,9.15,13.6,4,'red brick','ochre enamel'),
('machine_shop','industrial',0,14.9,10.1,1,'red brick','slate enamel'),
('cooperage','industrial',1,12.45,13.5,2,'umber brick','pine enamel'),
('rail_storehouse','industrial',2,16.0,11.0,1,'buff brick','iron'),
('brick_foundry','industrial',3,12.6,12.2,2,'red brick','wine enamel'),
('sheet_metal_works','industrial',4,15.4,12.7,1,'blue gray','slate enamel'),
('warehouse_annex','industrial',5,13.5,10.5,2,'limestone','ochre enamel')]
slots={'corner_bakery':['com_low_corner_01',2], 'green_grocer':['com_low_corner_01',6],
       'ochre_steps':['res_mid_walkup_01',2], 'elm_court':['res_mid_walkup_01',6],
       'machine_shop':['ind_low_workshop_01',2], 'cooperage':['ind_low_workshop_01',6]}
def aim(ob,target):ob.rotation_euler=(Vector(target)-ob.location).to_track_quat('-Z','Y').to_euler()
world=bpy.data.worlds.new('Overcast sky');s.world=world;world.use_nodes=True
bg=world.node_tree.nodes['Background'];bg.inputs[0].default_value=(.77,.83,.9,1);bg.inputs[1].default_value=.64
def light(name,pos,energy,size,col):
    l=bpy.data.lights.new(name,'AREA');l.energy=energy;l.shape='DISK';l.size=size;l.color=col
    ob=bpy.data.objects.new(name,l);s.collection.objects.link(ob);ob.location=pos;aim(ob,(0,0,4))
light('Northwest daylight',(-17,-24,35),16000,18,(1,.92,.82))
light('Sky fill',(15,12,24),5200,20,(.84,.90,1))
camdata=bpy.data.cameras.new('Building atlas 2:1 projection');cam=bpy.data.objects.new('Building atlas 2:1 projection',camdata)
s.collection.objects.link(cam);cam.location=(100,-100,math.sqrt(20000/3));aim(cam,(0,0,0));camdata.type='ORTHO';camdata.ortho_scale=56.5;camdata.shift_y=1/3;s.camera=cam
s.view_layers[0].update()
pos=world_to_camera_view(s,cam,Vector((0,0,0)))
anchor=(round(pos.x*128,4),round((1-pos.y)*192,4));assert max(abs(a-b) for a,b in zip(anchor,(64,160)))<.001,anchor
model=bpy.data.objects.new('Current asset',None);s.collection.objects.link(model);model.instance_type='COLLECTION'
manifest={'format':1,'source':'src/build_facades.py','scene':'Facades.blend','units':'metres','anchor':[64,160],
          'size':[128,192],'orientation':'front -Y / east +X; 2:1 orthographic, original Civic Foundry building bake camera',
          'materials':list(pal),'variants':[]}
stage=OUT/'proof'/'supersamples';stage.mkdir(exist_ok=True)
collections=[]
for i,rec in enumerate(records):
    slug,kind,style,width,depth,levels,wall,accent=rec;col,top=make(i,rec);collections.append(col)
    # Selection-only export of actual editable meshes, never camera or light.
    model.instance_collection=None;s.collection.children.link(col)
    bpy.ops.object.select_all(action='DESELECT')
    for ob in col.objects:ob.select_set(True)
    bpy.context.view_layer.objects.active=col.objects[0]
    bpy.ops.export_scene.gltf(filepath=str(OUT/'exports'/f'{slug}.glb'),use_selection=True,export_format='GLB',export_animations=False)
    s.collection.children.unlink(col);model.instance_collection=col
    s.view_layers[0].update()
    s.render.filepath=str(stage/f'{slug}.png');bpy.ops.render.render(write_still=True)
    row=dict(slug=slug,name=slug.replace('_',' ').title(),program=kind,width_m=width,depth_m=depth,levels=levels,height_to_roof_m=round(top,3),
             finish=wall,accent=accent,collection=col.name,modules=len(col.objects),mesh_faces=sum(len(o.data.polygons) for o in col.objects),
             png=f'frames/{slug}.png',glb=f'exports/{slug}.glb')
    if slug in slots:row['candidate_slot']={'family':slots[slug][0],'style':slots[slug][1]}
    manifest['variants'].append(row)
    (OUT/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
    print('BAKED',slug,flush=True)
# Source library can be opened directly as a labelled gallery; individual
# collections are marked as reusable assets and retain true local origins.
bpy.data.objects.remove(model,do_unlink=True)
gallery=bpy.data.collections.new('01 | Street Facade Gallery');s.collection.children.link(gallery)
for i,col in enumerate(collections):
    ob=bpy.data.objects.new(col.name+' [instance]',None);gallery.objects.link(ob);ob.instance_type='COLLECTION';ob.instance_collection=col
    ob.location=((i%5-2)*19,(i//5-1.5)*19,0);ob.empty_display_size=.4
# Preserve exact bake camera as separate camera; gallery camera for the open file.
overview=cam.copy();overview.data=cam.data.copy();overview.name='Gallery overview';s.collection.objects.link(overview);overview.location=(132,-156,156);aim(overview,(0,0,4));overview.data.shift_y=0;overview.data.ortho_scale=124;s.camera=overview
s.render.resolution_x=1100;s.render.resolution_y=780;s.render.filepath='//gallery_overview.png'
for scr in bpy.data.screens:
    for ar in scr.areas:
        if ar.type=='VIEW_3D':
            ar.spaces.active.region_3d.view_perspective='CAMERA'
            ar.spaces.active.shading.color_type='MATERIAL'
bpy.context.preferences.filepaths.save_version=0
bpy.ops.wm.save_as_mainfile(filepath=str(OUT/'Facades.blend'),compress=True)
