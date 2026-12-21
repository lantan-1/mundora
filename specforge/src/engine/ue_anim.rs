// Copyright Epic Games, Inc. All Rights Reserved.
// Use of this file is governed by the Unreal Engine End User License Agreement in LICENSE.txt (https://www.unrealengine.com/eula), unless a custom license from Epic governs your use.
//! Focused scalar f32 ports of runtime math from the 5.9.0-release source branch.
use super::math::*;
// Core/Public/Math/RandomStream.h. Integer wraparound is part of the serialized seed contract.
#[derive(Clone,Copy)]
pub struct RandomStream{initial:u32,seed:u32}
impl RandomStream{
 pub fn new(seed:i32)->Self{Self{initial:seed as u32,seed:seed as u32}}
 pub fn reset(&mut self){self.seed=self.initial;}
 pub fn unsigned(&mut self)->u32{self.seed=self.seed.wrapping_mul(196314165).wrapping_add(907633515);self.seed}
 pub fn fraction(&mut self)->f32{f32::from_bits(0x3f800000|(self.unsigned()>>9))-1.}
 pub fn helper(&mut self,n:i32)->i32{if n>0{(self.fraction()*n as f32)as i32}else{0}}
 pub fn unit_vector(&mut self)->V{loop{let p=v(self.fraction(),self.fraction(),self.fraction())*2.-v(1.,1.,1.);if (0.0001..=1.).contains(&p.len2()){return p.norm()}}}
}
// Core/Public/Math/Quat.h and Core/Private/Math/UnrealMath.cpp.
#[derive(Debug,Clone,Copy,PartialEq)]
pub struct Quat{pub xyz:V,pub w:f32}
impl Quat{
 pub const ID:Self=Self{xyz:O,w:1.};
 // Runtime/Core/Public/Math/Quat.h: TQuat(TMatrix). Rows are the three transformed axes.
 pub fn from_axes(x:V,y:V,z:V)->Self{
  if [x,y,z].iter().any(|p|!p.finite()||(p.len2()-1.).abs()>1e-4){return Self::ID}
  let m=[x.arr(),y.arr(),z.arr()];let trace=x.x+y.y+z.z;
  if trace>0.{
   let root=(trace+1.).sqrt();let k=0.5/root;
   Self{xyz:v(y.z-z.y,z.x-x.z,x.y-y.x)*k,w:0.5*root}
  }else{
   let mut i=usize::from(y.y>x.x);if z.z>m[i][i]{i=2}
   let j=(i+1)%3;let k=(i+2)%3;
   let root=(1.+m[i][i]-m[j][j]-m[k][k]).sqrt();let scale=0.5/root;
   let mut q=[0.;3];q[i]=0.5*root;q[j]=(m[i][j]+m[j][i])*scale;q[k]=(m[i][k]+m[k][i])*scale;
   Self{xyz:V::from(q),w:(m[j][k]-m[k][j])*scale}
  }
 }
 pub fn axis(axis:V,angle:f32)->Self{let(si,co)=(angle*0.5).sin_cos();Self{xyz:axis.norm()*si,w:co}}
 pub fn inverse(self)->Self{Self{xyz:-self.xyz,w:self.w}}
 pub fn dot(self,b:Self)->f32{self.xyz.dot(b.xyz)+self.w*b.w}
 pub fn normalized(self)->Self{let d=self.dot(self);if d<1e-8||!d.is_finite(){return Self::ID}let f=1./d.sqrt();Self{xyz:self.xyz*f,w:self.w*f}}
 pub fn rotate(self,p:V)->V{let t=self.xyz.cross(p)*2.;p+t*self.w+self.xyz.cross(t)}
 pub fn unrotate(self,p:V)->V{self.inverse().rotate(p)}
 pub fn compose(self,q:Self)->Self{Self{w:self.w*q.w-self.xyz.dot(q.xyz),xyz:q.xyz*self.w+self.xyz*q.w+self.xyz.cross(q.xyz)}}
 pub fn slerp(self,q:Self,t:f32)->Self{
  let d=self.dot(q);let mut a=1.-t;let mut b=if d<0.{-t}else{t};
  if d.abs()<0.9999{let omega=d.abs().acos();let inv=1./omega.sin();a=(a*omega).sin()*inv;b=(b*omega).sin()*inv;}
  Self{xyz:self.xyz*a+q.xyz*b,w:self.w*a+q.w*b}.normalized()
 }
}
// Core/Public/Math/TransformNonVectorized.h. Component multiplication here is for non-negative scales.
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Pose{pub q:Quat,pub p:V,pub scale:V}
impl Pose{
 pub const ID:Self=Self{q:Quat::ID,p:O,scale:v(1.,1.,1.)};
 pub fn position(self,p:V)->V{self.q.rotate(p*self.scale)+self.p}
 pub fn inverse_position(self,p:V)->V{let safe=|n:f32|if n.abs()<=1e-8{0.}else{1./n};self.q.unrotate(p-self.p)*v(safe(self.scale.x),safe(self.scale.y),safe(self.scale.z))}
 pub fn child(self,local:Self)->Self{Self{q:self.q.compose(local.q).normalized(),p:self.position(local.p),scale:local.scale*self.scale}}
 pub fn blend(self,b:Self,alpha:f32)->Self{Self{p:self.p.lerp(b.p,alpha),q:self.q.slerp(b.q,alpha),scale:self.scale.lerp(b.scale,alpha)}}
}
// Runtime/AnimationCore/Private/TwoBoneIK.cpp. Position-only overload, including reach clamping.
pub fn two_bone(root:V,target:V,effector:V,mut upper:f32,mut lower:f32,stretch:Option<(f32,f32)>)->(V,V){
 let delta=effector-root;let mut d=delta.len();let mut reach=upper+lower;
 let axis=if d<0.0001{d=0.0001;X}else{delta/d};
 let pole=target-root;let bend=if pole.len2()<1e-8{Y}else if axis.cross(pole).len2()<1e-8{
  let abs=axis.abs();let basis=if abs.z>abs.x&&abs.z>abs.y{X}else{Z};(basis-axis*axis.dot(basis)).norm().cross(axis)
 }else{(pole-axis*axis.dot(pole)).norm()};
 if let Some((start,max))=stretch{
  if max-start>1e-4&&reach>1e-4{let factor=(max-1.)*((d/reach-start)/(max-start)).clamp(0.,1.);
   if factor>0.0001{upper*=1.+factor;lower*=1.+factor;reach*=1.+factor;}
  }
 }
 if d>=reach{return(root+axis*upper,root+axis*reach)}
 let denom=2.*upper*d;let cos=if denom==0.{0.}else{(upper*upper+d*d-lower*lower)/denom};
 let height=upper*cos.clamp(-1.,1.).acos().sin();
 let proj=(upper*upper-height*height).max(0.).sqrt();
 (root+axis*if cos<0.{-proj}else{proj}+bend*height,effector)
}
// Runtime/Engine/Private/Curves/CurveEvaluation.cpp · FRichCurveKey pairs.
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum Interpolation{Step,Linear,Cubic}
#[derive(Clone,Copy,Debug,Default)]
pub struct Key{
 pub time:f32,pub value:f32,pub arrive:f32,pub leave:f32,
 pub arrive_weight:Option<f32>,pub leave_weight:Option<f32>,
}
pub fn eval_keys(a:Key,b:Key,t:f32,mode:Interpolation)->f32{
 let span=b.time-a.time;if span<=0.{return a.value}
 let u=(t-a.time)/span;
 match mode{
  Interpolation::Step=>if t<b.time{a.value}else{b.value},
  Interpolation::Linear=>mix(a.value,b.value,u),
  Interpolation::Cubic=>{
   if a.leave_weight.is_some()||b.arrive_weight.is_some(){return super::ue_curve::weighted(a,b,t)}
   let p=a.value+a.leave*span*(1./3.);let q=b.value-b.arrive*span*(1./3.);
   let mid=mix(p,q,u);mix(mix(mix(a.value,p,u),mid,u),mix(mid,mix(q,b.value,u),u),u)
  }
 }
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn stream_seed_and_reset(){let mut r=RandomStream::new(0);assert_eq!(r.unsigned(),907633515);r.reset();let f=r.fraction();assert_eq!(f.to_bits(),(f32::from_bits(0x3f800000|(907633515>>9))-1.).to_bits());for _ in 0..100{assert!((r.unit_vector().len()-1.).abs()<1e-5);assert!((0..7).contains(&r.helper(7)))}}
 #[test]fn recover_quaternion_from_frame(){
  for axis in [X,Y,Z,(Y+X-Z).norm()] {for a in [-3.14,-2.3,-0.71,0.,1.4,3.14]{
   let q=Quat::axis(axis,a);let r=Quat::from_axes(q.rotate(X),q.rotate(Y),q.rotate(Z));
   assert!((q.dot(r).abs()-1.).abs()<1e-5);
  }}
  assert_eq!(Quat::from_axes(O,Y,Z),Quat::ID);
 }
 #[test]fn pose_non_uniform_roundtrip(){let a=Pose{q:Quat::axis(Z,1.22),p:v(1.,-2.,3.),scale:v(0.25,3.,1.5)};let p=v(3.,12.,1.);assert!(a.inverse_position(a.position(p)).dist(p)<1e-4);assert!(a.child(Pose::ID).position(p).dist(a.position(p))<1e-4);}
 #[test]fn slerp_short_arc(){let a=Quat::axis(Z,350f32.to_radians());let b=Quat::axis(Z,10f32.to_radians());assert!(a.slerp(b,0.5).rotate(X).dist(X)<0.0001)}
 #[test]fn limbs_limit_stretch_and_degeneracy(){
  let(j,p)=two_bone(O,X,Y*3.,1.,1.,None);assert_eq!(j,Y);assert_eq!(p,Y*2.);
  let(j,p)=two_bone(O,X,Y*3.,1.,1.,Some((0.9,1.2)));assert!(p.dist(Y*2.4)<0.0001&&j.dist(Y*1.2)<0.0001);
  let(j,p)=two_bone(O,Y,Y,1.,1.,None);assert!(j.finite()&&(j.len()-1.).abs()<1e-4&&((j-p).len()-1.).abs()<1e-4);
  assert!(two_bone(O,O,O,1.,1.,None).0.finite());
 }
 #[test]fn curve_endpoints_tangents(){let a=Key{time:0.,value:1.,..Key::default()};let b=Key{time:2.,value:9.,..Key::default()};assert_eq!(eval_keys(a,b,0.5,Interpolation::Cubic),2.25);assert_eq!(eval_keys(a,b,0.5,Interpolation::Step),1.);assert_eq!(eval_keys(a,b,0.5,Interpolation::Linear),3.);}
}
