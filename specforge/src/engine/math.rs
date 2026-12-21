//! World units: metres, +Z up, heading zero looks toward +Y. Column-major GPU matrices.
use std::ops::{Add,AddAssign,Sub,SubAssign,Neg,Mul,MulAssign,Div};
#[repr(C)]
#[derive(Copy,Clone,Debug,Default,PartialEq)]
pub struct V {pub x:f32,pub y:f32,pub z:f32}
#[inline] pub const fn v(x:f32,y:f32,z:f32)->V{V{x,y,z}}
pub const X:V=v(1.,0.,0.);
pub const Y:V=v(0.,1.,0.);
pub const Z:V=v(0.,0.,1.);
pub const O:V=v(0.,0.,0.);
impl V{
 pub fn arr(self)->[f32;3]{[self.x,self.y,self.z]}
 pub fn from(a:[f32;3])->Self{v(a[0],a[1],a[2])}
 pub fn dot(self,b:Self)->f32{self.x*b.x+self.y*b.y+self.z*b.z}
 pub fn cross(self,b:Self)->Self{v(self.y*b.z-self.z*b.y,self.z*b.x-self.x*b.z,self.x*b.y-self.y*b.x)}
 pub fn len2(self)->f32{self.dot(self)}
 pub fn len(self)->f32{self.len2().sqrt()}
 pub fn norm(self)->Self{let d=self.len();if d<1e-7{O}else{self/d}}
 pub fn flat(self)->Self{v(self.x,self.y,0.)}
 pub fn dist(self,b:Self)->f32{(self-b).len()}
 pub fn range(self,b:Self)->f32{(self-b).flat().len()}
 pub fn lerp(self,b:Self,t:f32)->Self{self+(b-self)*t}
 pub fn az(self)->f32{self.x.atan2(self.y)}
 pub fn rotate(self,a:f32)->Self{let (s,c)=a.sin_cos();v(self.x*c+self.y*s,self.y*c-self.x*s,self.z)}
 pub fn finite(self)->bool{self.x.is_finite()&&self.y.is_finite()&&self.z.is_finite()}
 pub fn abs(self)->Self{v(self.x.abs(),self.y.abs(),self.z.abs())}
 pub fn min(self,r:Self)->Self{v(self.x.min(r.x),self.y.min(r.y),self.z.min(r.z))}
 pub fn max(self,r:Self)->Self{v(self.x.max(r.x),self.y.max(r.y),self.z.max(r.z))}
}
impl Add for V{type Output=Self;fn add(self,b:Self)->Self{v(self.x+b.x,self.y+b.y,self.z+b.z)}}
impl Sub for V{type Output=Self;fn sub(self,b:Self)->Self{v(self.x-b.x,self.y-b.y,self.z-b.z)}}
impl Mul<f32> for V{type Output=Self;fn mul(self,b:f32)->Self{v(self.x*b,self.y*b,self.z*b)}}
impl Mul for V{type Output=Self;fn mul(self,b:Self)->Self{v(self.x*b.x,self.y*b.y,self.z*b.z)}}
impl Div<f32> for V{type Output=Self;fn div(self,b:f32)->Self{self*(1./b)}}
impl Neg for V{type Output=Self;fn neg(self)->Self{self*(-1.)}}
impl AddAssign for V{fn add_assign(&mut self,r:Self){*self=*self+r}}
impl SubAssign for V{fn sub_assign(&mut self,r:Self){*self=*self-r}}
impl MulAssign<f32> for V{fn mul_assign(&mut self,r:f32){*self=*self*r}}
// Native sincosf and the WASM implementation can differ by one float ULP.
// Round only once at the f32 boundary used by physics, steering and patrols.
#[inline]
fn heading(a:f32)->(f32,f32){
 let (s,c)=f64::from(a).sin_cos();
 (s as f32,c as f32)
}
pub fn forward(a:f32)->V {let (s,c)=heading(a);v(s,c,0.)}
pub fn right(a:f32)->V{let (s,c)=heading(a);v(c,-s,0.)}
pub fn wrap(a:f32)->f32{use std::f32::consts::{PI,TAU};(a+PI).rem_euclid(TAU)-PI}
pub fn mix(a:f32,b:f32,t:f32)->f32{a+(b-a)*t}
pub fn smooth(a:f32,b:f32,x:f32)->f32{let t=((x-a)/(b-a)).clamp(0.,1.);t*t*(3.-2.*t)}
#[derive(Copy,Clone,Debug)]
pub struct Transform{pub p:V,pub x:V,pub y:V,pub z:V}
impl Transform{
 pub fn at(p:V,a:f32)->Self{Self{p,x:right(a),y:forward(a),z:Z}}
 pub fn axis(p:V,n:V)->Self{let z=n.norm();let x=if z.z.abs()>0.96{Y.cross(z)}else{Z.cross(z)}.norm(); Self{p,x,y:z.cross(x),z}}
 pub fn point(self,b:V)->V{self.p+self.vector(b)}
 pub fn vector(self,b:V)->V{self.x*b.x+self.y*b.y+self.z*b.z}
 pub fn local(self,p:V)->V{let a=p-self.p;v(a.dot(self.x),a.dot(self.y),a.dot(self.z))}
 pub fn shift(self,p:V)->Self{Self{p:self.point(p),..self}}
 pub fn pitch(self,a:f32)->Self{let (s,c)=a.sin_cos();Self{y:self.y*c+self.z*s,z:self.z*c-self.y*s,..self}}
 pub fn roll(self,a:f32)->Self{let (s,c)=a.sin_cos();Self{x:self.x*c+self.z*s,z:self.z*c-self.x*s,..self}}
 pub fn yaw(self,a:f32)->Self{Self{x:self.vector(right(a)),y:self.vector(forward(a)),..self}}
 pub fn compose(self,r:Self)->Self{Self{p:self.point(r.p),x:self.vector(r.x),y:self.vector(r.y),z:self.vector(r.z)}}
}
pub type Mat=[f32;16];
pub fn view(eye:V,dir:V,up:V)->Mat{let n=(-dir).norm();let x=up.cross(n).norm();let y=n.cross(x);
 [x.x,y.x,n.x,0.,x.y,y.y,n.y,0.,x.z,y.z,n.z,0.,-x.dot(eye),-y.dot(eye),-n.dot(eye),1.]}
pub fn perspective(fov:f32,aspect:f32,near:f32,far:f32)->Mat{
 let c=1./(fov*0.5).tan(); let d=1./(near-far);
 [c/aspect,0.,0.,0., 0.,c,0.,0., 0.,0.,(far+near)*d,-1., 0.,0.,(2.*far*near)*d,0.]
}
pub fn ortho(half:f32,near:f32,far:f32)->Mat{
 [1./half,0.,0.,0.,0.,1./half,0.,0.,0.,0.,-2./(far-near),0.,0.,0.,-(far+near)/(far-near),1.]
}
pub fn mul(a:&Mat,b:&Mat)->Mat{std::array::from_fn(|i|{let x=i%4;let y=i-x;a[x]*b[y]+a[x+4]*b[y+1]+a[x+8]*b[y+2]+a[x+12]*b[y+3]})}
pub fn clip(m:&Mat,p:V)->[f32;4]{std::array::from_fn(|i|m[i]*p.x+m[4+i]*p.y+m[8+i]*p.z+m[12+i])}
pub fn rgb(hex:u32)->V{v((hex>>16&255) as f32,(hex>>8&255) as f32,(hex&255)as f32)/255.}
pub fn hex(c:V)->u32{let n=|v:f32|(v*255.+0.5).clamp(0.,255.)as u32;(n(c.x)<<16)|(n(c.y)<<8)|n(c.z)}
pub fn tint(c:u32,f:f32)->u32{hex(rgb(c)*f)}
pub fn blend(a:u32,b:u32,t:f32)->u32{hex(rgb(a).lerp(rgb(b),t))}
pub fn hash(mut x:u32)->u32{x^=x>>16;x=x.wrapping_mul(0x7feb352d);x^=x>>15;x=x.wrapping_mul(0x846ca68b);x^(x>>16)}
pub struct Rng(pub u32);
impl Rng{
 pub fn next(&mut self)->u32{self.0=self.0.wrapping_add(0x9e3779b9);hash(self.0)}
 pub fn u(&mut self)->f32{(self.next()>>8)as f32/16777216.}
 pub fn range(&mut self,a:f32,b:f32)->f32{mix(a,b,self.u())}
 pub fn disk(&mut self)->V{forward(self.u()*std::f32::consts::TAU)*self.u().sqrt()}
 pub fn dir(&mut self)->V{v(self.u()-0.5,self.u()-0.5,self.u()-0.5).norm()}
}
pub fn noise(x:f32,y:f32,seed:u32)->f32{
 let i=x.floor()as i32;let j=y.floor() as i32;
 let (u,v)=(smooth(0.,1.,x-x.floor()),smooth(0.,1.,y-y.floor()));
 let h=|p:i32,q:i32|((hash((p as u32).wrapping_mul(172929)^((q as u32).wrapping_mul(239017))^seed)>>8) as f32)/8388608.-1.;
 mix(mix(h(i,j),h(i+1,j),u),mix(h(i,j+1),h(i+1,j+1),u),v)
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn rigid_inverse(){let a=Transform::at(v(3.,-4.,12.),1.37).pitch(-0.42).roll(0.1);let p=v(0.5,-2.,4.);assert!(a.local(a.point(p)).dist(p)<0.00001);}
 #[test]fn center_projection(){let p=v(4.,-2.,0.);let d=v(-0.1,1.,-0.2).norm();let m=mul(&perspective(1.,1.6,0.1,150.),&view(p,d,Z));let q=clip(&m,p+d*43.);assert!(q[0].abs()<1e-4&&q[1].abs()<1e-4&&q[3]>q[2]);}
}
