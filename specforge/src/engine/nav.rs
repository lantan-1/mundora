//! A bounded 8-neighbour A* with corner prevention, terrain costs, sight-line smoothing.
use super::{collision::*,math::*,spec::*};
use std::{collections::BinaryHeap,cmp::Reverse};
fn safe(w:&Space,p:V,r:f32)->bool{
 if p.z<w.scene.sea-0.18||!w.free(p,r){return false}
 for a in &w.scene.items{if a.kind==Kind::Fire&&p.range(a.p)<a.radius+0.24{return false}}
 true
}
pub fn clear(w:&Space,start:V,end:V,r:f32)->bool{
 let n=((start.range(end)/0.28).ceil()as usize).max(1);
 let mut last=start;
 for i in 1..=n{let q=start.lerp(end,i as f32/n as f32).flat();let p=q+Z*w.floor(q,last.z+STEP,r);
 if !safe(w,p,r)||p.z-last.z>STEP+0.01{return false}last=p}
 (last.z-end.z).abs()<1.0
}
pub fn path(w:&Space,start:V,goal:V,r:f32,limit:usize)->Vec<V>{
 if clear(w,start,goal,r){return vec![goal]}
 let pitch=(w.scene.extent/150.).clamp(0.52,1.35);
 let side=(w.scene.extent/pitch).ceil() as i32*2+3;let half=side/2;
 let idx=|x:i32,y:i32|(x+y*side) as usize;
 let cell=|p:V|idx((p.x/pitch).round() as i32+half,(p.y/pitch).round()as i32+half);
 let coord=|i:usize|((i as i32%side)-half,(i as i32/side)-half);
 let point=|i:usize|{let (x,y)=coord(i);w.scene.deck(w.scene.ground(v(x as f32*pitch,y as f32*pitch,0.)),0.)};
 let len=(side*side)as usize;
 let (begin,finish)=(cell(start),cell(goal));if begin>=len||finish>=len{return vec![]}
 let (gx,gy)=coord(finish);
 let heuristic=|i:usize|{let (x,y)=coord(i);let(dx,dy)=((gx-x).abs(),(gy-y).abs());10*dx.max(dy)+4*dx.min(dy)};
 let mut prev=vec![usize::MAX;len];let mut cost=vec![i32::MAX;len];let mut state=vec![0i8;len];
 let mut queue=BinaryHeap::new();cost[begin]=0;queue.push(Reverse((heuristic(begin),0,begin)));let mut count=0;
 let mut found=None;
 while let Some(Reverse((_,rank,at)))=queue.pop(){
  if rank!=cost[at]{continue}count+=1;if count>limit{break}
  let p=point(at);if at==finish||p.range(goal)<pitch*1.35&&clear(w,p,goal,r*0.94){found=Some(at);break}
  let (x,y)=coord(at);let(x,y)=(x+half,y+half);
  for (dx,dy) in [(1,0),(0,1),(-1,0),(0,-1),(1,1),(-1,1),(-1,-1),(1,-1)]{
   let (xx,yy)=(x+dx,y+dy);if xx<1||yy<1||xx>=side-1||yy>=side-1{continue}
   let k=idx(xx,yy);let diagonal=dx*dy!=0;let g=rank+if diagonal{14}else{10};if g>=cost[k]{continue}
   let q=point(k);
   if state[k]==0{state[k]=if safe(w,q,r){1}else{-1}}
   if state[k]<0 || (q.z-p.z).abs()>STEP+pitch*0.33{continue}
   if diagonal && (!safe(w,point(idx(xx,y)),r*0.96)||!safe(w,point(idx(x,yy)),r*0.96)){continue}
   if w.trace(p+Z*0.66,q+Z*0.66,r*0.84)<1.{continue}
   let total=g+((q.z-p.z).abs()*4.)as i32;
   if total<cost[k]{cost[k]=total;prev[k]=at;queue.push(Reverse((total+heuristic(k),total,k)));}
  }
 }
 let Some(mut at)=found else{return vec![]};
 let mut points=vec![goal];
 while at!=begin{points.push(point(at));at=prev[at]}
 points.reverse();
 let mut route=vec![];let mut p=start;let mut i=0;
 while i<points.len(){let mut j=(i+28).min(points.len()-1);while j>i&&!clear(w,p,points[j],r){j-=1}p=points[j];route.push(p);i=j+1}
 route
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn detour_around_wall(){
 let s=Scene::parse("spec 2\ntitle 寻路\nworld meadow 30 0 -3\nspawn 0 0 0\npart block box 705060 0 5 0 8 0.4 6 0 box\nnode goal exit 0 10 1\non goal win").unwrap();
 let w=Space{scene:&s,gates:&[false]};let route=path(&w,O,Y*10.,0.5,5000);assert!(route.len()>=3);let mut prev=O;for p in route{assert!(clear(&w,prev,p,0.4));prev=p;}assert_eq!(prev,Y*10.);
 }
}

#[cfg(test)]mod island_tests{
 use super::*;use super::super::{pilot,sim::*};
 fn game(bridge:bool)->Scene{
 let deck=if bridge{"part cross bridge FFFFFF 0 0 =-0.36 4 13 0.5 0 box"}else{""};
 Scene::parse(&format!("spec 2\ntitle 桥\nworld isles 33 0 -1\nislet 0 -10 8 8 0 0.18 0\nislet 0 10 8 8 0 0.18 0\n{deck}\nspawn 0 -10 0\nnode end exit 0 10 1\non end win\nroute end")).unwrap()}
 #[test]fn can_cross_bridge_over_water(){
  let s=game(true);assert!(s.height(O)<s.sea);assert!((s.deck(s.ground(O),0.).z-0.14).abs()<0.001);
  let(r,_)=pilot::verify(&s).unwrap();assert_eq!(r.sim.phase,Phase::Won);
 }
 #[test]fn no_bridge_cannot_cross_on_foot(){let s=game(false);let mut r=Run::new(&s);for _ in 0..240{r.step(&s,Input::new(UP))}assert_eq!(r.sim.phase,Phase::Lost);assert_eq!(r.sim.fail,"坠入深水");}
}
