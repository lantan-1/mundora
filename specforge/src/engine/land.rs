//! Seeded terrain, distant ridgelines, foliage and ground cover. Collision samples Scene::height.
use super::{geo::*,math::*,spec::{*,Material as M}};
use std::f32::consts::{PI,TAU};
#[derive(Copy,Clone)]
pub struct Palette{pub low:u32,pub high:u32,pub grass:u32,pub tips:u32,pub stone:u32,pub pine:u32,pub leaf:u32,pub flower:u32,pub path:u32,pub ridge:u32,pub snow:u32}
pub fn palette(b:Biome)->Palette{match b{
 Biome::Meadow=>Palette{low:0x53723a,high:0x9eaa50,grass:0x668234,tips:0xcdc763,stone:0x687071,pine:0x244e44,leaf:0xe88f31,flower:0x926acb,path:0xc49f68,ridge:0x496879,snow:0xc6dae1},
 Biome::Frost=>Palette{low:0x75899b,high:0xdbe6e8,grass:0x6e8f99,tips:0xd8d5bb,stone:0x4e5b71,pine:0x23525b,leaf:0xbadbe1,flower:0x56e7fe,path:0x897563,ridge:0x5b708b,snow:0xf2f6fb},
 Biome::Desert=>Palette{low:0xb16c43,high:0xe8b56d,grass:0xbb7432,tips:0xf9ca68,stone:0x92543d,pine:0x536033,leaf:0xc54424,flower:0xeb5532,path:0xf3c68a,ridge:0x905547,snow:0xf1ba83},
 Biome::Isles=>Palette{low:0x2b7256,high:0x83b65b,grass:0x3c8750,tips:0xb1d151,stone:0x52656f,pine:0x175143,leaf:0xe97678,flower:0xffba42,path:0xd9c08a,ridge:0x426775,snow:0xa4c7c0},
}}
fn trail(s:&Scene,p:V)->f32{
 let mut best=100f32;
 for t in &s.trails{for pair in t.points.windows(2){
  let a=pair[0];let d=pair[1]-a;let v=(p-a).flat();let q=v-d*(v.dot(d)/d.len2().max(0.0001)).clamp(0.,1.);
  best=best.min(q.len2()/(t.width*t.width*0.25))
 }}
 best.sqrt()
}
fn ground(g:&mut Geo,s:&Scene,c:Palette){
 let half=s.extent*1.14;let n=((half*3.7)as usize).clamp(98,310);
 let base=g.verts.len()as u32;
 for y in 0..=n{for x in 0..=n{
  let p=s.ground(v((2.*x as f32/n as f32-1.)*half,(2.*y as f32/n as f32-1.)*half,0.));
  let q=noise(p.x*0.13,p.y*0.13,s.seed^17);let blotch=noise(p.x*0.67,p.y*0.67,93);
  let k=(0.55+0.52*q+0.17*blotch).clamp(0.,1.);
  let mut color=blend(c.low,c.high,k);
  let dist=trail(s,p)+blotch*0.15;
  color=blend(color,c.path,1.-smooth(0.67,1.22,dist));
  color=blend(0xbca583,color,smooth(s.sea+0.06,s.sea+1.15,p.z));
  let m=M::flat(tint(color,1.+0.05*blotch)).style(4);
  g.verts.push(Vertex::new(p,s.normal(p),[dist.min(2.),match s.biome{Biome::Desert=>1.,Biome::Frost=>2.,_=>0.}],m));
  if x<n&&y<n{let a=base+(y*(n+1)+x)as u32;let b=a+n as u32+1;g.idx.extend([a,a+1,b+1,a,b+1,b]);}
 }}
 // Sea is independent from terrain. Depth testing reveals coves and overhangs.
 let n=108;let base=g.verts.len()as u32;
 for j in 0..=n{for i in 0..=n{
  let x=(i as f32/n as f32*2.-1.)*365.;let y=(j as f32/n as f32*2.-1.)*365.;
  g.verts.push(Vertex::new(v(x,y,s.sea),Z,[x,y],M::flat(0x227591).style(5)));
  if i<n&&j<n{let a=base+(j*(n+1)+i)as u32;let b=a+n as u32+1;g.idx.extend([a,a+1,b+1,a,b+1,b]);}
 }}
}
fn mountains(g:&mut Geo,s:&Scene,c:Palette){
 for layer in 0..4{
  let seed=s.seed.wrapping_add(17*layer);let f=layer as f32;
  let radius=s.extent*(1.15+f*0.44)+12.+f*11.;
  let n=256;let rows=13;
  let mut prev=vec![O;n+1];let mut row=prev.clone();
  let tint0=blend(c.ridge,c.stone,0.7-f*0.16);
  for j in 0..=rows{
   let vj=j as f32/rows as f32;
   for i in 0..=n{
    let q=forward((i%n) as f32/n as f32*TAU);
    let a=noise(q.x*4.5,q.y*4.5,seed);
    let b=noise(q.x*14.,q.y*14.,seed^399);
    let detail=noise(q.x*53.+vj*3.,q.y*53.,seed^301);
    let wide=0.65*a+0.34*b+0.17*detail;
    let up=0.035+0.116*f+0.33*wide;
    let top=(up.max(-0.055)*radius*0.81).min(130.);
    let ramp=if s.biome==Biome::Desert{smooth(0.11,0.89,vj)}else{vj.powf(1.53)};
    let r=radius*(0.88+0.34*vj+0.08*b+0.017*detail);
    let z=mix(-9.,top,ramp)+detail*ramp*3.;
    row[i]=q*r+Z*z;
   }
   if j>0{for i in 0..n{
    for [a,b,d] in [[prev[i],prev[i+1],row[i+1]],[prev[i],row[i+1],row[i]]]{
     let mut norm=(b-a).cross(d-a).norm();if norm.z<0.{norm=-norm}
     let height=(a.z+b.z+d.z)/3.;
     let k=(height/(radius*0.39)).clamp(0.,1.);
     let snow=if s.biome==Biome::Desert||s.biome==Biome::Isles{0.}else{smooth(if s.biome==Biome::Frost{0.12}else{0.61},0.92,k+norm.z*0.25)};
     let col=blend(tint(tint0,0.72+k*0.42+norm.z*0.17),c.snow,snow);
     let m=M::flat(col).style(12);g.facet([a,b,d].map(|p|Vertex::new(p,norm,[0.,0.],m)));
    }
   }}
   std::mem::swap(&mut prev,&mut row);
  }
 }
}
pub fn rock(g:&mut Geo,p:V,size:V,a:f32,m:M,rng:&mut Rng){
 let t=Transform::at(p,a);let n=5+(rng.next()%4)as usize;
 let mut prev=[O;9];let mut cur=[O;9];let mut ring=[O;9];
 for(i,q)in ring[..n].iter_mut().enumerate(){let d=forward(-(i as f32+rng.range(-0.19,0.19))*TAU/n as f32);*q=d*rng.range(0.87,1.13);}
 let skew=rng.disk()*0.16;let cap=p+Z*size.z+t.vector(skew*size);
 for j in 0..4{
  for i in 0..n{let r=[1.,0.97,0.81,0.61][j];let h=[-0.15,0.31,0.79,0.966][j];
   let point=ring[i]*(0.5*r*rng.range(0.90,1.08))+skew*h+Z*(h+rng.range(-0.065,0.042));cur[i]=t.point(point*size);
  }
  for i in 0..n{let k=(i+1)%n;
   if j!=0{let mat=m.scale(rng.range(0.86,1.07)*[0.6,0.85,0.97,1.05][j]).style(3);g.tri(prev[i],prev[k],cur[k],mat);g.tri(prev[i],cur[k],cur[i],mat);}
   if j==3{g.tri(cur[i],cur[k],cap,m.scale(1.1).style(3))}
  }
  std::mem::swap(&mut prev,&mut cur);
 }
}
pub fn pine(g:&mut Geo,p:V,h:f32,col:u32,frost:bool,rng:&mut Rng){
 let bend=rng.disk()*h*0.043;let tip=p+Z*h+bend;
 g.pole(p-Z*h*0.1,tip,h*0.04,h*0.005,7,M::flat(0x664333).style(13));
 let n=9;
 for k in 0..7{
  let f=k as f32/7.;let z=0.21+f*0.71;let radius=(1.-f*0.86)*h*rng.range(0.155,0.235);
  let origin=p.lerp(tip,z);let apex=p.lerp(tip,(z+0.30-f*0.12).min(1.02));
  let mut ring=[O;18];let phase=rng.u()*TAU;
  for i in 0..n*2{let side=i%2==0;
   let dir=forward(phase-i as f32*PI/n as f32);
   ring[i]=origin+dir*(radius*if side{rng.range(0.82,1.14)}else{0.55})+Z*radius*if side{rng.range(-0.44,0.)}else{rng.range(0.0,0.23)};
  }
  for i in 0..n*2{let a=ring[i];let b=ring[(i+1)%(n*2)];
   let m=M::flat(tint(col,(0.76+f*0.64)*rng.range(0.84,1.19))).style(2);
   let mut normal=(b-a).cross(apex-a).norm();if normal.dot(((a+b)*0.5-origin).flat())<0.{normal=-normal;}
   let leaf=if frost&&normal.z>0.22{M::flat(0xccdde1).style(2)}else{m};
   g.facet([Vertex::new(a,normal,[0.,1.],leaf).shade(0.77),Vertex::new(b,normal,[1.,1.],leaf).shade(0.77),Vertex::new(apex,normal,[0.5,0.],leaf)]);
   if k<3{g.tri(b,a,origin+Z*0.03,m.scale(0.64));}
  }
 }
}
pub fn tree(g:&mut Geo,p:V,h:f32,col:u32,rng:&mut Rng){
 let bark=M::flat(0x573832).style(13);
 let mid=p+Z*(h*0.39)+rng.disk()*(h*0.082);
 let top=mid+Z*(h*0.36)+rng.disk()*(h*0.09);
 g.pole(p-Z*0.16,mid,0.077*h,0.042*h,9,bark);g.pole(mid,top,h*0.044,h*0.013,8,bark);
 for i in 0..7{
  let d=forward(i as f32*2.4+rng.range(-0.22,0.22));
  g.pole(p+Z*h*0.17,p+d*(h*0.17)-Z*0.06,h*0.048,0.011*h,5,bark);
  let a=mid.lerp(top,rng.range(0.,0.88));
  let b=a+d*h*rng.range(0.18,0.32)+Z*h*rng.range(0.09,0.18);
  let c=b+Z*h*rng.range(0.08,0.21)+d*(h*0.09);
  g.pole(a,b,0.032*h,0.021*h,6,bark);g.pole(b,c,0.024*h,0.009*h,5,bark);
  for j in 0..5{
   let q=if j==0{top+Z*h*0.12}else{c+rng.dir()*h*0.126};
   let k=h*rng.range(0.129,0.213);
   let mat=M::flat(tint(col,rng.range(0.82,1.22))).style(2);
   let t=Transform::at(q,rng.u()*TAU).roll(rng.range(-0.35,0.35));
   g.ellipsoid(t,v(1.18*k,0.90*k,0.68*k),10,mat.scale(0.83));
   let mut leaf_rng=Rng((q.x*1000.) as i32 as u32 ^ (q.y*500.) as i32 as u32);
   for _ in 0..120{
    let dir=leaf_rng.dir();let cp=q+dir*v(k*1.31,k,k*0.76)*leaf_rng.range(0.88,1.21);
    let norm=(dir+Z*0.53+leaf_rng.dir()*0.5).norm();
    let leaf=Transform::axis(cp,norm);let size=k*leaf_rng.range(0.058,0.205);
    let a=leaf.x*size;let b=leaf.y*size*0.64;let color=mat.scale(leaf_rng.range(0.76,1.18)+dir.z*0.15);
    g.panel(cp-a,cp-b,cp+a,cp+b,norm,color);
   }
   if j>1{for _ in 0..3{let shift=rng.dir()*k*1.05;let x=rng.dir()*k*0.36;let y=rng.dir()*k*0.37;
    g.tri(q+shift-x,q+shift+y,q+shift+x,mat.scale(1.12));
   }}
  }
 }
}
pub fn crystal(g:&mut Geo,p:V,h:f32,r:f32,m:M,angle:f32){
 let t=Transform::at(p,angle);let tip=p+Z*h+t.x*r*0.22;
 for i in 0..6{
  let a=t.vector(forward(-(i as f32)*TAU/6.));let b=t.vector(forward(-((i+1)as f32)*TAU/6.));
  let pt=|dir:V,f:f32|p+dir*r*(0.64+0.36*f)+Z*h*0.68*f;
  let q=[pt(a,0.),pt(b,0.),pt(b,1.),pt(a,1.)];let n=(q[1]-q[0]).cross(q[3]-q[0]).norm();
  let k=[0.72,0.55,0.93,0.66,0.84,0.51][i];let ice=M{glow:m.glow*0.36,rough:0.18,metal:0.31,..m.scale(k)};
  let vert=|j:usize|Vertex::new(q[j],n,[0.,0.],if j<2{ice.scale(0.56)}else{ice.scale(1.19)});
  g.quad([vert(0),vert(1),vert(2),vert(3)]);g.tri(q[3],q[2],tip,ice.scale(1.24));
  g.beam(q[3],tip,r*0.016,r*0.016,M::glow(m.color,1.11));
 }
}
fn blade(g:&mut Geo,p:V,a:f32,h:f32,w:f32,m:M,wind:f32){
 let span=right(a)*w;let bend=forward(a)*(h*wind);let n=(Z*0.73+forward(a)*0.4).norm();
 let tip=p+bend+Z*h;let darker=m.scale(0.84);
 g.facet([Vertex::new(p-span,n,[0.,1.],darker).shade(0.75),Vertex::new(p+span,n,[1.,1.],darker).shade(0.75),Vertex::new(tip,n,[0.5,0.],m)]);
}
fn flower(g:&mut Geo,p:V,h:f32,c:u32,rng:&mut Rng){
 let top=p+Z*h+rng.disk()*h*0.22;
 let stem=M::flat(0x567337).style(1);
 g.tri(p-X*0.011,p+X*0.011,top,stem);
 let a=rng.u()*TAU;let r=h*rng.range(0.096,0.17);
 let m=M::flat(c).style(2);
 for j in 0..5{
  let dir=forward(a+j as f32*TAU/5.);let u=dir.cross(Z)*r*0.46;
  let q=top+dir*r+Z*(r*0.22);g.tri(top,q-u,q+u,m);
 }
 g.tri(top-X*r*0.28,top+X*r*0.28,top+Z*r*0.34+Y*r*0.36,M::glow(0xffcb49,0.28));
}
fn cover(g:&mut Geo,s:&Scene,c:Palette,rng:&mut Rng){
 let density=s.density*match s.biome{Biome::Desert=>0.23,Biome::Frost=>0.33,_=>1.};
 let amount=(31000.*density)as usize;
 for j in 0..amount{
  let center=if j%3==0{s.spawn}else{O};let disk=rng.disk();
  let q=center+disk*if j%3==0{(s.extent*0.52).min(26.)}else{s.extent*0.97};
  let p=s.ground(q);if p.z<s.sea+0.06||trail(s,p)<rng.range(0.74,1.21){continue}
  let f=noise(p.x*0.163,p.y*0.163,s.seed^99);if f< -0.65{continue}
  let k=noise(p.x*0.075,p.y*0.075,s.seed^7);
  let shade=blend(c.grass,c.tips,(0.47+0.46*k+f*0.26).clamp(0.,1.));
  let h=rng.range(0.135,0.42)*(0.94+0.49*f);
  let m=M::flat(tint(shade,rng.range(0.81,1.23))).style(1);
  let a=rng.u()*TAU;
  for i in 0..4{let angle=a+i as f32*2.4;let b=p+forward(angle)*rng.range(0.,0.12)-Z*0.045;blade(g,b,angle,h*rng.range(0.76,1.5),rng.range(0.013,0.036),m,rng.range(0.18,0.72));}
  if (j%11==0&&f>0.02)||j%71==0{
   let col=if f>0.49{c.flower}else if k< -0.17{0xffb438}else{0xfff5cf};
   for _ in 0..3{let at=s.ground((p+rng.disk()*0.28).flat());flower(g,at,h*1.31,col,rng);}
  }
 }
 for _ in 0..(2200.*s.density)as usize{let p=s.ground(rng.disk()*s.extent*0.93);
  if p.z<s.sea{continue}let d=trail(s,p);let k=rng.range(0.032,0.166)*if d<0.7{0.52}else{1.};
  let m=M::flat(tint(if d<1.{c.path}else{c.stone},rng.range(0.6,1.19)));
  g.ellipsoid(Transform::at(p,rng.u()*TAU),v(k*1.54,k,k*0.49),5,m);
 }
}
pub fn generate(g:&mut Geo,s:&Scene,mut emitted:impl FnMut(Option<usize>,usize)){
 let c=palette(s.biome);let mut rng=Rng(s.seed^2017);
 if let Some((h,color))=s.stage{
  g.block(v(0.,0.,h-0.06),v(s.extent*2.,s.extent*2.,0.12),0.,M::flat(color).style(15));
 }else{
 ground(g,s,c);mountains(g,s,c);
 for _ in 0..156{let a=rng.u()*TAU;let d=rng.range(0.89,1.28)*s.extent;let p=s.ground(forward(a)*d);
  let size=rng.range(1.2,5.8)*(s.extent/45.).clamp(0.7,1.95);
  let h=if s.biome==Biome::Desert{rng.range(1.,3.4)}else{rng.range(0.48,1.8)};
  if p.z<s.sea-6.||p.range(s.spawn)<8.{continue}
  rock(g,p-Z*1.,v(size*1.48,size,size*h),a,M::flat(c.stone),&mut rng);
 }
 cover(g,s,c,&mut rng);
 }
 emitted(None,g.idx.len()/3);
 for (i,sc) in s.scatters.iter().enumerate(){for _ in 0..sc.count{
  if g.overflow{return}let p=s.ground(sc.p+rng.disk()*sc.radius);
  if p.z<s.sea-0.05||trail(s,p)<1.05||p.range(s.spawn)<2.4||s.items.iter().any(|a|a.kind!=Kind::Timer&&p.range(a.p)<a.radius.min(1.8)+0.4){continue}
  let h=rng.range(0.63,1.36)*sc.scale;let a=rng.u()*TAU;
  match sc.style.as_str(){
   "rock"=>rock(g,p-Z*0.08,v(h*1.51,h,h*rng.range(0.63,1.43)),a,M::flat(c.stone),&mut rng),
   "palm"=>super::monuments::palm(g,Transform::at(p,a),h,0x698253,&mut rng),
   "pine"=>pine(g,p,h,tint(c.pine,rng.range(0.76,1.18)),s.biome==Biome::Frost,&mut rng),
   "tree"=>tree(g,p,h,tint(c.leaf,rng.range(0.84,1.12)),&mut rng),
   "cypress"=>{g.pole(p,p+Z*h*0.48,h*0.038,h*0.018,5,M::flat(0x533e2f));g.orb(p+Z*h*0.63,v(h*0.102,h*0.102,h*0.51),8,M::flat(c.pine).style(2));},
   "grass"=>for j in 0..6{blade(g,p,a+j as f32,h,h*0.085,M::flat(c.tips).style(1),0.46)},
   "flower"=>flower(g,p,h,c.flower,&mut rng),
   "crystal"=>crystal(g,p,h,h*0.2,M::glow(s.accent,0.42),a),
   _=>super::architecture::ornament(g,s,&sc.style,Transform::at(p,a),v(h*0.54,h*0.48,h),M::flat(c.stone),&mut rng)
  }
 }
 emitted(Some(i),g.idx.len()/3);
 }
}
