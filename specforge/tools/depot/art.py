"""Original, reproducible surface maps and painted signs for the local depot scene."""
from pathlib import Path
import sys
import numpy as np
from PIL import Image, ImageDraw, ImageFont
out=Path(sys.argv[1])
out.mkdir(exist_ok=True)
rng=np.random.default_rng(6507)
y,x=np.mgrid[:512,:512]
def cloud(n):
    field=rng.uniform(-1,1,(n,n))
    # Periodic bilinear noise keeps the asphalt and sheet metal seamless.
    ix=x*n/512;iy=y*n/512;u=ix%1;v=iy%1
    a=ix.astype(int);b=iy.astype(int)
    return sum(field[(b+j)%n,(a+i)%n]*(u if i else 1-u)*(v if j else 1-v) for i in range(2) for j in range(2))
def save(name,a):
    a=np.array(a)
    if a.ndim==2:a=np.repeat(a[:,:,None],3,axis=2)
    im=Image.fromarray(np.clip(a,0,255).astype('uint8')).convert('RGBA')
    (out/(name+'.rgba')).write_bytes(im.tobytes())
    im.thumbnail((256,256));im.save(out/(name+'.png'))
grain=rng.normal(0,1,(512,512))
base=188+grain*17+cloud(124)*13+cloud(28)*15+cloud(7)*17+cloud(4)*17
edge=np.minimum.reduce([x,y,511-x,511-y])
base+=np.select([edge<1,edge<2,edge<4],[-85,-40,16],0)
base-=np.maximum(0,cloud(9)+cloud(36)*.23-.56)*105
save('aggregate',base)
u=x%32
ribs=202+np.interp(u,[0,2,4,6,8,24,26,28,30,31],[0,4,37,33,6,6,-44,-47,-13,0])
ribs+=cloud(16)*7+grain*4+rng.uniform(-6,6,(1,512))
ribs-=np.maximum(0,cloud(6)+.6*cloud(38)-.52)*48
save('siding',ribs)
# Hand-laid marks on a 512 square sign sheet. UV boxes are shared by depot.rs.
im=Image.new('RGB',(512,512),'#0d292e');d=ImageDraw.Draw(im)
teal='#12363b';white='#fceacb';orange='#ec5427';yellow='#ffc455'
def label(box,text,ink,italic=False):
    x0,y0,x1,y1=box
    font=ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf',120)
    sz=font.getbbox(text)
    mask=Image.new('L',(sz[2]-sz[0]+6,sz[3]-sz[1]+6))
    ImageDraw.Draw(mask).text((3-sz[0],3-sz[1]),text,fill=255,font=font)
    if italic:mask=mask.transform((mask.width+22,mask.height),Image.Transform.AFFINE,(1,.2,-20,0,1,0),Image.Resampling.BICUBIC)
    im.paste(ink,box,mask.resize((x1-x0,y1-y0),Image.Resampling.LANCZOS))
d.rectangle((0,0,511,124),fill=teal)
d.rectangle((6,6,505,118),outline=white,width=2)
for k,c in [(0,orange),(26,yellow),(52,white)]:
 d.polygon([(15+k,92),(51+k,26),(73+k,26),(37+k,92)],fill=c)
label((142,17,490,80),'RIDGELINE',white,True)
label((148,86,476,109),'M O T O R   W O R K S',yellow)
d.rectangle((0,128,249,383),fill=orange)
d.rectangle((8,136,241,375),outline=white,width=4)
label((27,153,222,190),'S E R V I C E',teal)
label((10,196,231,352),'07',white,True)
d.rectangle((254,128,511,383),fill=white)
d.polygon([(264,298),(347,193),(370,220),(401,171),(502,298)],fill=teal)
d.polygon([(319,246),(347,193),(370,220),(401,171),(447,235),(407,213),(386,251),(353,220)],fill=orange)
label((271,309,493,355),'SUMMIT',teal,True)
d.rectangle((0,387,511,511),fill=yellow)
label((15,409,365,487),'PIT LANE',teal,True)
for i in [376,430]:d.polygon([(i,408),(i+32,408),(i+64,449),(i+32,490),(i,490),(i+31,449)],fill=teal)
save('signs',np.asarray(im).astype(float)+(4*grain+cloud(10)*10)[:,:,None])
