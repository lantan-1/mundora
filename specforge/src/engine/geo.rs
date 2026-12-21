//! Shared scene geometry submitted to OpenGL 3.3 and WebGL 2.
//! Exactly 40 bytes per vertex. Colors and material parameters are normalized bytes.
use super::{math::*,spec::Material as M};
use crate::geometry::Mesh;
use std::f32::consts::{PI,TAU};
#[repr(C)]#[derive(Clone,Copy,Debug)]
pub struct Vertex{pub p:V,pub n:V,pub uv:[f32;2],pub color:[u8;4],pub params:[u8;4]}
const _:()=assert!(std::mem::size_of::<Vertex>()==40);
impl Vertex{
 pub fn new(p:V,n:V,uv:[f32;2],m:M)->Self{
  let byte=|f:f32|(f*255.+0.5).clamp(0.,255.)as u8;
  Self{p,n,uv,color:[(m.color>>16)as u8,(m.color>>8)as u8,m.color as u8,255],params:[byte(m.rough),byte(m.metal),byte(m.glow*0.125),m.tex]}
 }
 pub fn shade(mut self,ao:f32)->Self{self.color[3]=(ao*255.).clamp(0.,255.)as u8;self}
}
#[derive(Default)]
pub struct Geo{pub verts:Vec<Vertex>,pub idx:Vec<u32>,pub overflow:bool}
impl Geo{
 pub fn clear(&mut self){self.verts.clear();self.idx.clear();self.overflow=false;}
 pub fn budget(&mut self,n:usize)->bool{if self.verts.len()+n>3_600_000||self.idx.len()>9_000_000{self.overflow=true;false}else{true}}
 pub fn tri(&mut self,a:V,b:V,c:V,m:M){
  let n=(b-a).cross(c-a).norm();
  self.facet([Vertex::new(a,n,[0.,0.],m),Vertex::new(b,n,[1.,0.],m),Vertex::new(c,n,[0.5,1.],m)]);
 }
 pub fn facet(&mut self,q:[Vertex;3]){if !self.budget(3){return}let b=self.verts.len()as u32;self.verts.extend(q);self.idx.extend([b,b+1,b+2])}
 pub fn quad(&mut self,q:[Vertex;4]){if !self.budget(4){return}let b=self.verts.len()as u32;self.verts.extend(q);self.idx.extend([b,b+1,b+2,b,b+2,b+3]);}
 pub fn face(&mut self,a:V,b:V,c:V,d:V,m:M){
  let mut n=(b-a).cross(c-a).norm();if n.len2()<0.01{n=(c-a).cross(d-a).norm()}
  self.panel(a,b,c,d,n,m);
 }
 pub fn panel(&mut self,a:V,b:V,c:V,d:V,n:V,m:M){
  self.quad([Vertex::new(a,n,[0.,1.],m),Vertex::new(b,n,[1.,1.],m),Vertex::new(c,n,[1.,0.],m),Vertex::new(d,n,[0.,0.],m)]);
 }
 pub fn cube(&mut self,t:Transform,size:V,m:M){
  let a=t.x*(size.x*0.5);let b=t.y*(size.y*0.5);let c=t.z*(size.z*0.5);
  for(u,w,k,n)in [(a,b,c,t.z),(b,c,a,t.x),(c,a,b,t.y)]{for s in [1.,-1.]{
   let p=t.p+k*s;
   self.panel(p-u*s-w,p+u*s-w,p+u*s+w,p-u*s+w,n*s,m);
  }}
 }
 pub fn block(&mut self,p:V,size:V,a:f32,m:M){self.cube(Transform::at(p,a),size,m)}
 pub fn beam(&mut self,p:V,q:V,width:f32,depth:f32,m:M){let d=q-p;if d.len2()<1e-8{return}self.cube(Transform::axis((p+q)*0.5,d),v(width,depth,d.len()),m);}
 pub fn pole(&mut self,p:V,q:V,r:f32,top:f32,sides:usize,m:M){
  let d=q-p;if d.len2()<1e-9{return}let t=Transform::axis(p,d);self.frustum(t,v(r,r,d.len()),v(top,top,0.),sides,m);
 }
 pub fn cylinder(&mut self,p:V,r:f32,h:f32,k:usize,m:M){self.frustum(Transform::at(p,0.),v(r,r,h),v(r,r,0.),k,m)}
 pub fn frustum(&mut self,t:Transform,r:V,e:V,k:usize,m:M){
  let q=t.p+t.z*r.z;let mut a=t.p+t.x*r.x;let mut c=q+t.x*e.x;
  for i in 1..=k{
   let (sn,cs)=(TAU*i as f32/k as f32).sin_cos();
   let b=t.point(v(cs*r.x,sn*r.y,0.));let d=q+t.x*(cs*e.x)+t.y*(sn*e.y);
   if e.x==0.&&e.y==0.{self.tri(a,b,q,m)}else{self.face(a,b,d,c,m);self.tri(q,c,d,m);}
   self.tri(t.p,b,a,m);a=b;c=d;
  }
 }
 pub fn orb(&mut self,p:V,r:V,n:usize,m:M){self.ellipsoid(Transform::at(p,0.),r,n,m)}
 pub fn ellipsoid(&mut self,t:Transform,r:V,n:usize,m:M){
  let h=(n/2).max(3);if !self.budget((n+1)*(h+1)){return}let base=self.verts.len()as u32;
  let inv=v(1./r.x.max(0.0001),1./r.y.max(0.0001),1./r.z.max(0.0001));
  for j in 0..=h{let y=j as f32/h as f32;let (sz,cz)=((y-0.5)*PI).sin_cos();
   for i in 0..=n{let x=i as f32/n as f32;let(sn,cs)=(x*TAU).sin_cos();let a=v(cs*cz,sn*cz,sz);
    self.verts.push(Vertex::new(t.point(a*r),t.vector(a*inv).norm(),[x,1.-y],m));
    if j<h&&i<n{let o=base+(j*(n+1)+i)as u32;let next=o+(n+1)as u32;self.idx.extend([o,o+1,next+1,o,next+1,next]);}
   }
  }
 }
 pub fn torus(&mut self,t:Transform,radius:f32,thick:f32,n:usize,sides:usize,m:M){
  if !self.budget((n+1)*(sides+1)){return}let base=self.verts.len()as u32;
  for i in 0..=n{let u=i as f32/n as f32;let(a,b)=(TAU*u).sin_cos();let radial=t.x*b+t.y*a;
   for j in 0..=sides{let vv=j as f32/sides as f32;let(c,d)=(TAU*vv).sin_cos();let norm=radial*d+t.z*c;
    self.verts.push(Vertex::new(t.p+radial*radius+norm*thick,norm,[u,vv],m));
    if i<n&&j<sides{let q=base+(i*(sides+1)+j)as u32;let o=q+sides as u32+1;self.idx.extend([q,o,o+1,q,o+1,q+1]);}
   }
  }
 }
 pub fn ring(&mut self,p:V,axis:V,r:f32,w:f32,m:M){self.torus(Transform::axis(p,axis),r,w,40,5,m)}
 pub fn wedge(&mut self,t:Transform,size:V,m:M){
  let a=t.x*(size.x*0.5);let b=t.y*(size.y*0.5);let z=t.z*size.z;let p=t.p;
  self.face(p-a-b,p+a-b,p+a+b+z,p-a+b+z,m);
  self.face(p+a+b,p-a+b,p-a+b+z,p+a+b+z,m);
  self.tri(p-a-b,p-a+b+z,p-a+b,m);self.tri(p+a-b,p+a+b,p+a+b+z,m);
  self.face(p-a+b,p+a+b,p+a-b,p-a-b,m);
 }
 // Preserve the source pivot, signed scale and coordinate-system change.
 pub fn placed(&mut self,m:&Mesh,t:Transform,mat:M){
  self.placed_with(m,t,|_,_,p,n| (p,n,mat));
 }
 // One vertex per source instance, regardless of shared points or UV splits.
 pub fn placed_with(&mut self,m:&Mesh,t:Transform,mut attributes:impl FnMut(usize,usize,V,V)->(V,V,M)){
  if !self.budget(m.index.len()){return}
  let det=t.x.dot(t.y.cross(t.z));
  let normal=Transform{p:O,x:t.y.cross(t.z)/det,y:t.z.cross(t.x)/det,z:t.x.cross(t.y)/det};
  let base=self.verts.len()as u32;
  self.verts.reserve(m.index.len());
  self.idx.reserve(m.triangles.len()*3);
  for (i,&index)in m.index.iter().enumerate(){
   let j=index as usize;
   let (p,n,mat)=attributes(i,j,V::from(m.points[j]),V::from(m.normals[i]));
   self.verts.push(Vertex::new(t.point(p),normal.vector(n).norm(),m.uv[i],mat));
  }
  for &[i,j,k]in &m.triangles{let tri=if det<0.{[i,k,j]}else{[i,j,k]};self.idx.extend(tri.map(|x|x+base));}
 }
 pub fn imported(&mut self,m:&Mesh,t:Transform,size:V,mat:M){self.imported_with_bounds(m,m.bounds(),t,size,mat)}
 pub fn imported_with_bounds(&mut self,m:&Mesh,bounds:([f32;3],[f32;3]),t:Transform,size:V,mat:M){
  if !self.budget(m.index.len()){return}
  let(lo,hi)=bounds;let(lo,hi)=(V::from(lo),V::from(hi));let mid=(lo+hi)*0.5;
  let origin=v(mid.x,mid.y,lo.z);let dims=hi-lo;
  let f=|size:f32,dim:f32|if dim.abs()<1e-6{1.}else{size/dim};
  let sc=v(f(size.x,dims.x),f(size.y,dims.y),f(size.z,dims.z));
  let inv=v(1./sc.x,1./sc.y,1./sc.z);let base=self.verts.len() as u32;
  for(i,&index)in m.index.iter().enumerate(){
   let p=(V::from(m.points[index as usize])-origin)*sc;
   let n=t.vector(V::from(m.normals[i])*inv).norm();self.verts.push(Vertex::new(t.point(p),n,m.uv[i],mat));
  }
  for tri in &m.triangles{self.idx.extend(tri.map(|x|x+base));}
 }
 pub fn validate(&self)->Result<(),&'static str>{
  if self.overflow||self.idx.len()>9_000_000{return Err("场景超过本机几何预算")}
  if self.idx.len()%3!=0||self.idx.iter().any(|&i|i as usize>=self.verts.len()){return Err("三角形索引越界")}
  if self.verts.iter().any(|v|!v.p.finite()||!v.n.finite()||v.uv.iter().any(|a|!a.is_finite())){return Err("场景出现非有限值")}
  Ok(())
 }
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn primitives_valid(){let m=M::flat(0x33aacc);let mut g=Geo::default();g.block(O,v(1.,2.,3.),1.1,m);assert_eq!(g.idx.len(),36);g.orb(O,v(1.,1.,2.),14,m);g.ring(Y,X,2.,0.3,m);g.pole(O,Z,1.,0.,6,m);g.validate().unwrap();assert!(g.verts.iter().all(|a|a.n.len()>0.98));}
}
