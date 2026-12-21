//! The verification driver only produces public player input. It never writes simulation state.
use super::{math::*,nav,sim::*,spec::*};
#[derive(Default)]
pub struct Pilot{pub point:usize,dest:Option<usize>,way:Vec<V>,last:u32,started:u32,stale:u32,p:V}
impl Pilot{
 pub fn toward(&mut self,s:&Scene,g:&Sim,i:usize)->Input{
  if Some(i)!=self.dest{self.dest=Some(i);self.way.clear();self.last=0;self.started=g.tick;self.stale=0;self.p=g.pos;}
  let a=&s.items[i];let b=&g.entities[i];let mut k=Input::default();
  if a.kind==Kind::Timer||!b.active{return k}
  let d=b.p-g.pos;let dist=d.flat().len();let w=g.space(s);
  let shoot=a.kind.enemy()||a.kind==Kind::Crystal;
  if shoot&&dist<s.reach*0.94&&w.visible(g.pos+Z*1.1,b.p+Z*1.2){
   k.aim(wrap(d.az()-g.yaw).clamp(-0.16,0.16));
   if wrap(d.az()-g.yaw).abs()<0.42||dist<3.1{k.bits=if dist<2.86{BLADE}else{FIRE};}
   if g.energy>=0.999&&dist<10.1&&g.last_keys&BURST==0{k.bits|=BURST}
   let danger=g.entities.iter().any(|e|e.active&&!e.done&&e.charge>0&&e.charge<10&&e.aim.range(g.pos)<2.75);
   if danger&&g.cooldown==0&&g.stamina>=0.24{
    let yaw=g.yaw+k.dx as f32/8192.;
    let mut choice=None;
    for key in [RIGHT,LEFT,DOWN,UP]{
     let dir=match key{RIGHT=>right(yaw),LEFT=>-right(yaw),DOWN=>-forward(yaw),_=>forward(yaw)};
     let(mut q,mut grounded)=(g.pos,g.grounded);let mut safe=true;
     for _ in 0..17{
      let mut v=dir*s.speed*2.82-Z*0.365;w.advance(&mut q,&mut v,&mut grounded,DT,0.36);
      if !grounded||q.z<s.sea||q.range(g.pos)>8.{safe=false;break}
     }
     if safe&&q.range(g.pos)>1.9&&w.visible(q+Z*1.12,b.p+Z*1.27){
      let score=(q.range(b.p)-dist.min(s.reach*0.69)).abs()+if key==UP||key==DOWN{0.45}else{0.};
      if choice.is_none_or(|(_,best)|score<best){choice=Some((key,score))}
     }
    }
    if let Some((away,_))=choice{k.bits|=away|DASH;}
   }
   return k
  }
  if matches!(a.kind,Kind::Relay|Kind::Camp)&&dist<a.radius*0.9&&w.visible(g.pos+Z,b.p+Z){
   if g.last_keys&USE==0{k.bits|=USE}k.aim(d.az()-g.yaw);return k
  }
  if g.tick>self.started&&(g.tick-self.started)%45==0{if self.p.range(g.pos)<0.35{self.stale+=1}else{self.stale=0}self.p=g.pos}
  if self.way.is_empty()||g.tick-self.last>105||self.way.last().is_some_and(|p|p.range(b.p)>2.){
   self.last=g.tick;self.way=nav::path(&w,g.pos,b.p,0.55,22000);
   if self.way.is_empty(){self.way=vec![b.p]}
  }
  while self.way.len()>1&&g.pos.range(self.way[0])<0.51{self.way.remove(0);}
  let next=self.way[0];let turn=wrap((next-g.pos).az()-g.yaw);
  k.aim(turn.clamp(-0.145,0.145));
  if turn.abs()<0.67||dist<0.6{k.bits|=UP}
  if self.stale>0&&g.tick%28==0{k.bits|=JUMP}
  if dist>0.6&&g.aim_target(s,s.reach.min(12.)).is_some(){k.bits|=FIRE}
  k
 }
 pub fn next(&mut self,s:&Scene,g:&Sim)->Option<Input>{
  while self.point<s.route.len()&&g.entities[s.route[self.point]].done{self.point+=1}
  if self.point==s.route.len(){return None}
  Some(self.toward(s,g,s.route[self.point]))
 }
}
pub fn verify(s:&Scene)->R<(Run,Vec<Input>)>{
 let mut run=Run::new(s);run.sim.validate(s)?;let mut tape=vec![];
 if s.route.is_empty(){return Ok((run,tape))}
 let mut pilot=Pilot::default();
 for _ in 0..36000{
  if run.sim.phase!=Phase::Playing{break}
  let Some(input)=pilot.next(s,&run.sim)else{break};
  if (run.sim.tick-pilot.started>3600||pilot.stale>6)&&pilot.dest.is_some_and(|i|s.items[i].kind!=Kind::Timer){break}
  run.step(s,input);run.sim.sounds.clear();tape.push(input);
 }
 if run.sim.phase!=Phase::Won{
  let target=s.route.get(pilot.point).map(|&i|s.items[i].id.as_str()).unwrap_or("win");
  return Err(err("E_PLAYTEST",s.route_line,format!("验收路线在 {target} 未完成，第 {} 帧，位置 {:.2}, {:.2}，{}",run.sim.tick,run.sim.pos.x,run.sim.pos.y,run.sim.fail),"检查门和触发顺序、遮挡、交互范围、战斗强度或时限。路线失败不代表不存在其他解法"))
 }
 let second=replay(s,&tape);
 if digest(&second.sim)!=digest(&run.sim){return Err(err("E_REPLAY",s.route_line,"输入回放与首次运行不一致","检查固定步长与事件处理"))}
 Ok((run,tape))
}
pub fn replay(s:&Scene,tape:&[Input])->Run{let mut r=Run::new(s);for &u in tape{r.step(s,u);r.sim.sounds.clear();}r}
pub fn digest(sim:&Sim)->u32{
 let mut n=2166136261u32;
 let mut feed=|v:u32|{n=(n^v).wrapping_mul(16777619)};
 let quant=|v:f32|(v*1000.).round()as i32 as u32;
 for x in [sim.tick,sim.phase as u32,quant(sim.pos.x),quant(sim.pos.y),quant(sim.pos.z),quant(sim.hp),sim.score as u32,quant(sim.stamina),quant(sim.energy),sim.slash,sim.combo,sim.burst,sim.attack,sim.invuln,quant(sim.yaw),quant(sim.vel.x),quant(sim.vel.y),quant(sim.vel.z)]{feed(x)}
 for q in &sim.entities{for v in [q.active as u32,q.done as u32,q.time,q.charge,q.wait,quant(q.p.x),quant(q.p.y),quant(q.hp)]{feed(v)}}
 for &b in sim.gates.iter().chain(sim.fired.iter()){feed(b as u32)}
 // Do not change old scene digests when there are no scripted visual events.
 if let Some((i,tick))=sim.shot{feed(0x53484f54);feed(i as u32);feed(tick)}
 if let Some(i)=sim.task_rule{feed(0x5441534b);feed(i as u32)}
 for (&part,&tick)in &sim.play_tick{feed(0x504c4159);feed(part as u32);feed(tick)}
 for (&part,slots)in &sim.painted{for (&slot,m)in slots{
  for i in [0x5041494e,part as u32,slot as u32,m.color,m.rough.to_bits(),m.metal.to_bits(),m.glow.to_bits(),m.tex as u32]{feed(i)}
 }}
 n
}
#[cfg(test)]
mod tests{
 use super::*;
 fn scene(body:&str)->Scene{Scene::parse(&format!("spec 2\ntitle 回放\nworld meadow 32 0 -3\nspawn 0 0 0\n{body}")).unwrap()}
 #[test]fn open_before_arrival(){
 let s=scene("part door box AA3344 0 9 0 60 1 4 0 gate\nnode key relay -3 4 1.6\nnode end exit 0 12 1.5\non key open door\non key checkpoint\non key+end win\nroute key end");
 let(r,t)=verify(&s).unwrap();assert_eq!(r.sim.phase,Phase::Won);assert!(r.sim.gates[0]);assert!(r.checkpoint.is_some());assert!(t.iter().any(|k|k.has(USE)));assert!(r.sim.log.iter().any(|e|e.name=="open"));
 let mut r=r;r.retry(&s);assert_eq!(r.sim.phase,Phase::Playing);assert!(r.sim.gates[0]);assert!(!r.sim.entities[1].done);
 }
 #[test]fn cannot_skip_solid_wall(){
 let s=scene("part barrier box 222222 0 3 -5 90 1 10 0 box\nnode end exit 0 8 1\non end win\nroute end");
 assert_eq!(verify(&s).err().unwrap().code,"E_PLAYTEST");
 }
 #[test]fn usable_underpass_is_not_solid_ground(){
 let s=scene("part beam box 222222 0 3 2.1 60 1 2 0 box\nnode end exit 0 8 1\non end win\nroute end");
 let(r,t)=verify(&s).unwrap();assert_eq!(r.sim.phase,Phase::Won);assert!(!t.iter().any(|k|k.has(JUMP)));
 }
 #[test]fn combat_and_activation_chain(){
 let s=scene("enemy one drone 1 10 70 3 5 17\nnode gate exit -2 12 1.5\ndormant gate\non one enable gate\non gate win\nroute one gate");
 let (r,t)=verify(&s).unwrap();assert!(t.iter().any(|i|i.has(FIRE)));assert_eq!(r.sim.entities[0].hp,0.);assert_eq!(r.sim.phase,Phase::Won);
 }
 #[test]fn moving_input_cannot_change_dead_world(){
 let s=scene("limit 1\nnode goal exit -1 18 2\non goal win");let mut r=Run::new(&s);for _ in 0..60{r.step(&s,Input::default())}assert_eq!(r.sim.phase,Phase::Lost);let h=digest(&r.sim);r.step(&s,Input::new(UP|DASH));assert_eq!(h,digest(&r.sim));
 }
 #[test]fn movement_jump_dash_and_landing(){
 let s=scene("node stop exit 20 8 1\non stop win");let mut r=Run::new(&s);r.step(&s,Input::new(JUMP|UP));for _ in 0..18{r.step(&s,Input::new(UP))}assert!(r.sim.pos.z>1.);r.step(&s,Input::new(DASH|RIGHT));for _ in 0..80{r.step(&s,Input::default())}assert!(r.sim.pos.x>2.0&&r.sim.grounded&&r.sim.pos.z.abs()<0.001);
 }
 #[test]fn order_and_timer(){
 let s=scene("timer dusk 2\nnode key relic 0 2 1\non dusk+key win\nroute key dusk");
 let (r,t)=verify(&s).unwrap();assert_eq!(r.sim.tick,120);assert_eq!(t.len(),120);
 }
 #[test]fn rejects_sleeping_cycle(){
 let s=scene("node a zone 0 2 1\nnode b relay 0 4 1\ndormant a\ndormant b\non b enable a\non a enable b\non b win");assert_eq!(verify(&s).err().unwrap().code,"E_DEPENDENCY");
 }
 #[test]fn stationary_player_can_lose_to_enemies(){
 let s=scene("enemy guard warden 0 1.5 30 2 100 10\non guard win");
 let mut r=Run::new(&s);for _ in 0..150{r.step(&s,Input::default())}assert_eq!(r.sim.phase,Phase::Lost);
 }
}
