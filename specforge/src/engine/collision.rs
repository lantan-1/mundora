//! Continuous player motion uses a swept, sub-stepped vertical capsule footprint.
//! Static shapes are rotated in local space. Visual geometry never drives game state.
use super::{math::*,spec::*};
pub const RADIUS:f32=0.36;
pub const HEIGHT:f32=1.65;
pub const STEP:f32=0.39;
impl Piece{
 pub fn frame(&self)->Transform{Transform::at(self.p,self.yaw)}
 pub fn top(&self,p:V)->f32{
  if self.solid==Solid::Ramp{let local=self.frame().local(p);self.p.z+self.size.z*(0.5+local.y/self.size.y).clamp(0.,1.)}
  else{self.p.z+self.size.z}
 }
 pub fn push(&self,p:V,r:f32)->V{
  let t=self.frame();let d=t.local(p).flat();let h=self.size*0.5;
  if self.solid==Solid::Round{
   let len=d.len();let radius=h.x.max(h.y)+r;
   if len>=radius{return O}return t.vector(if len>0.00001{d*((radius-len)/len)}else{X*radius})
  }
  let close=super::ue_math::Box3{min:-h,max:h}.closest(d);let(ex,ey)=(close.x,close.y);
  let off=d-v(ex,ey,0.);let dd=off.len2();
  if dd>=r*r{return O}
  let axis=if dd>1e-10{off*(r/dd.sqrt()-1.)}
   else if h.x-d.x.abs()<h.y-d.y.abs(){X*((r+h.x-d.x.abs())*d.x.signum())}
   else{Y*((r+h.y-d.y.abs())*d.y.signum())};
  t.vector(axis)
 }
 pub fn hit_segment(&self,a:V,b:V,r:f32)->Option<f32>{
  let t=self.frame();let o=t.local(a);let d=t.local(b)-o;
  let h=self.size*0.5;let (mut near,mut far)=(0f32,1f32);
  for (x,dx,lo,hi) in [(o.x,d.x,-h.x-r,h.x+r),(o.y,d.y,-h.y-r,h.y+r),(o.z,d.z,-r,self.size.z+r)]{
   if dx.abs()<1e-6{if x<lo||x>hi{return None}}else{
    let(a,b)=((lo-x)/dx,(hi-x)/dx);near=near.max(a.min(b));far=far.min(a.max(b));if far<near{return None}
   }
  }
  if self.solid==Solid::Round{
   let q=o.flat();let v=d.flat();let radius=h.x.max(h.y)+r;
   let aa=v.len2();let bb=q.dot(v);let cc=q.len2()-radius*radius;
   if aa<1e-8{if cc>0.{return None}}else{let disc=bb*bb-aa*cc;if disc<0.{return None}let offset=disc.sqrt();
    near=near.max((-bb-offset)/aa);far=far.min((-bb+offset)/aa);}
  }
  if self.solid==Solid::Ramp{
   let k=self.size.z/self.size.y;
   let dist=o.z-(o.y+h.y)*k-r;
   let slope=d.z-d.y*k;
   if slope.abs()<1e-6{if dist>0.{return None}}else if slope<0.{near=near.max(-dist/slope)}else{far=far.min(-dist/slope)}
  }
  (far>=near).then_some(near)
 }
}
pub struct Space<'a>{pub scene:&'a Scene,pub gates:&'a[bool]}
impl Space<'_>{
 fn shapes(&self)->impl Iterator<Item=&Piece>+'_ {self.scene.pieces.iter().enumerate().filter_map(|(i,p)| (p.solid!=Solid::None&&!(p.solid==Solid::Gate&&self.gates[i])).then_some(p))}
 pub fn trace(&self,a:V,b:V,r:f32)->f32{
  self.shapes().filter_map(|s|s.hit_segment(a,b,r)).fold(1.,f32::min)
 }
 pub fn visible(&self,a:V,b:V)->bool{self.trace(a,b,0.04)>0.999}
 pub fn floor(&self,p:V,max_z:f32,r:f32)->f32{
  let mut z=self.scene.height(p);
  for q in self.shapes(){let top=q.top(p);if top<=max_z+1e-4&&top>z&&q.push(p,r).len2()>0.{z=top}}
  z
 }
 pub fn free(&self,p:V,r:f32)->bool{
  if p.flat().len()+r>=self.scene.extent{return false}
  self.shapes().all(|q|p.z+HEIGHT<=q.p.z||p.z+STEP>=q.top(p)||q.push(p,r).len2()<1e-8)
 }
 pub fn advance(&self,p:&mut V,vel:&mut V,on_ground:&mut bool,dt:f32,r:f32){
  let n=(vel.flat().len()*dt/(r*0.48)).ceil().clamp(1.,32.)as usize;
  let h=dt/n as f32;
  for _ in 0..n{
   let old=*p;*p+=vel.flat()*h;
   let step=if *on_ground{STEP}else{0.012};
   let limit=self.scene.extent-r-0.01;
   for _ in 0..3{
    if p.flat().len()>limit{let inward=-p.flat().norm();*p+=inward*(p.flat().len()-limit);*vel-=inward*vel.dot(inward).min(0.)}
    let mut fixed=true;
    for q in self.shapes(){
     if p.z+HEIGHT<=q.p.z+0.001||p.z+step>=q.top(*p)-0.001{continue}
     let delta=q.push(*p,r);if delta.len2()>1e-10{
      *p+=delta;let normal=delta.norm();*vel-=normal*vel.dot(normal).min(0.);fixed=false;
     }
    }
    if fixed{break}
   }
   let mut next_z=p.z+vel.z*h;
   for q in self.shapes(){
    if q.p.z>=old.z+HEIGHT-0.001&&next_z+HEIGHT>=q.p.z&&q.push(*p,r).len2()>0.{
     next_z=q.p.z-HEIGHT;vel.z=vel.z.min(0.);
    }
   }
   let ground=self.floor(*p,old.z+step,r*0.98);
   let snap=if *on_ground&&vel.z<=0.{0.18}else{0.};
   if next_z<=ground+snap && vel.z<=0.{p.z=ground;vel.z=0.;*on_ground=true;}
   else{p.z=next_z;*on_ground=false;}
  }
 }
 pub fn follow_camera(&self,focus:V,want:V)->V{
  let d=want-focus;let mut t=self.trace(focus,want,0.18);
  for i in 1..=24{let k=i as f32/24.;if k>t{break}let p=focus+d*k;if p.z<self.scene.height(p)+0.19{t=(i-1)as f32/24.;break}}
  super::ue_math::blend_locations(want,focus+d*(t-0.05/d.len().max(0.001)).max(0.03),t<1.)
 }
}
#[cfg(test)]mod tests{
 use super::*;
 fn test_scene(piece:&str)->Scene{Scene::parse(&format!("spec 2\ntitle 闸门\nworld meadow 30 0 -4\nspawn 0 0 0\nnode end exit 0 10 1\non end win\n{piece}")).unwrap()}
 #[test]fn fast_capsule_cannot_tunnel(){let s=test_scene("part wall box 123456 0 2 0 10 0.06 4 0 box");let w=Space{scene:&s,gates:&[false]};let(mut p,mut v,mut g)=(O,Y*110.,true);w.advance(&mut p,&mut v,&mut g,0.04,RADIUS);assert!((p.y-1.61).abs()<0.002);assert!(!w.visible(Z,Y*4.+Z));}
 #[test]fn gates_change_rays(){let s=test_scene("part door box 123456 0 2 0 4 0.2 3 22 gate");let closed=Space{scene:&s,gates:&[false]};let open=Space{scene:&s,gates:&[true]};assert!(closed.trace(Z,Y*4.+Z,0.1)<0.5);assert!(open.visible(Z,Y*4.+Z));}
 #[test]fn can_climb_slope(){let s=test_scene("part stair ramp 123456 0 3 0 3 4 2 0 ramp");let w=Space{scene:&s,gates:&[false]};let(mut p,mut vel,mut g)=(O,Y*4.,true);for _ in 0..75{vel.z-=0.4;w.advance(&mut p,&mut vel,&mut g,1./60.,RADIUS);}assert!((p.z-2.).abs()<0.02&&g);}
 #[test]fn circular_wall_matches_raycast(){let s=test_scene("part dome pillar 414038 0 4 0 2 2 3 0 round");let w=Space{scene:&s,gates:&[false]};assert!((w.trace(Z,Y*10.+Z,0.)-0.3).abs()<0.0001);assert!(w.visible(X*1.1+Z,X*1.1+Y*10.+Z));}
}
