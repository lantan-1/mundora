"""Original SpecForge art. Rebuild the skinned tide clock with Python 3 only."""
from collections import defaultdict
from math import tau, cos, sin, sqrt, hypot
from pathlib import Path
from struct import pack
import json
import sys
import zlib

# glTF local coordinates. +Y points up, the clock faces +Z.
BRASS, INK, GLAZE, LUME, PORCELAIN, HEART = range(6)
FRAME, WHEEL, HAND, GEM = range(4)
parts = defaultdict(list)


def point(angle, radius, depth, tangent=0):
    c, s = cos(angle), sin(angle)
    return c*radius - s*tangent, s*radius + c*tangent, depth


def face(slot, joint, vertices, uv=None):
    if uv is None:
        uv = [(0., 0.), (1., 0.), (1., 1.), (0., 1.)]
    a, b, c = vertices[:3]
    u = [i-j for i, j in zip(b, a)]
    v = [i-j for i, j in zip(c, a)]
    n = [u[1]*v[2]-u[2]*v[1], u[2]*v[0]-u[0]*v[2], u[0]*v[1]-u[1]*v[0]]
    length = sqrt(sum(i*i for i in n))
    assert length > 1e-9
    norm = tuple(i/length for i in n)
    parts[slot].append([(p, norm, t, joint) for p,t in zip(vertices,uv)])


def band(slot, joint, inner, outer, depth, width, n=64, start=0., arc=tau, repeats=12):
    """Extruded annulus segment. The UV x-axis follows the circumference."""
    top, bottom = depth+width/2, depth-width/2
    for i in range(n):
        a, b = start + arc*i/n, start + arc*(i+1)/n
        A, B, C, D = point(a, inner, top), point(a, outer, top), point(b, outer, top), point(b, inner, top)
        E, F, G, H = point(a, inner, bottom), point(a, outer, bottom), point(b, outer, bottom), point(b, inner, bottom)
        u, v = i*repeats/n, (i+1)*repeats/n
        face(slot, joint, [A,B,C,D], [(u,1.),(u,0.),(v,0.),(v,1.)])
        face(slot, joint, [E,H,G,F])
        face(slot, joint, [F,G,C,B])
        face(slot, joint, [E,A,D,H])
        if arc < tau and i==0:
            face(slot, joint, [E,F,B,A])
        if arc < tau and i==n-1:
            face(slot, joint, [H,D,C,G])


def facet(slot, joint, angle, outline, depth, relief, thickness=.018):
    """Convex raised jewel or chased metal leaf in local polar coordinates."""
    front = [point(angle,r,depth,w) for r,w in outline]
    back = [point(angle,r,depth-thickness,w) for r,w in outline]
    center = tuple(sum(p[i] for p in front)/len(front) for i in range(3))
    tip = (center[0],center[1],depth+relief)
    for i,p in enumerate(front):
        j = (i+1)%len(front)
        face(slot, joint, [tip,p,front[j]])
        face(slot, joint, [back[i],back[j],front[j],p])
    for i in range(1,len(back)-1):
        face(slot, joint, [back[0],back[i+1],back[i]])


def diamond(slot, joint, angle, lo, hi, wide, depth, relief=.022, offset=0., middle=.5):
    r = lo+(hi-lo)*middle
    facet(slot,joint,angle,[(lo,offset),(r,offset-wide),(hi,offset),(r,offset+wide)],depth,relief)


def jewel(slot, joint, radius, z, height, count=12):
    facet(slot,joint,0,[(cos(tau*i/count)*radius,sin(tau*i/count)*radius) for i in range(count)],
          z,height,.04)


def clock():
    # Dark iron frame with two bands of brass and an inset enamel chapter ring.
    band(INK,FRAME,.778,.966,-.025,.126,96)
    band(BRASS,FRAME,.928,.968,.044,.051,96)
    band(BRASS,FRAME,.769,.803,.049,.062,96)
    band(GLAZE,FRAME,.807,.924,.045,.022,96)
    band(LUME,FRAME,.810,.822,.065,.014,96)
    for i in range(48):
        a = tau*i/48
        if i%4:
            diamond(PORCELAIN,FRAME,a,.831,.904,.012,.066,.006)
        else:
            diamond(BRASS,FRAME,a,.723,1.116 if i%12==0 else 1.027,.08,.094,.035)
            diamond(LUME,FRAME,a,.812,.964,.039,.133,.023)
            for side in [-1,1]:
                diamond(BRASS,FRAME,a+side*.087,.945,1.027,.022,.004,.02)
    # The moving wheel is pierced. Slim curved vanes link a pair of thin rims.
    band(BRASS,WHEEL,.685,.711,.012,.048,80)
    band(INK,WHEEL,.258,.366,.025,.092,64)
    band(BRASS,WHEEL,.344,.371,.081,.032,64)
    for i in range(12):
        a=tau*i/12
        diamond(BRASS,WHEEL,a,.316,.746,.088,.028,.021,middle=.78)
        diamond(PORCELAIN,WHEEL,a,.375,.675,.045,.051,.022,middle=.78)
        facet(GLAZE,WHEEL,a,[(.331,.042),(.634,.111),(.625,.207),(.509,.178)],.018,.028)
        diamond(LUME,WHEEL,a,.278,.344,.022,.089,.018)
    # A spear-shaped minute hand with a stylised crescent counterweight.
    diamond(BRASS,HAND,tau/4,-.524,.825,.099,.145,.042,middle=.67)
    diamond(PORCELAIN,HAND,tau/4,.242,.779,.048,.185,.018,middle=.76)
    diamond(INK,HAND,tau/4,-.533,-.244,.071,.18,.015)
    diamond(HEART,HAND,tau/4,-.489,-.295,.037,.198,.016)
    for side in (-1,1):
        diamond(BRASS,HAND,tau/4+side*.115,.494,.774,.025,.136,.019)
    # Domed gemstone with a four-point glint and a brass setting.
    band(BRASS,FRAME,.191,.253,.159,.081,48)
    band(INK,FRAME,.165,.201,.204,.045,48)
    jewel(HEART,GEM,.176,.221,.104)
    for i in range(4):
        diamond(PORCELAIN,GEM,tau*i/4,.016,.139 if i%2 else .096,.014,.319,.009)
    jewel(PORCELAIN,GEM,.022,.331,.008,8)



def tile():
    """A repeatable pearl-inlay motif, encoded as a native PNG in the GLB."""
    size=128
    rows=bytearray()
    for y in range(size):
        rows.append(0)
        for x in range(size):
            u,v=(x+.5)/size,(y+.5)/size
            r=abs(u-.5)*2+abs(v-.5)*1.64
            line=abs((v+.12*cos(tau*u))%0.25-.125)
            bright=abs(r-.51)<.047 or abs(r-.37)<.02 or r<.112 or v<.05 or v>.95
            value=251 if bright else (179 if line<.03 else 127)+int(23*sin(tau*v))
            rows.extend((value,value,min(255,value+7)))
    def chunk(tag,data):
        return pack(">I",len(data))+tag+data+pack(">I",zlib.crc32(tag+data))
    return (b"\x89PNG\r\n\x1a\n"+chunk(b"IHDR",pack(">2I5B",size,size,8,2,0,0,0))+
            chunk(b"IDAT",zlib.compress(rows,9))+chunk(b"IEND",b""))


def export():
    data, views, accessors, primitives = bytearray(), [], [], []
    def view(chunk, target=None):
        data.extend(b"\0"*(-len(data)%4))
        entry=dict(buffer=0,byteOffset=len(data),byteLength=len(chunk))
        if target:
            entry["target"]=target
        views.append(entry)
        data.extend(chunk)
        return len(views)-1

    def attribute(values, kind, component=5126, bounds=False):
        fmt={5126:"f",5123:"H",5121:"B"}[component]
        binary=b"".join(pack("<"+fmt*len(row),*row) for row in values)
        entry=dict(bufferView=view(binary,34963 if kind=="SCALAR" else 34962),
                   componentType=component,type=kind,count=len(values))
        if bounds:
            entry.update(min=list(map(min,zip(*values))),max=list(map(max,zip(*values))))
        accessors.append(entry)
        return len(accessors)-1

    for slot in range(6):
        vertices={}
        indices=[]
        for polygon in parts[slot]:
            ids=[vertices.setdefault(v,len(vertices)) for v in polygon]
            for i in range(1,len(ids)-1):
                indices.extend([(ids[0],),(ids[i],),(ids[i+1],)])
        points,normals,uv,bones=zip(*vertices.keys())
        attrs=dict(POSITION=attribute(points,"VEC3",bounds=True),
                   NORMAL=attribute(normals,"VEC3"),
                   TEXCOORD_0=attribute(uv,"VEC2"),
                   JOINTS_0=attribute([(i,0,0,0) for i in bones],"VEC4",5121),
                   WEIGHTS_0=attribute([(1.,0.,0.,0.)]*len(points),"VEC4"))
        primitives.append(dict(attributes=attrs,indices=attribute(indices,"SCALAR",5123),material=slot))
    image=view(tile())
    colors=["E9B763","192C4D","179CAF","71F4EE","FFF1CE","F77A45"]
    materials=[]
    for i,name in enumerate(["Frame","Iron","Inlay","Marks","Hands","Lens"]):
        material=dict(baseColorFactor=[v/255. for v in bytes.fromhex(colors[i])]+[1.],
                      metallicFactor=.78 if i==BRASS else .12,roughnessFactor=.37)
        if i==GLAZE:
            material["baseColorTexture"]={"index":0}
        materials.append(dict(name=name,pbrMetallicRoughness=material))
    doc=dict(asset=dict(version="2.0",generator="SpecForge original tidal instrument"),
             scene=0,scenes=[dict(nodes=[0,1])],
             nodes=[dict(name="Tideclock",mesh=0,skin=0),dict(name="Frame",children=[2,3,4]),
                    dict(name="Wheel"),dict(name="Hand"),dict(name="Gem")],
             skins=[dict(joints=[1,2,3,4],skeleton=1)],
             meshes=[dict(name="Clockwork",primitives=primitives)],
             buffers=[dict(byteLength=len(data))],bufferViews=views,accessors=accessors,
             materials=materials,images=[dict(bufferView=image,mimeType="image/png")],
             textures=[dict(source=0)])
    header=json.dumps(doc,separators=(",",":"),allow_nan=False).encode()
    header+=b" "*(-len(header)%4)
    data.extend(b"\0"*(-len(data)%4))
    return (pack("<4sIII4s",b"glTF",2,28+len(header)+len(data),len(header),b"JSON")+
            header+pack("<I4s",len(data),b"BIN\0")+data)


if __name__=="__main__":
    clock()
    target=Path(sys.argv[1]) if len(sys.argv)>1 else Path(__file__).resolve().parents[1]/"examples/assets/tideclock.glb"
    content=export()
    target.write_bytes(content)
    print(f"{target} · {len(content):,} bytes")

