"""Build the original Lantern Whale. Python standard library, no editor or remote assets.
Authoring axes are SpecForge world axes: +Y nose, +Z up, +X starboard.
"""
from collections import defaultdict
from math import sin, cos, pi, tau, sqrt, exp
from pathlib import Path
import argparse
import json
import struct
import zlib

NIGHT, TIDE, PEARL, GOLD, LIGHT, INK, IRIS = range(7)
MATERIALS = [("Starfield", "395593"), ("Foam", "129FA9"), ("Porcelain", "F5EAD8"),
             ("Filigree", "EABE6F"), ("Lantern", "72FFFF"), ("Pupil", "101832"), ("Amber", "FFAB45")]
# Rest positions are absolute, converted to local translations and inverse binds on export.
BONES = [("Spine", -1, (0.,0.,0.)), ("Back", 0, (0.,-.9,.02)), ("Peduncle", 1, (0.,-3.2,.04)),
         ("Fluke", 2, (0.,-5.65,.34)), ("Left", 0, (-1.5,1.8,-.43)), ("LeftTip", 4, (-3.5,.24,-1.1)),
         ("Right", 0, (1.5,1.8,-.43)), ("RightTip", 6, (3.5,.24,-1.1))]
# Y, half-width, half-height, Z center. The forehead is blunt and the tail stock tapers.
BODY = [(-6.20,.11,.09,.43),(-5.98,.33,.14,.42),(-5.4,.39,.25,.28),
        (-4.55,.48,.40,.17),(-3.35,.7,.62,.09),(-2.,1.09,.96,.02),
        (-.6,1.54,1.31,.04),(.7,1.86,1.49,.09),(2.,2.03,1.57,.12),
        (3.25,2.05,1.51,.1),(4.3,1.91,1.37,.05),(5.15,1.59,1.11,.03),
        (5.72,1.14,.83,.03),(6.08,.68,.53,.04),(6.27,.27,.21,.05),(6.32,.04,.03,.05)]
parts = defaultdict(list)


def add(a,b):
    return tuple(i+j for i,j in zip(a,b))


def sub(a,b):
    return tuple(i-j for i,j in zip(a,b))


def scale(a,t):
    return tuple(i*t for i in a)


def dot(a,b):
    return sum(i*j for i,j in zip(a,b))


def cross(a,b):
    return (a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0])


def unit(v):
    return scale(v,1/sqrt(max(1.e-28,dot(v,v))))


def gltf(v):
    return (v[0],v[2],-v[1])


def smooth(x):
    x=min(1.,max(0.,x))
    return x*x*(3.-2.*x)


def rest(j):
    return ((j,1.),)


def blend(a,b,t):
    t=smooth(t)
    return tuple((j,w) for j,w in ((a,1.-t),(b,t)) if w>0.)


def spine(p):
    y=-p[1]
    if y<2.35:
        return blend(0,1,(y-.02)/2.33)
    if y<4.48:
        return blend(1,2,(y-2.35)/2.13)
    return blend(2,3,(y-4.48)/1.48)


def cubic(rows,t):
    t=min(len(rows)-1.,max(0.,t))
    i=min(len(rows)-2,int(t))
    u=t-i
    a,b,c,d=rows[max(0,i-1)],rows[i],rows[i+1],rows[min(len(rows)-1,i+2)]
    return tuple(y+.5*u*((z-x)+u*((2*x-5*y+4*z-w)+u*(3*(y-z)-x+w))) for x,y,z,w in zip(a,b,c,d))


def polygon(slot,verts):
    a,b,c=(v[0] for v in verts[:3])
    n=cross(sub(b,a),sub(c,a))
    if dot(n,n)<1.e-18:
        return
    if dot(n,verts[0][1])<0:
        verts=list(reversed(verts))
    parts[slot].append(verts)


def surface(rows,cols,point,normal,texture,weights,material):
    grid=[]
    for i in range(rows+1):
        u=i/rows
        row=[]
        for j in range(cols+1):
            v=j/cols
            p=point(u,v)
            row.append((p,unit(normal(u,v)),texture(u,v),weights(p)))
        grid.append(row)
    for i in range(rows):
        for j in range(cols):
            polygon(material((i+.5)/rows,(j+.5)/cols),[grid[i][j],grid[i+1][j],grid[i+1][j+1],grid[i][j+1]])


def uv(u,v):
    return (u,v)


def body_at(t,a,raise_by=0.):
    y,w,h,z=cubic(BODY,t)
    # Wide, slightly flatter jaw and fuller brow.
    return ((w+raise_by)*cos(a),y,z+(h+raise_by)*sin(a)*(1. if sin(a)>0 else .84))


def normal_at(t,a):
    d=.0001
    return unit(cross(sub(body_at(t+d,a),body_at(t-d,a)),sub(body_at(t,a+d),body_at(t,a-d))))


def body():
    def mat(u,v):
        s=sin(v*tau)
        if s<-.47:return PEARL
        if s<-.31:return TIDE
        return NIGHT
    last=len(BODY)-1
    surface(last*5,56,lambda u,v:body_at(u*last,v*tau),
            lambda u,v:normal_at(u*last,v*tau),lambda u,v:(u,1-v),spine,mat)
    # Close the two tiny terminal caps without a UV pole.
    for t,sign in [(0,-1),(last,1)]:
        y,_,_,z=BODY[t]
        for j in range(56):
            points=[(0,y,z),body_at(t,tau*j/56),body_at(t,tau*(j+1)/56)]
            polygon(NIGHT,[(p,(0,sign,0),(0,0),spine(p)) for p in points])


def tube(points,radius,slot,weights=spine,n=6):
    rings=[]
    prev=None
    for i,p in enumerate(points):
        axis=unit(sub(points[min(i+1,len(points)-1)],points[max(0,i-1)]))
        guide=prev or ((0.,0.,1.) if abs(axis[2])<.92 else (0.,1.,0.))
        x=unit(sub(guide,scale(axis,dot(axis,guide))))
        prev=x
        y=unit(cross(axis,x))
        ring=[]
        for j in range(n+1):
            u=i/(len(points)-1)
            normal=add(scale(x,cos(tau*j/n)),scale(y,sin(tau*j/n)))
            r=radius(u) if callable(radius) else radius
            at=add(p,scale(normal,r))
            ring.append((at,normal,(u,j/n),weights(at)))
        rings.append(ring)
    for a,b in zip(rings,rings[1:]):
        for j in range(n):
            polygon(slot,[a[j],b[j],b[j+1],a[j+1]])


def bead(center,size,slot,weights=spine,n=12,k=6):
    def vector(u,v):
        a=pi*(u-.5)
        return (cos(a)*cos(tau*v),cos(a)*sin(tau*v),sin(a))
    def point(u,v):
        return add(center,tuple(a*b for a,b in zip(vector(u,v),size)))
    def normal(u,v):
        return tuple(a/b for a,b in zip(vector(u,v),size))
    # Use triangles at the poles to avoid degenerate indices.
    grid=[]
    for i in range(k+1):
        row=[]
        for j in range(n+1):
            u,v=i/k,j/n
            p=point(u,v)
            row.append((p,unit(normal(u,v)),(u,v),weights(p)))
        grid.append(row)
    for i in range(k):
        for j in range(n):
            a,b,c,d=grid[i][j],grid[i+1][j],grid[i+1][j+1],grid[i][j+1]
            polygon(slot,[a,b,c] if i==0 else [a,b,d] if i==k-1 else [a,b,c,d])


def fins():
    # X reach, center Y, chord, center Z, foil thickness. Curved leading edges,
    # narrower swept tips, white underwing and brass caps.
    blade=[(1.37,1.96,.67,-.43,.20),(1.95,1.62,.9,-.63,.29),
           (2.57,1.22,.84,-.89,.235),(3.3,.55,.69,-1.04,.18),
           (4.04,-.27,.51,-1.07,.132),(4.71,-1.19,.29,-.93,.085),
           (5.12,-1.92,.115,-.65,.045),(5.25,-2.25,.017,-.47,.012)]
    fluke=[(.02,-6.42,.43,.41,.17),(.52,-6.44,.76,.41,.21),
           (1.22,-6.58,.99,.39,.22),(1.96,-6.79,.83,.38,.15),
           (2.66,-7.13,.55,.45,.1),(3.23,-7.64,.25,.62,.065),
           (3.58,-8.1,.012,.88,.01)]
    for side in (-1,1):
        for is_tail,profile in [(False,blade),(True,fluke)]:
            def point(u,v):
                x,y,chord,z,thickness=cubic(profile,u*(len(profile)-1))
                return (side*x,y+chord*cos(v*tau),z+thickness*sin(v*tau))
            def norm(u,v):
                d=.0001
                return scale(cross(sub(point(u+d,v),point(u-d,v)),sub(point(u,v+d),point(u,v-d))),-side)
            def weights(p):
                if is_tail:return rest(3)
                j=4 if side<0 else 6
                if abs(p[0])<2.:return blend(0,j,(abs(p[0])-1.37)/.63)
                return blend(j,j+1,(abs(p[0])-2.7)/1.9)
            def mat(u,v):
                if u>.91:return LIGHT
                if u>.845 or min(v,1.-v)<.045:return GOLD
                if sin(v*tau)<-.08:return PEARL
                return TIDE if .18<v<.44 else NIGHT
            surface(32,24,point,norm,uv,weights,mat)
            for k in range(3):
                line=[point(.17+.7*i/24,.14+k*.053+.043*sin(pi*i/24)) for i in range(25)]
                tube(line,lambda t:.009+.012*sin(t*pi),LIGHT if k==1 else GOLD,weights,5)
    # Low hooked dorsal fin, displaced along the back with the spine.
    profile=[(.04,-1.32,.81,.85,.17),(.04,-1.54,.61,1.18,.135),
             (.04,-1.85,.34,1.54,.08),(.04,-2.21,.145,1.87,.05),(.04,-2.5,.018,2.02,.012)]
    def dorsal(u,v):
        _,y,chord,z,r=cubic(profile,u*(len(profile)-1))
        return (r*sin(tau*v),y+chord*cos(tau*v),z)
    def norm(u,v):
        d=.0001
        return cross(sub(dorsal(u+d,v),dorsal(u-d,v)),sub(dorsal(u,v+d),dorsal(u,v-d)))
    surface(18,16,dorsal,norm,uv,spine,lambda u,v:GOLD if u>.8 else TIDE)


def decoration():
    # Ventral pleats, lower jaw and an arc of gilding around the blowhole.
    for j in range(-5,6):
        line=[]
        for i in range(42):
            u=i/41
            a=-pi*.5+j*.125*(1.-u*.36)
            line.append(body_at(6.1+u*7.95,a,.008))
        tube(line,lambda t:.006+.012*sin(pi*t),GOLD if abs(j)==5 else TIDE,spine,5)
    for side in (-1,1):
        def at(t,a,h=.025):
            x,y,z=body_at(t,a,h)
            return (side*x,y,z)
        mouth=[at(9.1+5.88*i/48,-.325+.265*(i/48)**2,.022) for i in range(49)]
        tube(mouth,lambda t:.018+.023*sin(pi*t),INK,spine,8)
        tube([add(p,(0,0,-.055)) for p in mouth],.013,GOLD,spine,6)
        eye=at(9.7,-.082,.016)
        # Dark outline, amber iris and two cool glints.
        for dx,dy,dz,ry,rz,d,slot in [(0,0,0,.34,.256,.12,GOLD),(.043,.018,0,.294,.215,.14,INK),
                (.104,.068,0,.207,.173,.117,IRIS),(.166,.092,.008,.122,.134,.089,INK),
                (.235,.135,.072,.055,.059,.038,LIGHT),(.242,.042,-.035,.018,.023,.021,PEARL)]:
            bead(add(eye,(dx*side,dy,dz)),(d,ry,rz),slot,n=18,k=10)
        brow=[at(9.22+1.27*i/20,.113+.05*sin(pi*i/20),.038) for i in range(21)]
        tube(brow,lambda t:.008+.026*sin(t*pi),GOLD)
        # A hand-placed stellar map runs from the tail stock to the brow.
        route=[(2.7,.13),(3.8,.56),(4.63,.22),(5.6,.68),(6.42,.37),
               (7.05,.54),(7.76,.28),(8.32,.58),(8.8,.34),(9.41,.61),(10.26,.46),(11.24,.59)]
        for (t,a),(t1,a1) in zip(route,route[1:]):
            tube([at(t+(t1-t)*i/10,a+(a1-a)*i/10,.027) for i in range(11)],.013,GOLD,spine,5)
        for j,(t,a) in enumerate(route):
            radius=.081 if j%3==0 else .048
            p=at(t,a,.047)
            bead(p,(radius,)*3,LIGHT,n=8,k=4)
            if j%3==0:
                tube([at(t,a-.17,.04),p,at(t,a+.17,.04)],.017,LIGHT,spine,5)
                tube([at(t-.17,a,.04),p,at(t+.17,a,.04)],.017,LIGHT,spine,5)
        for j in range(26):
            k=j/25
            t=4.75+k*6.62
            p=at(t,-.155+.048*sin(k*tau*2.),.027)
            r=.025+.018*(.5+.5*sin(k*tau*3.5))
            bead(p,(r,r*1.47,r),LIGHT,n=6,k=4)
    # Engraved meridians over the back and a raised brass compass rose.
    for t in [5.16,5.33,8.04,8.23]:
        tube([body_at(t,-.33+(pi+.66)*j/60,.025) for j in range(61)],.026,GOLD)
    for r in [.57,.69]:
        tube([body_at(9.38+r*cos(tau*i/48),pi*.5+.59*r*sin(tau*i/48),.039)
              for i in range(49)],.028,GOLD)
    for j in range(8):
        a=tau*j/8
        radius=.95 if j%2==0 else .49
        line=[body_at(9.38+radius*cos(a)*i/12,pi*.5+.59*radius*sin(a)*i/12,.058) for i in range(13)]
        tube(line,lambda t:.086*(1.-t)+.008,LIGHT if j%2==0 else GOLD)
    bead(body_at(9.38,pi*.5,.068),(.23,.23,.15),IRIS,n=20,k=8)


def sky_tile():
    """Procedural indigo-to-turquoise whorls with sparse white pinpricks."""
    size=256
    rows=bytearray()
    for y in range(size):
        rows.append(0)
        for x in range(size):
            u,v=x/size,y/size
            wave=sin(tau*(3*u+2*v)+1.45*sin(tau*(2*v-u)))+.53*cos(tau*5*v+3*sin(tau*3*u))
            line=(v+.085*sin(tau*2*u)+.032*sin(tau*5*u+.6))%0.125
            value=(x*3163+y*271+869)**2%104729
            star=200 if value<153 else 0
            spec=47*exp(-((line-.0625)/.004)**2)
            mix=wave*24+spec+star
            rows.extend(max(0,min(255,int(c))) for c in (31+mix*.79,64+mix*1.23,137+mix*1.02))
    def chunk(tag,data):
        return struct.pack(">I",len(data))+tag+data+struct.pack(">I",zlib.crc32(tag+data))
    return (b"\x89PNG\r\n\x1a\n"+chunk(b"IHDR",struct.pack(">2I5B",size,size,8,2,0,0,0))+
            chunk(b"IDAT",zlib.compress(rows,9))+chunk(b"IEND",b""))


def export():
    data=bytearray()
    accessors,views,primitives=[],[],[]
    def view(content,target=None):
        data.extend(b"\0"*(-len(data)%4))
        fields=dict(buffer=0,byteOffset=len(data),byteLength=len(content))
        if target:
            fields["target"]=target
        views.append(fields)
        data.extend(content)
        return len(views)-1

    def attribute(rows,kind,ty=5126,position=False):
        fmt="<"+{5121:"B",5123:"H",5126:"f"}[ty]*len(rows[0])
        binary=b"".join(struct.pack(fmt,*row) for row in rows)
        target=None if kind=="MAT4" else 34963 if kind=="SCALAR" else 34962
        entry=dict(bufferView=view(binary,target),count=len(rows),type=kind,componentType=ty)
        if position:
            entry.update(min=list(map(min,zip(*rows))),max=list(map(max,zip(*rows))))
        accessors.append(entry)
        return len(accessors)-1

    for slot in range(len(MATERIALS)):
        vertices={}
        faces=[]
        for polygon in parts[slot]:
            ids=[vertices.setdefault(v,len(vertices)) for v in polygon]
            for i in range(1,len(ids)-1):
                faces.extend([(ids[0],),(ids[i],),(ids[i+1],)])
        assert 0<len(vertices)<=65535
        points,normals,uvs,weights=zip(*vertices.keys())
        joints=[tuple(i for i,_ in w)+(0,)*(4-len(w)) for w in weights]
        mixes=[tuple(v for _,v in w)+(0.,)*(4-len(w)) for w in weights]
        assert all(abs(sum(row)-1.)<1.e-7 for row in mixes)
        assert all(abs(dot(n,n)-1.)<1.e-5 for n in normals)
        attrs=dict(POSITION=attribute(list(map(gltf,points)),"VEC3",position=True),
                   NORMAL=attribute(list(map(gltf,normals)),"VEC3"),TEXCOORD_0=attribute(uvs,"VEC2"),
                   JOINTS_0=attribute(joints,"VEC4",5121),WEIGHTS_0=attribute(mixes,"VEC4"))
        primitives.append(dict(material=slot,attributes=attrs,indices=attribute(faces,"SCALAR",5123)))
    nodes=[dict(name="LanternWhale",mesh=0,skin=0)]
    inverse=[]
    for i,(name,parent,p) in enumerate(BONES):
        local=p if parent<0 else sub(p,BONES[parent][2])
        node=dict(name=name,translation=gltf(local))
        children=[j+1 for j,(_,k,_) in enumerate(BONES) if k==i]
        if children:
            node["children"]=children
        nodes.append(node)
        inverse.append((1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,1.,0.,*gltf(scale(p,-1.)),1.))
    ibm=attribute(inverse,"MAT4")
    texture=view(sky_tile())
    materials=[]
    for i,(name,color) in enumerate(MATERIALS):
        data_mat=dict(baseColorFactor=[v/255 for v in bytes.fromhex(color)]+[1.],
                      metallicFactor=.75 if i==GOLD else .1,roughnessFactor=.36)
        if i==NIGHT:
            data_mat.update(baseColorTexture=dict(index=0),baseColorFactor=[1.,1.,1.,1.])
        mat=dict(name=name,pbrMetallicRoughness=data_mat)
        if i==LIGHT:
            mat["emissiveFactor"]=[.35,.95,1.]
        materials.append(mat)
    doc=dict(asset=dict(version="2.0",generator="SpecForge · Lantern Whale"),
             scene=0,scenes=[dict(nodes=[0,1])],nodes=nodes,
             skins=[dict(joints=list(range(1,len(nodes))),skeleton=1,inverseBindMatrices=ibm)],
             meshes=[dict(name="LanternWhale",primitives=primitives)],materials=materials,
             buffers=[dict(byteLength=len(data))],accessors=accessors,bufferViews=views,
             textures=[dict(source=0)],images=[dict(bufferView=texture,mimeType="image/png")])
    header=json.dumps(doc,allow_nan=False,separators=(",",":")).encode("ascii")
    header+=b" "*(-len(header)%4)
    data.extend(b"\0"*(-len(data)%4))
    return (struct.pack("<4sIII4s",b"glTF",2,28+len(data)+len(header),len(header),b"JSON")+
            header+struct.pack("<I4s",len(data),b"BIN\0")+data)


def generate():
    parts.clear()
    body()
    fins()
    decoration()
    return export()


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output",type=Path,nargs="?",
                        default=Path(__file__).resolve().parents[1]/"examples/assets/starwhale.glb")
    out=parser.parse_args().output
    data=generate()
    out.write_bytes(data)
    print(json.dumps(dict(ok=True,bytes=len(data),bones=len(BONES),slots=len(MATERIALS))))
