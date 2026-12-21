//! Interactive prop and enemy geometry from the authored event graph.
use super::{architecture::{self,diamond},archive::Assets,geo::*,hero,math::*,sim::*,spec::{*,Material as M}};
use std::f32::consts::{PI,TAU};
const GOLD:u32=0xf1b84d;const SPARK:u32=0xff7033;
fn gem(g:&mut Geo,p:V,a:f32,r:f32,h:f32,m:M){
 let t=Transform::at(p,a);
 g.frustum(t,v(r,r,h*0.62),O,5,m);
 g.frustum(t.pitch(PI),v(r,r,h*0.53),O,5,m.scale(0.85));
}
fn glint(g:&mut Geo,p:V,r:f32,yaw:f32,m:M){
 let right=right(yaw);let high=Z*r;
 g.tri(p-right*r*0.115,p+right*r*0.115,p+high,m);
 g.tri(p-right*r*0.115,p+right*r*0.115,p-high,m);
 g.tri(p-high*0.084,p+high*0.084,p+right*r*0.66,m);
 g.tri(p-high*0.084,p+high*0.084,p-right*r*0.66,m);
}
fn shrine(g:&mut Geo,s:&Scene,t:Transform,done:bool,time:f32,show_signal:bool){
 let stone=M::flat(0x42515a).style(3);let rim=M::metal(0xd29c49);
 let light=if done{M::glow(s.accent,2.5)}else{M::glow(GOLD,1.85)};
 let p=t.p;
 g.cylinder(p-Z*0.11,0.738,0.24,10,stone);
 g.cylinder(p+Z*0.119,0.626,0.079,10,rim);
 g.frustum(t.shift(Z*0.18),v(0.49,0.49,0.64),v(0.307,0.307,0.),8,stone);
 for i in 0..4{let a=i as f32*PI*0.5;let pt=t.yaw(a);
  let q=pt.shift(v(0.,0.43,0.05));let e=pt.shift(v(0.,0.63,1.62));
  g.pole(q.p,e.p,0.152,0.068,5,stone);g.pole(e.p-Z*0.12,e.p+Z*0.26,0.09,0.,5,rim);
  g.pole(q.p+Z*0.17,e.p-Z*0.31,0.023,0.012,5,light);
 }
 g.cylinder(p+Z*0.785,0.47,0.108,10,rim);
 g.ring(p+Z*0.83,Z,0.494,0.021,light);
 let loc=p+Z*(1.472+0.056*(time*1.9).sin());
 gem(g,loc,time*0.81,0.178,0.54,light);
 let mut ring=t.shift(Z*1.51).yaw(time*0.49);ring.p=loc;diamond(g,ring,0.642,0.027,rim);
 if done&&show_signal{
  g.pole(loc+Z*0.6,loc+Z*7.,0.029,0.006,6,light);
  for i in 0..4{let f=(i as f32*0.25+time*0.27).fract();g.ring(p+Z*(1.+f*3.),Z,0.21+f*0.36,0.009,light);}
 }
}
fn warden(g:&mut Geo,b:&Entity,t:f32,drone:bool,boss:bool){
 let armor=M::metal(0x324757);let plate=M::flat(0xb09e80);let gold=M::metal(0xe3ae58);let obs=M::flat(0x211d29);
 let eye=M::glow(if b.flash>0{0xffffff}else{0xff381a},if b.charge>0{5.4}else{2.44});
 let a=b.angle;let origin=b.p;let swing=(t*4.34).sin();let hover=1.46+swing*0.115;
 let p=Transform::at(origin+Z*if drone{hover}else{1.49+swing*0.043},a);
 if drone{
  g.ellipsoid(p,v(0.426,0.385,0.345),12,armor);
  g.ellipsoid(p.shift(v(0.,0.225,0.)),v(0.336,0.224,0.217),12,obs);
  g.ellipsoid(p.shift(v(0.,0.404,0.)),v(0.158,0.054,0.093),10,eye);
  g.torus(Transform::axis(p.point(Y*0.328),p.y),0.259,0.026,18,5,gold);
  let rot=p.pitch(0.26+t*0.11);
  g.torus(rot,0.658,0.033,26,5,armor);
  for i in 0..3{
   let u=rot.yaw(t*1.27+i as f32*TAU/3.).shift(X*0.657);
   g.cube(u,v(0.24,0.4,0.15),plate);
   g.cube(u.shift(-Z*0.059),v(0.205,0.324,0.064),eye);
   g.pole(u.p+u.y*0.17,u.p+u.y*0.72,0.121,0.004,5,armor);
  }
 }else{
  let feet=Transform::at(origin,a);let shade=if b.flash>0{M::glow(0xf7b388,0.72)}else{plate};
  for k in [-1.,1.]{
   let hip=feet.point(v(k*0.26,0.,0.92));
   let knee=feet.point(v(k*0.36,0.135,0.518));
   let ankle=feet.point(v(k*0.43,-0.04,0.14));
   g.pole(hip,knee,0.215,0.158,8,obs);g.pole(knee,ankle,0.19,0.16,7,armor);
   g.cube(feet.shift(v(k*0.418,0.045,0.13)),v(0.383,0.537,0.249),armor);
   g.orb(knee,v(0.225,0.216,0.204),9,shade);
   let shoulder=p.shift(v(0.575*k,0.006,0.13)).roll(-k*0.14);
   let hand=shoulder.point(v(k*0.34,0.35,-0.737+if b.charge>0{0.64}else{0.0}));
   g.pole(shoulder.p,hand,0.133,0.116,6,obs);g.cube(shoulder,v(0.543,0.706,0.489),shade);
   g.cube(shoulder.shift(Z*0.23),v(0.574,0.795,0.112),gold);
   let arm=Transform::axis(hand,shoulder.p-hand);
   g.frustum(arm,v(0.29,0.29,0.637),v(0.198,0.198,0.),7,armor);
   g.frustum(arm.shift(Z*0.1),v(0.296,0.296,0.066),v(0.292,0.292,0.),7,eye);
   g.orb(hand,v(0.235,0.246,0.22),8,obs);
  }
  g.frustum(p.shift(-Z*0.625),v(0.317,0.29,0.916),v(0.596,0.461,0.),8,armor);
  g.cube(p.shift(Z*0.456),v(0.554,0.479,0.416),shade);
  g.cube(p.shift(v(0.,0.251,0.465)),v(0.421,0.046,0.108),obs);
  g.cube(p.shift(v(0.,0.278,0.47)),v(0.273,0.041,0.053),eye);
  for k in [-1.,1.]{g.pole(p.point(v(k*0.2,0.03,0.57)),p.point(v(k*0.47,-0.02,1.045)),0.119,0.,5,gold);}
  g.ring(p.point(Y*0.419),p.y,0.229,0.039,gold);g.orb(p.point(Y*0.448),v(0.146,0.14,0.15),10,eye);
 }
 if boss{
  let core=p.shift(-Y*0.34+Z*0.38);let edge=M::glow(0xff5329,2.4);
  g.torus(Transform::axis(core.p,p.y),1.45,0.068,48,6,gold);
  g.torus(Transform::axis(core.p,p.y),1.34,0.023,48,5,edge);
  for k in 0..16{let a=k as f32*TAU/16.+t*0.42;let side=p.x*a.cos()+Z*a.sin();
   let at=core.p+side*1.46;g.pole(at,at+side*0.38,0.081,0.,5,armor);g.orb(at,v(0.058,0.055,0.059),6,edge);
  }
  for dir in [-1.,1.]{let at=p.p+p.x*0.62*dir+Z*0.21;
   for j in 0..5{let q=at+p.x*dir*(0.29+j as f32*0.14);let end=q+p.x*dir*0.65+Z*(1.28-j as f32*0.25);g.pole(q,end,0.133,0.012,6,plate);g.pole(q+p.y*0.104,end+p.y*0.014,0.038,0.016,5,edge);}
  }
 }
 if b.charge>0{
  let radius=if boss{2.74}else if drone{1.34}else{1.85};let f=b.charge as f32/if boss{65.}else if drone{53.}else{38.};
  let pos=b.aim+Z*0.083;
  g.ring(pos,Z,radius,0.027,eye);g.ring(pos+Z*0.014,Z,0.09+f*radius,0.014,eye);
  for i in 0..8{let d=forward(i as f32*TAU/8.);g.beam(pos+d*(radius-0.15),pos+d*(radius+0.13),0.021,0.032,eye);}
 }
}
fn effects(g:&mut Geo,b:&Sim){
 for f in &b.fx{let t=f.age as f32/f.life as f32;let a=1.-t;let m=M::glow(f.color,2.9*a);
  match f.kind{
   5|6=>{
    let radius=if f.kind==5{10.5}else{2.74};let r=0.18+radius*(1.-(1.-t).powi(3));
    g.ring(f.p+Z*0.06,Z,r,0.082*a+0.01,m);g.ring(f.p+Z*0.20,Z,r*0.94,0.04*a+0.01,m);
    for j in 0..34{let angle=j as f32*2.4;let q=f.p+forward(angle)*r;let h=0.92*(1.4+(angle*5.).cos())*a;
     g.pole(q,q+Z*h+forward(angle)*0.22,0.071*a,0.003,4,m);
    }
   },
   0=>{g.pole(f.p,f.q,0.041*a+0.002,0.026*a,6,m);g.pole(f.p,f.p.lerp(f.q,0.327),0.08*a,0.002,5,M::glow(0xffffca,3.2));},
   3=>g.ring(f.p+Z*0.07,Z,0.26+t*1.18,0.028*a+0.002,m),
   _=>{let mut rng=super::ue_anim::RandomStream::new(f.life as i32*113);let n=if f.kind==2{27}else{7};
    for _ in 0..n{let v=rng.unit_vector();let speed=0.48+rng.fraction()*1.30;
     let p=f.p+v*(speed*t)+Z*(0.94*t-t*t*0.81);
     g.pole(p,p+v*(0.17*a),0.03*a,0.002,4,m);
    }
   }
  }
 }
}
pub fn draw(g:&mut Geo,s:&Scene,b:&Sim,a:&Assets,t:f32,cam:V){
 g.clear();architecture::parts(g,s,a,Some(b),t);
 if cam.dist(b.pos+Z*1.39)>0.725{hero::draw(g,s,b,t);}
 for (i,(item,state))in s.items.iter().zip(&b.entities).enumerate(){
  if !state.active||state.p.range(b.pos)>145.{continue}
  let p=state.p;let time=t+i as f32*2.07;let id=Transform::at(p,time*0.31);
  let bright=M::glow(GOLD,2.5);let rim=M::metal(0xc69d51);
  if item.kind==Kind::Relay{shrine(g,s,id,state.done,time,b.shot.is_none());continue}
  if state.done&&item.kind!=Kind::Exit&&item.kind!=Kind::Fire{continue}
  match item.kind{
   Kind::Drone|Kind::Warden|Kind::Boss=>warden(g,state,time,item.kind==Kind::Drone,item.kind==Kind::Boss),
   Kind::Exit=>{
    let mid=p+Z*1.8;
    g.ring(mid,Y,1.823,0.118,rim);g.ring(mid,Y,1.678,0.034,bright);
    g.ring(mid,Y,1.91,0.024,M::glow(s.accent,2.13));
    for i in 0..18{let theta=i as f32*TAU/18.+time*0.2;
     let d=X*theta.cos()+Z*theta.sin();let v=mid+d*1.81;gem(g,v,theta,0.085,0.21,bright);
    }
    g.cylinder(p-Z*0.11,2.02,0.147,24,rim);g.ring(p+Z*0.063,Z,1.96,0.022,bright);
   },
   Kind::Relic|Kind::Crystal=>{
    let blue=item.kind==Kind::Crystal;let lamp=if blue{M::glow(0x79cfff,3.1)}else{bright};
    let q=p+Z*(1.077+0.10*(time*2.12).sin());
    let t=Transform::at(q,time*1.16);
    gem(g,q,time*0.71,0.168,0.45,lamp);diamond(g,t,0.487,0.035,rim);
    g.ring(p+Z*0.063,Z,0.46,0.015,lamp);
    g.torus(t.roll(0.6),0.265,0.009,17,4,lamp);
    for k in 0..9{let a=k as f32*2.4+time;let f=(time*0.33+0.37*k as f32).fract();
     glint(g,p+forward(a)*(0.22+f*0.32)+Z*(0.26+f*1.61),0.058*(f*PI).sin(),b.yaw,lamp);
    }
   },
   Kind::Fire=>{let m=M::glow(0xff3d14,2.3);g.ring(p+Z*0.109,Z,item.radius,0.058,m);
    for k in 0..20{let a=k as f32*2.4;let q=p+forward(a)*((k as f32*0.713).fract().sqrt()*item.radius*0.92);
     g.pole(q,q+Z*(0.43+0.248*(time*3.+a).sin()),0.1,0.003,5,m);}
   },
   Kind::Camp|Kind::Heal|Kind::Pad=>{
    let m=M::glow(if item.kind==Kind::Heal{0x58fca8}else{s.accent},1.54);
    g.cylinder(p-Z*0.039,0.643,0.122,12,M::flat(0x425267));
    for k in 0..3{let f=(time*0.67+k as f32*0.33).fract();
     g.ring(p+Z*(0.1+f*0.59),Z,0.56-f*0.09,0.017,m);
    }
    if item.kind==Kind::Heal{for a in [v(0.12,0.13,0.62),v(0.62,0.13,0.12)]{g.cube(id.shift(Z*1.054),a,m);}}
    if item.kind==Kind::Camp{architecture::lantern(g,id,1.7,s.accent);}
   },
   _=>{}
  }
 }
 effects(g,b);
 let mut rng=Rng(s.seed^144);
 for _ in 0..144{
  let q=rng.disk()*25.;let f=rng.range(0.,TAU);let sp=rng.range(0.43,1.22);
  let p=b.pos+q+Z*(f*0.74+0.58*(f+t*sp).sin())+forward(f+t*0.21)*0.5;
  let r=rng.range(0.007,0.027);
  let m=M::glow(if s.sky==Sky::Night{0x4dffe7}else{0xffdf80},(f+t*1.2).sin()+1.51);
  glint(g,p,r,b.yaw,m);
 }
 for k in 0..15{
  let k=k as f32;let a=t*0.092+k*0.037;
  let p=forward(a)*rng.range(26.,49.)+Z*(14.+(k*4.5+t*0.58).sin()*2.);
  let wing=forward(a);let dir=right(a);let h=(t*5.9+k*2.).sin()*0.235;
  for side in [-1.,1.]{let q=p+wing*side*0.41+Z*(0.14+h);g.tri(p-dir*0.21,p+dir*0.213,q,M::flat(0x3d3943));g.tri(q-dir*0.21,p+dir*0.078,q+wing*0.21*side-Z*0.11,M::flat(0x342d3b));}
 }
 if s.weather>0.01{
  for _ in 0..(1100.*s.weather)as usize{
   let f=rng.u();let snow=s.biome==Biome::Frost;let sp=if snow{0.14}else{0.94};
   let p=b.pos+rng.disk()*14.+Z*(13.*(f-t*sp).rem_euclid(1.)-2.)+X*(t*0.72+f*132.).sin();
   if snow{glint(g,p,0.035,b.yaw,M::glow(0xd2e5fc,0.8));}else{g.tri(p+X*0.006,p-X*0.006,p+Z*0.29+X*0.06,M::flat(0x7d98ae));}
  }
 }
}
