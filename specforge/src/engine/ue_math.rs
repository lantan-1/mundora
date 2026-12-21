// Copyright Epic Games, Inc. All Rights Reserved.
// Use of this file is governed by the Unreal Engine End User License Agreement in LICENSE.txt (https://www.unrealengine.com/eula), unless a custom license from Epic governs your use.
//! Small Rust ports from UE 5.9.0, commit 3eff6772. Local vector types, metres for distances.
//! Public angle helpers intentionally retain UE's degree conventions at the boundary.
use super::math::{v,V};
// Runtime/Core/Public/Math/Rotator.h: TRotator::ClampAxis and NormalizeAxis.
pub fn clamp_axis(a:f32)->f32{let q=a%360.;if q<0.{q+360.}else{q}}
pub fn normalize_axis(a:f32)->f32{let q=clamp_axis(a);if q>180.{q-360.}else{q}}
// Runtime/Core/Private/Math/UnrealMath.cpp: FMath::FixedTurn, including the 180 degree tie.
pub fn fixed_turn(current:f32,desired:f32,delta:f32)->f32{
 let a=clamp_axis(current);let b=clamp_axis(desired);
 if delta==0.{return a}if delta>=360.{return b}
 let step=delta.abs();
 let d=if a>b{if a-b<180.{-(a-b).min(step)}else{(b+360.-a).min(step)}}
 else if b-a<180.{(b-a).min(step)}else{-(a+360.-b).min(step)};
 clamp_axis(a+d)
}
// Runtime/Core/Public/Math/Box.h: TBox::GetClosestPointTo, GetExtent, ComputeSquaredDistanceToBox.
#[derive(Clone,Copy,Debug)]
pub struct Box3{pub min:V,pub max:V}
impl Box3{
 pub fn closest(self,p:V)->V{p.max(self.min).min(self.max)}
 pub fn extent(self)->V{(self.max-self.min)*0.5}
 pub fn center(self)->V{(self.max+self.min)*0.5}
 pub fn distance2(self,other:Self)->f32{((self.center()-other.center()).abs()-(self.extent()+other.extent())).max(v(0.,0.,0.)).len2()}
}
// Runtime/Engine/Private/Components/CharacterMovementComponent.cpp:
// UCharacterMovementComponent::NewFallVelocity and GetMaxJumpHeight.
pub fn fall_velocity(initial:V,gravity:V,dt:f32,terminal:f32)->V{
 if dt<=0.{return initial}
 let result=initial+gravity*dt;let cap=terminal.abs();
 if result.len2()>cap*cap{let dir=gravity.norm();let speed=result.dot(dir);if speed>cap{return result-dir*speed+dir*cap}}
 result
}
pub fn jump_height(velocity:f32,gravity_z:f32)->f32{if gravity_z.abs()>0.0001{velocity*velocity/(-2.*gravity_z)}else{0.}}
// Runtime/Engine/Private/GameFramework/SpringArmComponent.cpp: camera offset and BlendLocations.
pub fn arm(origin:V,direction:V,distance:f32,world_socket_offset:V)->V{origin-direction*distance+world_socket_offset}
pub fn blend_locations(desired:V,hit:V,blocked:bool)->V{if blocked{hit}else{desired}}
#[cfg(test)]mod tests{
 use super::*;use super::super::math::*;
 #[test]fn rotator_wraps_and_ties(){assert_eq!(normalize_axis(-180.),180.);assert_eq!(clamp_axis(-720.),0.);assert_eq!(fixed_turn(358.,2.,3.),1.);assert_eq!(fixed_turn(0.,180.,5.),355.);assert_eq!(fixed_turn(180.,0.,5.),185.);assert_eq!(fixed_turn(3.,91.,360.),91.);}
 #[test]fn gravity_keeps_lateral_speed(){let v0=X*22.+Y*7.-Z*56.;let r=fall_velocity(v0,-Z*21.8,0.1,42.);assert_eq!(r.flat(),v0.flat());assert!((r.z+42.).abs()<1.0e-5);assert_eq!(fall_velocity(v0,-Z,0.,2.),v0);assert_eq!(jump_height(10.,-20.),2.5);assert_eq!(jump_height(10.,0.),0.);}
 #[test]fn box_distance(){let a=Box3{min:O,max:v(1.,2.,3.)};let b=Box3{min:v(4.,6.,2.),max:v(5.,7.,4.)};assert_eq!(a.distance2(b),25.);assert_eq!(a.closest(v(-1.,0.5,5.)),v(0.,0.5,3.));}
 #[test]fn spring_socket(){let p=arm(Z,Y,5.,X);assert_eq!(p,v(1.,-5.,1.));assert_eq!(blend_locations(p,O,false),p);assert_eq!(blend_locations(p,O,true),O);}
}

// Runtime/Core/Public/Math/ScaleRotationTranslationMatrix.h. UE asset space is
// X forward, Y right and Z up. Convert to runtime axes only after composition.
pub fn scale_rotation_translation(origin:V,rot:V,scale:V)->super::math::Transform{
 let(sp,cp)=rot.x.to_radians().sin_cos();let(sy,cy)=rot.y.to_radians().sin_cos();let(sr,cr)=rot.z.to_radians().sin_cos();
 super::math::Transform{p:origin,x:v(cp*cy,cp*sy,sp)*scale.x,
 y:v(sr*sp*cy-cr*sy,sr*sp*sy+cr*cy,-sr*cp)*scale.y,
 z:v(-(cr*sp*cy+sr*sy),cy*sr-cr*sp*sy,cr*cp)*scale.z}
}
pub fn centimeters(p:V)->V{v(p.y,p.x,p.z)*0.01}
pub fn world_matrix(t:super::math::Transform)->super::math::Transform{
 super::math::Transform{p:centimeters(t.p),x:centimeters(t.x),y:centimeters(t.y),z:centimeters(t.z)}
}
#[cfg(test)]mod placement_tests{
 use super::*;use super::super::math::*;
 #[test]fn ue_centimeters_heading_and_signed_scale(){
  let t=world_matrix(scale_rotation_translation(v(100.,-300.,250.),v(0.,90.,0.),v(2.,-1.,1.)));
  assert_eq!(t.p,v(-3.,1.,2.5));
  assert!(t.point(X*100.).dist(v(-1.,1.,2.5))<1e-5);
  assert!(t.point(Y*100.).dist(v(-3.,2.,2.5))<1e-5);
  let a=world_matrix(scale_rotation_translation(O,v(90.,0.,0.),v(1.,1.,1.)));assert!(a.point(X*100.).dist(Z)<1e-5);
 }
}

