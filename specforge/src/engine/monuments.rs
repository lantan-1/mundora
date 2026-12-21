//! Modular regional architecture and props. All elements are ordinary indexed geometry.
use super::{architecture::diamond,geo::Geo,math::*,spec::{Material as M,Scene}};
use std::f32::consts::PI;
const GOLD:u32=0xc78c38;
pub fn temple(g:&mut Geo,s:&Scene,t:Transform,d:V,m:M){
 let (w,b,h)=(d.x,d.y,d.z);let stone=m.style(15);let cap=M::metal(GOLD);let dark=M::flat(0x233641).style(14);
 let trim=M::glow(s.accent,1.3);
 for i in 0..8{let f=i as f32/8.;
  g.cube(t.shift(Z*h*(0.024+f*0.36)),v(w*(1.-f*0.31),b*(1.-f*0.31),h*0.047),stone.scale(0.77+f*0.26));
  if i%3==0{g.cube(t.shift(Z*h*(0.044+f*0.36)),v(w*(1.002-f*0.31),b*(1.002-f*0.31),h*0.005),cap);}
 }
 g.cube(t.shift(Z*h*0.527),v(w*0.61,b*0.54,h*0.36),stone);
 for face in [-1.,1.]{
  let a=t.shift(Y*b*0.287*face+Z*h*0.356);
  g.cube(a.shift(Z*h*0.14),v(w*0.20,b*0.046,h*0.28),dark);
  for j in -3i32..=3{if j==0{continue}let p=a.shift(X*w*j as f32*0.091);
   g.frustum(p,v(w*0.026,b*0.044,h*0.337),v(w*0.021,b*0.038,0.),10,stone.scale(1.15));
   for n in [0.0,0.055,0.268,0.315]{g.frustum(p.shift(Z*h*n),v(w*0.032,b*0.047,h*0.018),v(w*0.032,b*0.047,0.),10,cap);}
  }
  diamond(g,a.shift(Z*h*0.16+Y*b*0.035*face),w*0.047,w*0.004,trim);
 }
 for(z,x,y,dz,mat)in[(0.704,0.712,0.716,0.046,stone),(0.728,0.732,0.736,0.015,cap),(0.755,0.768,0.78,0.038,dark),(0.781,0.684,0.69,0.016,cap)]{g.cube(t.shift(Z*h*z),v(w*x,b*y,h*dz),mat);}
 g.frustum(t.shift(Z*h*0.784).yaw(PI*0.25),v(w*0.48,b*0.48,h*0.203),v(w*0.132,b*0.132,0.),4,stone.scale(0.95));
 g.cube(t.shift(Z*h*0.99),v(w*0.22,b*0.22,h*0.028),cap);g.pole(t.p+Z*h,t.p+Z*h*1.28,w*0.057,0.,6,cap);
 for side in [-1.,1.]{for way in [-1.,1.]{
  let q=t.shift(v(w*side*0.29,b*way*0.291,h*0.782));g.pole(q.p,q.p+Z*h*0.26,w*0.032,0.,6,cap);
  g.ring(q.p+Z*h*0.119,Z,w*0.033,w*0.0028,trim);
 }}
}
pub fn palm(g:&mut Geo,t:Transform,h:f32,col:u32,rng:&mut Rng){
 let at=|u:f32|t.point(v(h*(0.17*u-0.194*u*u),h*0.118*u*u,h*0.816*u));
 let bark=M::flat(0x714329).style(13);
 for j in 0..15{let f=j as f32/15.;let p=at(f);let q=at(f+1./15.);
  g.pole(p,q,h*(0.039-0.019*f),h*(0.032-0.015*f),7,bark.scale(if j%2==0{1.16}else{0.86}));
 }
 let top=at(1.);
 for i in 0..16{
  let turn=i as f32*2.4;let dir=forward(turn);let side=right(turn);
  let l=h*rng.range(0.219,0.357);let lift=if i<9{0.41}else{0.97};let droop=rng.range(0.41,0.97);
  let point=|u:f32|top+dir*l*u+Z*l*(u*lift-droop*u*u);
  let green=M::flat(tint(col,rng.range(0.69,1.29))).style(2);
  for j in 0..12{let f=j as f32/12.;let a=point(f);let b=point(f+1./12.);
   g.pole(a,b,h*0.0039,h*0.003,4,green.scale(1.16));
   for sign in [-1.,1.]{let tail=side*(l*sign*(PI*f).sin().sqrt()*0.196)+dir*l*0.125-Z*l*(0.026+0.11*f);
    g.tri(a,b,a+tail,green);g.tri(b,b+tail*0.81,a+tail,green.scale(0.91));
   }
  }
 }
 for j in 0..5{g.orb(top+forward(j as f32*2.4)*h*0.038-Z*h*0.027,v(0.026,0.026,0.037)*h,7,bark);}
}
pub fn brazier(g:&mut Geo,t:Transform,d:V,m:M){
 let r=d.x*0.5;let h=d.z;let stone=M::flat(0x362d36).style(3);
 g.frustum(t,v(r*0.73,r*0.73,h*0.12),v(r*0.67,r*0.67,0.),8,stone);
 g.frustum(t.shift(Z*h*0.12),v(r*0.44,r*0.44,h*0.44),v(r*0.33,r*0.33,0.),8,M::metal(GOLD));
 g.frustum(t.shift(Z*h*0.53),v(r*0.48,r*0.48,h*0.159),v(r,r,0.),10,stone);
 g.ring(t.p+Z*h*0.683,Z,r,r*0.058,M::metal(GOLD));
 for j in 0..11{
  let n=forward(j as f32*2.4);let p=t.p+n*r*0.49+Z*h*0.67;
  let q=t.p+n*r*0.18+Z*h*(0.846+0.164*(j as f32*1.817).sin());
  g.pole(p,q,r*0.34,0.,5,M::glow(m.color,2.6).style(17));
 }
 g.orb(t.p+Z*h*0.724,v(r*0.6,r*0.6,h*0.121),9,M::glow(0xffc862,3.9));
}
pub fn sail(g:&mut Geo,t:Transform,d:V,m:M){
 let (w,l,h)=(d.x,d.y,d.z);let wood=M::flat(0x623c2a).style(13);let rim=M::metal(0xe0af66);
 let edge=|side:f32,u:f32,a:f32|t.point(v(side*w*0.49*(1.-u*u)*(0.64+a*0.36),l*0.5*u,h*(0.071+0.101*u*u+0.126*a)));
 for i in 0..16{let u=i as f32/8.-1.;let v=u+0.125;
  for side in [-1.,1.]{g.face(edge(side,u,0.),edge(side,v,0.),edge(side,v,1.),edge(side,u,1.),wood);g.beam(edge(side,u,1.),edge(side,v,1.),w*0.042,w*0.052,rim);}
  g.face(edge(-1.,u,1.),edge(1.,u,1.),edge(1.,v,1.),edge(-1.,v,1.),wood.scale(1.32));
 }
 let mast=t.shift(Z*h*0.19);g.pole(mast.p,mast.p+Z*h*0.82,w*0.038,w*0.021,7,wood);
 for j in 0..9{let f=j as f32/9.;let q=|a:f32,sign:f32|t.point(v(w*sign*(0.72-0.45*a),l*0.098*(a*PI).sin(),h*(0.31+0.62*a)));
  g.face(q(f,-1.),q(f,1.),q(f+1./9.,1.),q(f+1./9.,-1.),if j==2||j==7{rim}else{m.style(6)});
 }
 for sign in [-1.,1.]{let a=t.point(v(0.,l*0.5*sign,h*0.3));g.beam(a,mast.p+Z*h*0.76,w*0.011,w*0.012,rim);}
 
}
