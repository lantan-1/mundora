//! Articulated courier. Leg endpoints and knees are solved in world space.
//! The coat, hood, bands and scarf are geometric meshes, not animated billboards.
use super::{geo::*,math::*,sim::*,spec::{Scene,Material as M}};
use std::f32::consts::{PI,TAU};
fn joint(a:V,b:V,pole:V,l1:f32,l2:f32)->V{
 super::ue_anim::two_bone(a,a+pole,b,l1,l2,Some((0.97,1.065))).0
}
fn band(g:&mut Geo,a:V,b:V,lo:f32,hi:f32,r:f32,m:M){g.pole(a.lerp(b,lo),a.lerp(b,hi),r,r*0.975,10,m)}
fn loop_body(g:&mut Geo,t:Transform,sections:&[(f32,f32,f32,f32)],m:M,n:usize){
 for pair in sections.windows(2){
  let (z1,x1,y1,off1)=pair[0];let (z2,x2,y2,off2)=pair[1];
  for i in 0..n{
   let p=|j:usize,z:f32,x:f32,y:f32,off:f32|{
    let(a,b)=(TAU*j as f32/n as f32).sin_cos();
    let pos=t.point(v(b*x,a*y+off,z));let n=t.vector(v(b*y,a*x,-0.5*(x2-x1+y2-y1)*x/(z2-z1).max(0.001))).norm();
    Vertex::new(pos,n,[j as f32/24.,z],m)
   };
   g.quad([p(i,z1,x1,y1,off1),p(i+1,z1,x1,y1,off1),p(i+1,z2,x2,y2,off2),p(i,z2,x2,y2,off2)]);
  }
 }
}
fn cloak(g:&mut Geo,t:Transform,s:&Scene,time:f32,motion:f32,pose:f32){
 let cloth=M::flat(s.cloth).style(10);let seam=M::flat(0xe9b060);let silk=M::flat(0x591d26);
 let point=|u:f32,vv:f32|{
  let wave=(u*10.3+vv*2.5+time*1.9).sin()*0.047+(u*20.3-vv*1.1+time*2.26).cos()*0.014;
  let sway=vv*vv*((time*2.3).sin()*0.063+(time*1.2).cos()*0.04+motion*0.11);
  let a=u*(0.225+0.117*vv)+sway;
  let curve=(1.-u.abs().powf(1.8))*0.069;
  let depth=0.101+curve+vv*0.108+motion*vv*vv*0.43+wave*(0.25+0.75*vv);
  let z=1.423-vv*(1.015-0.183*u.abs()+0.05*(u*7.).sin())+motion*vv*vv*0.137+vv*wave*0.35+pose*vv*0.145;
  t.point(v(a,-depth,z))
 };
 let n=24;
 for y in 0..16{for x in 0..n{
  let u=(x as f32/n as f32)*2.-1.;let w=((x+1)as f32/n as f32)*2.-1.;
  let v0=y as f32/16.;let v1=(y+1)as f32/16.;
  let m=if x==0||x==n-1||y==15{silk}else{cloth};
  let a=point(u,v0);let b=point(w,v0);let c=point(w,v1);let d=point(u,v1);
  let normal=(d-a).cross(b-a).norm();
  let normal=if normal.dot(t.y)>0.{-normal}else{normal};
  g.quad([(a,u,v0),(b,w,v0),(c,w,v1),(d,u,v1)].map(|(p,k,j)|Vertex::new(p,normal,[(k+1.)*0.5,j],m).shade(0.84+0.16*j)));
 }}
 let trim=|g:&mut Geo,u:f32,v0:f32,w:f32,v1:f32,r:f32|{let a=point(u,v0)-t.y*0.004;let b=point(w,v1)-t.y*0.004;g.beam(a,b,r,r,seam);};
 for side in [-1.,1.]{
  for y in 0..14{let k=y as f32/16.;trim(g,side*0.884,k,side*0.884,k+0.0625,0.008);}
  for j in 0..14{let u=j as f32/14.*0.884;trim(g,side*u,0.897,side*(u+0.884/14.),0.897,0.009);}
  for i in 0..6{let a=i as f32/6.;let b=(i+1)as f32/6.;
   trim(g,side*0.5*a,0.44+a*0.151,side*0.5*b,0.44+b*0.151,0.012);
   trim(g,side*0.5*(1.-a),0.591+a*0.156,side*0.5*(1.-b),0.591+b*0.156,0.012);
  }
 }
 for i in 0..8{trim(g,0.,0.497+i as f32*0.021,0.,0.518+i as f32*0.021,0.01);}
 // Two ribbons caught by the prevailing wind, stitched along one edge.
 for k in 0..2{
  let sign=if k==0{1.}else{-1.};
  let point=|a:f32,width:f32|{
   let wave=(time*3.3-a*6.5+k as f32*1.4).sin();
   let shift=(-0.1-a*(0.57+0.22*sign))*(1.-motion*0.47)+0.075*wave*a;
   t.point(v(shift,-0.145-a*(0.33+motion*0.57)-0.06*wave,1.50-0.12*a+0.062*wave*a+width*(1.-a*0.48)+0.065*sign*a))
  };
  for j in 0..13{let (u,v)=(j as f32/13.,(j+1)as f32/13.);
   let mat=if j==11{seam}else if k==0{M::flat(0xe94323)}else{M::flat(0x8e2220)};
   g.panel(point(u,-0.046),point(v,-0.046),point(v,0.044),point(u,0.044),(-t.y+Z*0.59).norm(),mat);
  }
 }
}
pub fn draw(g:&mut Geo,s:&Scene,b:&Sim,time:f32){
 let gold=M::metal(0xe8af54);let bronze=M::metal(0xa46d37);let iron=M::metal(0x374963);
 let ivory=M::flat(0xd9cfad);let onyx=M::flat(0x172232);let leather=M::flat(0x472924);let hide=M::flat(0x75442e);
 let scarlet=M::flat(s.cloth);let glow=M::glow(s.accent,2.8);
 let velocity=b.vel.flat().len();let speed=(velocity/s.speed).clamp(0.,1.35);
 let phase=b.strides;let moving=speed.min(1.);
 let jump=if b.grounded{0.}else{1.};let dodge=(b.dash as f32/13.*PI).sin();
 let breathe=(time*2.2).sin()*0.012;let root=Transform::at(b.pos,b.face);
 let lift=if b.grounded{0.037*phase.sin().abs()*moving}else{0.028};
 let bob=lift+breathe-b.landing*0.45-dodge*0.21;
 let base=root.shift(Z*bob);
 let spin=(phase+0.13).sin()*moving*0.096;
 let torso=base.shift(Z*0.88).pitch(-speed*0.114-jump*0.08-dodge*0.32).yaw(-spin).shift(-Z*0.88);
 // Terrain-adaptive boots and two-link legs.
 for side in [-1.,1.]{
  let w=phase+if side<0.{PI}else{0.};
  let kick=w.sin()*moving*0.364;
  let knee_raise=w.cos().max(0.)*moving*0.185;
  let hip=base.point(v(0.102*side,0.,0.865));
  let mut foot=root.point(v(0.136*side,kick+0.037*side+jump*side*0.19,0.102+knee_raise+jump*(0.16+0.085*side)));
  if b.grounded{let z=s.height(foot)-b.pos.z;foot.z+=z.clamp(-0.08,0.13);}
  let knee=joint(hip,foot,root.y+root.x*side*0.12,0.424,0.406);
  g.pole(hip,knee,0.114,0.082,10,onyx);
  band(g,hip,knee,0.34,0.41,0.115,hide);band(g,hip,knee,0.63,0.72,0.096,iron);
  g.orb(knee,v(0.091,0.09,0.089),9,iron);
  g.ellipsoid(root.shift(root.local(knee)+Y*0.061),v(0.078,0.046,0.09),9,bronze);
  g.pole(knee,foot,0.083,0.052,9,leather);
  band(g,knee,foot,0.17,0.66,0.092,iron);
  band(g,knee,foot,0.15,0.205,0.097,gold);band(g,knee,foot,0.65,0.69,0.08,bronze);
  band(g,knee,foot,0.71,0.89,0.076,hide);
  let shoe=Transform::at(foot,b.face+side*0.12).pitch(-knee_raise*1.3);
  g.ellipsoid(shoe.shift(v(0.,0.055,-0.028)),v(0.084,0.148,0.073),10,leather);
  g.cube(shoe.shift(v(0.,0.044,-0.076)),v(0.155,0.244,0.039),onyx);
  g.ellipsoid(shoe.shift(v(0.,0.154,-0.043)),v(0.08,0.061,0.051),10,iron);
 }
 // The under-tunic, ribbed waist and split shoulder armour.
 loop_body(g,torso,&[(0.69,0.238,0.168,0.),(0.84,0.204,0.145,0.),(1.,0.159,0.127,0.),(1.22,0.213,0.144,0.),(1.36,0.24,0.133,0.01),(1.435,0.125,0.115,0.)],onyx,18);
 for j in 0..4{
  let z=0.93+j as f32*0.059;let w=0.183+j as f32*0.012;
  loop_body(g,torso,&[(z,w,0.146,0.009),(z+0.049,w-0.006,0.14,0.012)],if j==0{hide}else{iron},16);
 }
 loop_body(g,torso,&[(1.14,0.22,0.168,0.006),(1.29,0.242,0.179,0.002),(1.398,0.227,0.138,0.016),(1.45,0.133,0.112,0.011)],ivory,18);
 loop_body(g,torso,&[(0.86,0.214,0.155,0.),(0.937,0.195,0.151,0.)],hide,16);
 g.cube(torso.shift(v(0.,0.15,0.91)),v(0.127,0.041,0.084),gold);
 for side in [-1.,1.]{
  let bag=torso.shift(v(0.218*side,0.014,0.876)).yaw(side*0.1);
  g.cube(bag,v(0.091,0.16,0.153),leather);g.cube(bag.shift(Z*0.044),v(0.106,0.166,0.068),hide);g.orb(bag.p+bag.x*side*0.054,v(0.012,0.016,0.016),5,gold);
  let a=torso.point(v(0.204*side,0.118,1.39));let z=torso.point(v(-0.098*side,0.171,1.12));
  g.beam(a,z,0.046,0.038,leather);
 }
 let liftshot=if b.attack>0{(b.attack as f32/14.*2.8).sin().max(0.)}else{0.};
 for side in [-1.,1.]{
  let swing=-phase.sin()*moving*side;
  let shoulder=torso.point(v(side*0.238,0.,1.35));let firing=if side>0.{liftshot}else{0.};
  let mut hand=torso.point(v(side*(0.31+0.10*jump+0.05*speed),0.06+swing*0.246+0.444*firing, 0.86+0.125*moving+jump*0.19+firing*0.344));
  if side>0.&&b.slash>0{
   let u=1.-b.slash as f32/if b.combo==2{26.}else{19.};
   let a=(1.45-u*3.25)*if b.combo==1{-1.}else{1.};let hand_dir=torso.yaw(a).y;
   hand=shoulder+hand_dir*0.48+Z*(0.12-0.36*u);
   let guard=hand+hand_dir*0.179;let tip=guard+hand_dir*1.17+Z*(0.38-u*0.52);let edge=Z.cross(hand_dir).norm();
   g.pole(hand-hand_dir*0.18,guard,0.029,0.032,8,hide);
   g.beam(guard-edge*0.18,guard+edge*0.18,0.062,0.04,gold);
   for sign in [-1.,1.]{
    g.tri(guard+edge*0.074*sign,tip,guard+Z*0.03,ivory);
    g.tri(guard+edge*0.074*sign,tip,guard-Z*0.03,iron);
    g.beam(guard+edge*0.074*sign,tip,0.022,0.022,glow);
   }
   for j in 0..20{let k=j as f32/20.;let d=if b.combo==1{-1.}else{1.};
    let p=|f:f32,r:f32|shoulder+torso.yaw(a+d*f*1.62).y*r+Z*(0.44-u*0.89+f*0.24);
    let end=(1.-k)*0.115;let tint=if j<5{glow}else{M::glow(s.accent,1.35*(1.-k))};
    g.face(p(k,1.69),p(k,1.69-end),p(k+0.05,1.69-end),p(k+0.05,1.69),tint);
   }
  }
  let elbow=joint(shoulder,hand,-torso.y*0.8+torso.x*side*0.3-Z*0.64,0.302,0.291);
  g.pole(shoulder,elbow,0.093,0.068,9,onyx);
  g.ellipsoid(torso.shift(v(side*0.263,0.005,1.343)).roll(-side*0.22),v(0.141,0.162,0.126),12,ivory);
  g.ellipsoid(torso.shift(v(side*0.284,-0.002,1.322)).roll(-side*0.33),v(0.131,0.159,0.069),12,gold);
  g.ellipsoid(torso.shift(v(side*0.275,0.003,1.377)).roll(-side*0.29),v(0.13,0.142,0.099),12,iron);
  g.orb(shoulder+torso.x*(side*0.142)+Z*0.057,v(0.027,0.034,0.034),8,gold);
  band(g,shoulder,elbow,0.61,0.81,0.084,scarlet);
  g.orb(elbow,v(0.08,0.077,0.071),8,leather);
  g.pole(elbow,hand,0.08,0.047,9,iron);
  band(g,elbow,hand,0.23,0.61,0.086,ivory);band(g,elbow,hand,0.19,0.25,0.09,gold);
  band(g,elbow,hand,0.71,0.81,0.066,bronze);
  g.ellipsoid(Transform::at(hand,b.face),v(0.059,0.071,0.089),8,leather);
  if side>0.{g.orb(hand+torso.x*0.04,v(0.027,0.032,0.035),7,glow);}
 }
 // Folded hood, dark inset visor and a brass crest.
 let head=torso.shift(v(0.,0.016,1.60)).yaw(wrap(b.yaw-b.face).clamp(-0.7,0.7)*0.54).pitch(-0.02+0.021*(time*1.3).sin());
 g.ellipsoid(head.shift(v(0.,-0.017,0.007)),v(0.171,0.178,0.196),18,scarlet);
 g.ellipsoid(head.shift(v(0.,0.084,-0.019)),v(0.145,0.121,0.146),18,onyx);
 g.ellipsoid(head.shift(v(0.,0.19,-0.012)),v(0.104,0.017,0.019),10,glow);
 for side in [-1.,1.]{
  let rim=head.point(v(side*0.145,0.094,0.017));
  g.pole(rim,rim+head.x*(side*0.031),0.074,0.064,10,bronze);
  g.orb(rim+head.x*(side*0.033),v(0.024,0.046,0.046),9,gold);
  g.beam(head.point(v(side*0.135,0.152,0.058)),head.point(v(side*0.044,0.179,0.087)),0.022,0.023,gold);
 }
 let seam=|k:f32|head.point(v(0.,-0.018-0.18*k.cos(),0.012+0.199*k.sin()));
 for i in 0..14{let a=i as f32*0.19;g.beam(seam(a),seam(a+0.19),0.016,0.011,bronze);}
 g.ellipsoid(head.shift(v(0.,-0.041,-0.125)),v(0.213,0.179,0.088),16,M::flat(0x7b191c));
 g.ellipsoid(head.shift(v(0.,-0.027,-0.104)),v(0.202,0.179,0.067),16,scarlet);
 cloak(g,torso,s,time,speed.min(1.),jump);
 // A glowing brass astrolabe and sheathed blade sit proud of the moving cloak.
 let relic=torso.shift(v(0.,-0.262,1.264));g.pole(relic.p,relic.p+torso.y*0.05,0.143,0.161,16,leather);
 g.torus(Transform::axis(relic.p-torso.y*0.015,torso.y),0.137,0.018,22,6,gold);
 g.torus(Transform::axis(relic.p-torso.y*0.023,torso.y),0.085,0.008,20,4,glow);
 super::architecture::diamond(g,relic.shift(-Y*0.036),0.119,0.019,gold);g.orb(relic.p-torso.y*0.052,v(0.04,0.042,0.048),9,glow);
 if b.slash>0{return}
 let a=torso.point(v(-0.298,-0.151,0.61));let end=torso.point(v(0.382,-0.164,1.712));let d=(end-a).norm();
 let guard=a.lerp(end,0.762);g.pole(a,guard,0.034,0.044,7,iron);g.pole(guard,end,0.026,0.028,6,hide);
 let cross=d.cross(torso.y).norm();g.beam(guard-cross*0.164,guard+cross*0.164,0.036,0.041,gold);
 for j in 0..5{band(g,guard,end,j as f32*0.195,j as f32*0.195+0.048,0.031,bronze)}
 g.pole(end,end+d*0.065,0.042,0.023,7,gold);g.orb(end+d*0.067,v(0.026,0.026,0.026),6,glow);
}
