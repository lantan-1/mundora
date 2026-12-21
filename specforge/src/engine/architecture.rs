//! Parametric building parts. Individual pieces can be placed, rotated or replaced by imported meshes.
use super::{archive::Assets,geo::*,land,math::*,spec::{*,Material as M}};
use std::f32::consts::{PI,TAU};
const BRASS:u32=0xc79446;
const IVORY:u32=0xd7c494;
fn gold()->M{M::metal(BRASS)}
fn plate(g:&mut Geo,t:Transform,p:V,d:V,m:M){g.cube(t.shift(p),d,m)}
pub fn diamond(g:&mut Geo,t:Transform,r:f32,w:f32,m:M){
 let q=[t.p+t.z*r,t.p+t.x*r*0.64,t.p-t.z*r,t.p-t.x*r*0.64];
 for i in 0..4{g.beam(q[i],q[(i+1)%4],w,w,m);}
}
fn capped(g:&mut Geo,t:Transform,d:V,m:M,broken:bool){
 let (x,y,h)=(d.x,d.y,d.z);let a=m.style(15);
 plate(g,t,Z*h*0.46,v(x*0.77,y*0.77,h*0.94),a);
 for (i,(z,w,dz)) in [(0.04,1.17,0.08),(0.11,1.024,0.067),(0.16,0.94,0.032),(0.79,0.89,0.044),(0.88,1.04,0.087),(0.954,1.2,0.076)].iter().copied().enumerate(){
  if broken&&i>=3{continue}
  plate(g,t,Z*z*h,v(w*x,w*y,h*dz),if i==2||i==3{gold()}else{m.scale(if i%2==0{0.91}else{1.09}).style(3)});
 }
 for sign in [-1.,1.]{
  for side in [-1.,1.]{
   plate(g,t,v(side*x*0.33,sign*y*0.387,h*0.49),v(x*0.057,y*0.062,h*0.58),m.scale(1.14));
  }
  diamond(g,t.shift(v(0.,sign*y*0.393,h*0.637)),x*0.28,x*0.033,gold());
 }
}
fn halo(g:&mut Geo,s:&Scene,t:Transform,d:V,m:M){
 let r=d.x*0.5;let mid=t.shift(Z*d.z*0.5);let axis=t.y;
 let glow=M::glow(s.accent,2.35);let gld=gold();
 let base=Transform::axis(mid.p,axis);
 for (rr,w,k)in [(1.,0.031,0),(0.945,0.012,1),(0.89,0.033,2),(0.842,0.006,3),(0.72,0.005,2)]{
  let mat=match k{1|2=>gld,3=>glow,_=>m.scale(0.75)};
  g.torus(base,r*rr,r*w,96,7,mat);
 }
 for i in 0..52{
  let a=i as f32*TAU/52.;let rad=t.x*a.cos()+t.z*a.sin();
  let mut loc=Transform::axis(mid.p+rad*r*0.989,rad);loc.y=axis;loc.x=axis.cross(rad).norm();
  let major=i%4==0;let u=if major{0.125}else{0.051};
  g.cube(loc,v(r*0.051,d.y*0.37,r*u),if major{gld}else{m});
  if major{
   g.cube(loc.shift(Z*r*0.067),v(r*0.026,d.y*0.52,r*0.021),glow);
   g.pole(mid.p+rad*r*0.74,mid.p+rad*r*0.86,r*0.006,r*0.019,5,gld);
  }
 }
 let hub=mid.p;g.orb(hub,v(0.069,0.069,0.069)*r,12,glow);
 diamond(g,mid,r*0.32,r*0.017,gld);diamond(g,mid,r*0.23,r*0.009,glow);
 for j in [-1.,1.]{let a=mid.p+t.z*r*j;
  g.pole(a,a+t.z*r*0.37*j,r*0.052,0.,6,m);
  g.pole(mid.p+t.z*r*0.66*j,mid.p+t.z*r*0.32*j,r*0.008,r*0.014,6,gld);}
}
fn arch(g:&mut Geo,s:&Scene,t:Transform,d:V,m:M){
 let (w,b,h)=(d.x,d.y,d.z);let col=w*0.158;let rad=w*0.42;let spring=h-rad*1.18;let top=t.p+t.z*spring;
 for sign in [-1.,1.]{
  capped(g,t.shift(X*(sign*rad)),v(col*1.18,b*1.17,spring),m,false);
  let outer=t.shift(v(sign*(w*0.5+col*0.16),0.,0.));
  plate(g,outer,Z*spring*0.31,v(col*0.47,b*0.94,spring*0.61),m.style(15));
  g.pole(outer.p+Z*spring*0.63,outer.p+Z*spring*0.95,col*0.21,0.,6,gold());
 }
 let n=21;
 for i in 0..n{
  let a=(i as f32+0.5)*PI/n as f32;let dir=t.x*a.cos()+t.z*a.sin();
  let q=Transform{p:top+dir*rad,x:t.x*a.sin()-t.z*a.cos(),y:t.y,z:dir};
  g.cube(q,v(rad*PI/n as f32*1.008,b*0.91,col*0.89),m.scale(if i%2==0{0.95}else{1.07}).style(3));
  for sign in [-1.,1.]{plate(g,q,v(0.,sign*b*0.47,-col*0.26),v(rad*PI/n as f32,b*0.047,col*0.067),gold());}
 }
 let loc=t.shift(Z*(spring+rad));
 plate(g,loc,O,v(col*0.94,b*1.12,col*1.41),m.scale(1.04));
 for side in [-1.,1.]{diamond(g,loc.shift(Y*(b*side*0.59)),col*0.46,col*0.074,M::glow(s.accent,1.22));}
}
fn tower(g:&mut Geo,t:Transform,d:V,m:M,spire:bool){
 let r=d.x*0.45;let h=d.z;
 let roof=M::metal(0x29424d).style(14);
 let tiers=if spire{2}else{4};let base=h*0.23;
 g.frustum(t,v(r*1.16,r*1.16,base),v(r*0.87,r*0.87,0.),10,m.style(15));
 for i in 0..tiers{
  let lo=base+h*0.57*i as f32/tiers as f32;let dh=h*0.57/tiers as f32;
  let s=(1.-0.117*i as f32)*r;
  let loc=t.shift(Z*lo);
  g.frustum(loc,v(s*0.86,s*0.86,dh),v(s*0.79,s*0.79,0.),10,m.style(15));
  for k in 0..10{
   let a=k as f32*TAU/10.;let q=loc.yaw(a).shift(Y*s*0.795+Z*dh*0.46);
   g.cube(q,v(s*0.17,s*0.034,dh*0.54),M::flat(0x122a30));
   g.cube(q.shift(Y*s*0.018),v(s*0.064,s*0.037,dh*0.39),M::glow(0xffb553,1.53));
   g.cube(q.shift(X*s*0.23),v(s*0.081,s*0.1,dh*0.96),m.scale(1.2));
  }
  g.frustum(loc.shift(Z*dh*0.83),v(s*1.17,s*1.17,dh*0.07),v(s*1.17,s*1.17,0.),10,gold());
  g.frustum(loc.shift(Z*dh*0.9),v(s*1.22,s*1.22,dh*0.26),v(s*0.62,s*0.62,0.),10,roof);
 }
 g.frustum(t.shift(Z*h*0.8),v(r*0.83,r*0.83,h*0.174),O,10,roof);
 g.pole(t.p+Z*h*0.93,t.p+Z*h*1.073,r*0.071,r*0.009,6,gold());
 g.orb(t.p+Z*h*1.004,v(r,r,r)*0.092,7,gold());
}
fn banner(g:&mut Geo,t:Transform,d:V,m:M){
 let (w,h)=(d.x,d.z);
 g.pole(t.p,t.p+Z*h,0.057,0.042,7,M::metal(0x846344));
 g.pole(t.p+Z*h,t.p+Z*(h+0.38),0.117,0.,5,gold());
 g.beam(t.point(v(-w*0.08,0.,h*0.95)),t.point(v(w*1.06,0.,h*0.95)),0.074,0.074,gold());
 let n=9;
 for i in 0..n{let point=|k:usize,vv:f32|{
  let u=k as f32/n as f32;
  let y=(u*TAU+vv*1.2).sin()*0.093;
  let jag=0.071*(2.*u-1.).abs();
  t.point(v(w*u,y,h*(0.94-vv*(0.53+jag))))
 };
 let mat=if i==0||i==n-1{M::flat(0xedac49)}else{m};
 for j in 0..5{
  let v0=j as f32/5.;let v1=(j+1)as f32/5.;
  let a=point(i,v1);let b=point(i+1,v1);let c=point(i+1,v0);let d=point(i,v0);
  let n=(b-a).cross(c-a).norm();g.quad([(a,v1),(b,v1),(c,v0),(d,v0)].map(|(p,y)|Vertex::new(p,n,[0.,1.-y],mat.style(6))));
 }}
}
pub fn lantern(g:&mut Geo,t:Transform,h:f32,c:u32){
 let stone=M::flat(0x474d50).style(3);
 let r=h*0.105;
 g.pole(t.p,t.p+Z*h*0.62,r*0.56,r*0.41,8,stone);
 for (z,r1,r2,d)in [(0.,1.3,0.8,0.12),(0.56,0.52,1.28,0.083),(0.80,1.56,0.48,0.121),(0.915,0.36,0.06,0.103)]{
  let p=t.p+Z*(z*h);g.pole(p,p+Z*h*d,r*r1,r*r2,6,stone);
 }
 g.pole(t.p+Z*h*0.636,t.p+Z*h*0.812,r*0.81,r*0.8,6,M::glow(c,2.58));
 for i in 0..6{let d=forward(i as f32*TAU/6.)*r*0.86;g.beam(t.p+d+Z*h*0.63,t.p+d+Z*h*0.82,r*0.115,r*0.115,gold());}
}
fn house(g:&mut Geo,t:Transform,d:V,m:M){
 let (w,l,h)=(d.x,d.y,d.z);let timber=M::flat(0x502e26).style(13);
 plate(g,t,Z*h*0.31,v(w,l,h*0.62),m.style(15));
 plate(g,t,Z*h*0.095,v(w*1.05,l*1.04,h*0.18),m.scale(0.68));
 for side in [-1.,1.]{
  let a=t.shift(v(side*w*0.29,0.,h*0.779)).roll(-side*(h*0.39/(w*0.58)).atan());
  g.cube(a,v(((w*0.59).powi(2)+(h*0.39).powi(2)).sqrt(),l*1.17,h*0.065),M::flat(0x744436).style(14));
  let q=t.shift(Y*l*0.503*side);
  plate(g,q,Z*h*0.31,v(w*0.18,0.06,h*0.41),timber);
  g.tri(q.p-t.x*w*0.5+Z*h*0.61,q.p+t.x*w*0.5+Z*h*0.61,q.p+Z*h*0.98,m);
  for k in [-1.,1.]{
   let o=q.shift(X*(k*w*0.31)+Z*h*0.37);
   plate(g,o,O,v(w*0.161,0.068,h*0.17),M::glow(0xffb059,1.33));
   g.cube(o,v(0.072,0.092,h*0.19),timber);
   g.cube(o,v(w*0.169,0.1,0.052),timber);
   plate(g,t,v(w*0.495*k,side*l*0.49,h*0.32),v(0.128,0.128,h*0.65),timber);
  }
 }
}
pub fn ornament(g:&mut Geo,s:&Scene,shape:&str,t:Transform,d:V,m:M,rng:&mut Rng){
 let (w,b,h)=(d.x,d.y,d.z);let p=t.p;
 match shape{
  "ring"=>halo(g,s,t,d,m),
  "temple"=>super::monuments::temple(g,s,t,d,m),
  "palm"=>super::monuments::palm(g,t,h,m.color,rng),
  "brazier"=>super::monuments::brazier(g,t,d,m),
  "sail"=>super::monuments::sail(g,t,d,m),
  "rock"=>land::rock(g,p,d,t.y.az(),m,rng),
  "tree"=>land::tree(g,p,h,m.color,rng),
  "pine"=>land::pine(g,p,h,m.color,s.biome==Biome::Frost,rng),
  "cypress"=>{g.pole(p,p+Z*h*0.55,w*0.11,w*0.07,7,M::flat(0x684738));g.orb(p+Z*h*0.6,v(w*0.5,b*0.5,h*0.45),12,m.style(2));},
  "ruin"=>capped(g,t,d,m,rng.u()>0.7),
  "obelisk"=>{g.frustum(t.yaw(PI*0.25),v(w*0.66,b*0.66,h*0.82),v(w*0.34,b*0.34,0.),4,m.style(3));
   g.frustum(t.yaw(PI*0.25).shift(Z*h*0.82),v(w*0.34,b*0.34,h*0.18),O,4,gold());
   for j in [-1.,1.]{let q=t.shift(v(0.,j*b*0.38,h*0.46));diamond(g,q,w*0.44,w*0.035,M::glow(s.accent,1.6));}
  },
  "arch"=>arch(g,s,t,d,m),
  "tower"|"spire"=>tower(g,t,d,m,shape=="spire"),
  "lantern"=>lantern(g,t,h,m.color),
  "banner"=>banner(g,t,d,m),
  "shrine"=>{capped(g,t,v(w,b,h*0.54),m,false);
   g.pole(p+Z*h*0.54,p+Z*h*0.596,w*0.82,w*0.71,8,gold());
   g.ring(p+Z*h*0.792,t.y,w*0.46,w*0.067,gold());g.orb(p+Z*h*0.792,v(w,w,w)*0.19,9,M::glow(s.accent,2.5));
  },
  "house"|"mill"=>{house(g,t,d,m);if shape=="mill"{
   let hub=t.shift(-Y*(b*0.61)+Z*h*0.7);for i in 0..4{let q=hub.roll(i as f32*PI*0.5+0.5);plate(g,q,X*w*0.51,v(w,0.14,h*0.046),gold());plate(g,q.shift(Z*h*0.069),X*w*0.72,v(w*0.51,0.12,h*0.118),M::flat(IVORY));}
  }},
  "bridge"|"platform"=>{plate(g,t,Z*h*0.5,d,m.style(15));for sign in [-1.,1.]{
   let q=t.shift(X*(sign*w*0.49)+Z*h);
   if shape=="bridge"{plate(g,q,Z*0.34,v(0.19,b,0.68),m.scale(0.9));}
   plate(g,q,Z*if shape=="bridge"{0.71}else{0.012},v(0.25,b,0.055),gold());
  }},
  "wall"=>{plate(g,t,Z*h*0.5,d,m.style(15));plate(g,t,Z*h*0.98,v(w,b*1.15,h*0.07),m.scale(1.09).style(3));},
  "gate"=>{plate(g,t,Z*h*0.5,d,m.style(14));for sign in [-1.,1.]{for i in -2..=2{plate(g,t,v(i as f32*w*0.2,b*0.51*sign,h*0.5),v(w*0.021,b*0.12,h*0.995),gold());}
   let q=t.shift(Y*b*0.61*sign+Z*h*0.49);diamond(g,q,h*0.305,h*0.034,gold());diamond(g,q,h*0.197,h*0.016,M::glow(s.accent,1.44));
  }},
  "sphere"=>g.ellipsoid(t.shift(Z*h*0.5),d*0.5,20,m),
  "pillar"|"disc"=>g.frustum(t,v(w*0.5,b*0.5,h),v(w*0.5,b*0.5,0.),18,m),
  "cone"=>g.frustum(t,v(w*0.5,b*0.5,h),O,16,m),
  "crystal"=>land::crystal(g,p,h,w*0.5,m,t.y.az()),
  "ramp"=>g.wedge(t,d,m),
  _=>g.cube(t.shift(Z*h*0.5),d,m),
 }
}
/// Rigid transform used by both drawing and headless camera queries. A fully
/// opened gate is no longer drawn. Skinning is applied separately in mesh space.
pub fn placement(s:&Scene,i:usize,gates:Option<&super::sim::Sim>,seconds:f32,
                 tracks:&[&super::rig::Track])->Option<(Transform,f32)>{
  let p=&s.pieces[i];let travel=s.travel.get(&i);
  let mut base=p.p;
  if let Some(b)=gates{if b.gates[i]{let f=(b.tick-b.opened[i])as f32/48.;if f>=1.{return None}base.z-=p.size.z*1.1*smooth(0.,1.,f);}}
  let seconds=gates.map_or(seconds,|b|b.track_time(s,i,seconds));
  let mut yaw=p.yaw;
  if let Some(motion)=travel{
   let sample=motion.sample(seconds);
   base+=sample.offset;
   yaw+=sample.yaw;
  }
  let mut t=Transform::at(base,yaw);
  if travel.is_some()||!tracks.is_empty(){
   let mut pose=super::ue_anim::Pose::ID;for tr in tracks{if tr.joint.is_none(){tr.apply(&mut pose,seconds);}}
   t=t.compose(Transform{p:pose.p,x:pose.q.rotate(X),y:pose.q.rotate(Y),z:pose.q.rotate(Z)});
  }
  Some((t,seconds))
}
pub fn parts(g:&mut Geo,s:&Scene,assets:&Assets,gates:Option<&super::sim::Sim>,seconds:f32){
 parts_indexed(g,s,assets,gates,seconds,|_,_|{})
}
pub fn parts_indexed(g:&mut Geo,s:&Scene,assets:&Assets,gates:Option<&super::sim::Sim>,seconds:f32,
                     mut emitted:impl FnMut(usize,usize)){
 let mut rng=Rng(s.seed^995);
 for(i,p)in s.pieces.iter().enumerate(){
  if g.overflow{return}
  if matches!(p.shape.as_str(),"#collision"|"collider"){continue}
  let travel=s.travel.get(&i);
  let animated=travel.is_some()||s.tracks.iter().any(|tr|tr.part==i);
  if gates.is_some()!=(p.solid==Solid::Gate||animated||s.paintable.contains(&i)){continue}
  let tracks=if animated{s.tracks.iter().filter(|tr|tr.part==i).collect::<Vec<_>>()}else{vec![]};
  let Some((t,seconds))=placement(s,i,gates,seconds,&tracks)else{continue};
  if let Some(k)=s.assets.iter().position(|a|a.id==p.shape){
   let src=&assets.meshes[k];
   let skin=assets.skins.get(&k).filter(|_|tracks.iter().any(|tr|tr.joint.is_some()));
   let painted=gates.and_then(|b|b.painted.get(&i));
   // Resolve per-instance overrides once. Serialized mesh slots are bytes.
   let mut materials=[p.mat;256];
   for (&slot,&(mat,_))in &p.slots{materials[slot as usize]=mat;}
   if let Some(overrides)=painted{for (&slot,&mat)in overrides{materials[slot as usize]=mat;}}
   let material=|j:usize|materials[src.slots.get(j).copied().unwrap_or(0)as usize];
   if let Some(frame)=p.source{
    let frame=t.compose(frame);
    if let Some(skin)=skin{
     let pose=skin.pose(&tracks,seconds);
     g.placed_with(src,frame,|i,j,p,n|{let (p,n)=pose.vertex(j,p,n);(p,n,material(i))});
    }else if p.slots.is_empty()&&painted.is_none(){
     g.placed(src,frame,p.mat);
    }else{
     g.placed_with(src,frame,|i,_,p,n|(p,n,material(i)));
    }
   }else{
    let first=g.verts.len();
    if let Some(skin)=skin{
     let posed=skin.deform(src,&tracks,seconds);
     g.imported_with_bounds(&posed,src.bounds(),t,p.size,p.mat);
    }else{g.imported(src,t,p.size,p.mat);}
    if (!p.slots.is_empty()||painted.is_some())&&!g.overflow{
     for (j,vertex)in g.verts[first..].iter_mut().enumerate(){
      *vertex=Vertex::new(vertex.p,vertex.n,vertex.uv,material(j));
     }
    }
   }
  }
  else{ornament(g,s,&p.shape,t,p.size,p.mat,&mut rng);}
  emitted(i,g.idx.len()/3);
 }
}
