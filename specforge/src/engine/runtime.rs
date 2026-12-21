//! Common input, playback, level changes and presentation for native and browser players.
use super::{actors,architecture,archive::{Project,Res},book::Book,frame::{self,Camera},geo::Geo,hud::Hud,land,music::Mixer,pilot,sim::*,spec::Scene};
pub const PAUSE:u32=1;
pub const PLAY:u32=2;
pub const RETRY:u32=4;
pub const RESET:u32=8;
pub const MUTE:u32=16;
pub const HIDE:u32=32;
pub const NEXT:u32=64;
pub const BLUR:u32=128;
pub const CONTINUE:u32=256;
pub const PREV:u32=512;
pub struct Runtime{
 pub project:Project,pub run:Run,pub hud:Hud,pub dynamic:Geo,pub data:[f32;128],pub mixer:Mixer,
 pub level:usize,pub count:usize,pub replay:bool,pub paused:bool,pub hidden:bool,pub started:bool,
 pub input_log:Vec<Input>,pub saved:usize,pub save_pending:bool,pub switch:Option<usize>,demo:bool,
 real:f32,acc:f64,buffer:Input,replay_pos:usize,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum StaticSource{Terrain,Scatter(usize),Part(usize)}
/// Report exclusive triangle ends without changing draw order or material layout.
pub fn scenery_indexed(p:&Project,mut record:impl FnMut(StaticSource,usize))->Res<Geo>{
 let mut g=Geo::default();
 land::generate(&mut g,&p.scene,|i,end|record(i.map_or(StaticSource::Terrain,StaticSource::Scatter),end));
 architecture::parts_indexed(&mut g,&p.scene,&p.assets,None,0.,|i,end|record(StaticSource::Part(i),end));
 g.validate()?;Ok(g)
}
pub fn scenery(p:&Project)->Res<Geo>{scenery_indexed(p,|_,_|{})}
impl Runtime{
 pub fn load(book:&Book,level:usize)->Res<Self>{let project=book.project(level)?;let mut r=Self::new(project);r.level=level;r.count=book.len();Ok(r)}
 pub fn new(project:Project)->Self{
  let s=&project.scene;let hud=Hud::new(s);let run=Run::new(s);let mixer=Mixer::new(s.seed);
  Self{project,hud,run,mixer,dynamic:Geo::default(),data:[0.;128],real:0.,acc:0.,buffer:Input::default(),level:0,count:1,replay:false,replay_pos:0,paused:false,hidden:false,started:false,input_log:vec![],saved:0,save_pending:false,switch:None,demo:false}
 }
 pub fn restart(&mut self){
  self.run=Run::new(&self.project.scene);self.replay=false;self.replay_pos=0;self.acc=0.;self.real=0.;self.buffer=Input::default();self.started=false;self.paused=false;self.saved=0;self.input_log.clear();self.demo=false;self.save_pending=false;self.switch=None;
 }
 pub fn play(&mut self){
  if self.project.tape.is_empty(){self.run.sim.say("未提供路线",130);return}
  self.restart();self.replay=true;self.demo=true;self.started=true;
 }
 // A recorded demonstration may advance to another chapter, but must never
 // replace the human's last checkpoint. Both host players use this path.
 pub fn switch_to(&self,book:&Book,level:usize)->Res<Self>{
  let mut next=Self::load(book,level)?;
  next.mixer.muted=self.mixer.muted;
  next.save_pending=!self.demo&&level>self.level;
  Ok(next)
 }
 fn retry(&mut self){
  if self.run.sim.phase==Phase::Won||self.run.checkpoint.is_none(){self.restart();return}
  self.run.retry(&self.project.scene);self.replay=false;self.demo=false;self.paused=false;self.started=false;self.input_log.truncate(self.saved);
  if self.input_log.len()<108000{self.input_log.push(Input::new(1<<15))}
  self.acc=0.;self.buffer=Input::default();self.real=0.;
 }
 fn fixed(&mut self,manual:Input,observe:&mut impl FnMut(u32,&str,i32,f32)){
  let input=if self.replay{
   if let Some(&i)=self.project.tape.get(self.replay_pos){self.replay_pos+=1;i}else{self.replay=false;manual}
  }else{manual};
  let last_stride=(self.run.sim.strides/std::f32::consts::PI)as i32;
  let s=&self.project.scene;
  let old=&self.run.sim;
  let (pos,yaw,grounded,events)=(old.pos,old.yaw,old.grounded,old.log.len());
  self.run.step(s,input);
  // Attribute motion to the input actually consumed at this fixed step,
  // including taps buffered between two frames. Never credit the demo tape.
  if !self.replay && input!=Input::default(){
   use super::math::{forward,wrap};
   let b=&self.run.sim;
   let delta=b.pos-pos;
   let along=delta.dot(forward(b.yaw));
   if input.has(UP)&&!input.has(DOWN|DASH)&&b.dash==0&&along>0.0001{
    observe(b.tick,"forward_m",input.bits as i32,along);
   }
   if input.has(JUMP)&&grounded&&!b.grounded&&b.vel.z>0.&&delta.z>0.&&b.log[events..].iter().any(|e|e.name=="jump"){
    observe(b.tick,"jump_m",input.bits as i32,delta.z);
   }
   let turn=wrap(b.yaw-yaw);
   if input.dx!=0&&!input.has(TURN_L|TURN_R)&&b.shot.is_none()&&turn.abs()>0.0001
      &&wrap(turn-input.dx as f32/8192.).abs()<0.00001{
    observe(b.tick,"drag_rad",input.dx.into(),turn);
   }
  }
  let b=&mut self.run.sim;
  if self.input_log.len()<108001{self.input_log.push(input)}
  if self.run.checkpoint.as_ref().is_some_and(|v|v.tick==b.tick)&&self.input_log.len()<=108000{
   self.saved=self.input_log.len();self.save_pending=!self.replay;
  }
  if b.grounded&&b.dash==0&&last_stride!=(b.strides/std::f32::consts::PI)as i32{self.mixer.event(10)}
  for k in b.sounds.drain(..){self.mixer.event(k)}
  if b.phase!=Phase::Playing{self.replay=false;}
 }
 pub fn advance(&mut self,dt:f64,input:Input,cmd:u32){
  self.advance_observed(dt,input,cmd,|_,_,_,_|{});
 }
 pub fn advance_observed(&mut self,dt:f64,input:Input,cmd:u32,mut observe:impl FnMut(u32,&str,i32,f32)){
  if cmd&MUTE!=0{self.mixer.muted=!self.mixer.muted;}
  if cmd&HIDE!=0{self.hidden=!self.hidden;}
  if cmd&BLUR!=0{
   self.buffer=Input::default();self.acc=0.;
   if self.started&&self.run.sim.phase==Phase::Playing{self.paused=true;}
   return
  }
  if cmd&PAUSE!=0&&self.run.sim.phase==Phase::Playing{self.paused=!self.paused;self.buffer=Input::default();self.acc=0.;}
  if cmd&RESET!=0{self.restart();}
  if cmd&RETRY!=0{self.retry();}
  if cmd&PLAY!=0{if self.replay{self.replay=false;self.demo=false;}else{self.play();}}
  if cmd&NEXT!=0{
   if self.run.sim.phase==Phase::Won&&self.level+1<self.count{self.switch=Some(self.level+1);return}
   else if self.run.sim.phase!=Phase::Playing{self.retry();}
   else{self.paused=false;self.started=true;}
  }
  if cmd&PREV!=0&&self.level>0{self.switch=Some(self.level-1);return}
  if self.paused||self.run.sim.phase!=Phase::Playing{return}
  let dt=if dt.is_finite(){dt.clamp(0.,0.20)}else{0.};
  if !self.started&&input==Input::default(){self.real=(self.real+dt as f32)%3600.;}
  if input!=Input::default(){self.started=true;self.replay=false;self.demo=false;}
  // A fresh scene remains safe to inspect. Timers and AI start with player input.
  if !self.started{return}
  self.buffer.bits|=input.bits;self.buffer.dx=self.buffer.dx.saturating_add(input.dx);self.buffer.dy=self.buffer.dy.saturating_add(input.dy);
  self.acc+=dt;
  while self.acc+1e-10>=1./60.&&self.run.sim.phase==Phase::Playing{
   let step=std::mem::take(&mut self.buffer);self.fixed(step,&mut observe);self.buffer.bits=input.bits;self.acc-=1./60.;
  }
  // Do not carry a held key into a later frame after release. A quick tap without a tick is retained.
  if self.acc<dt{self.buffer.bits=0;}
 }
 pub fn seek(&mut self,tick:usize)->Res<()>{
  if tick>self.project.tape.len(){return Err("请求帧超出回放范围")}
  self.restart();self.run=pilot::replay(&self.project.scene,&self.project.tape[..tick]);self.real=0.;self.started=tick>0;Ok(())
 }
 pub fn present(&mut self,w:usize,h:usize,custom:Option<Camera>)->Res<()>{
  if w==0||h==0{return Err("渲染尺寸为零")}
  let s=&self.project.scene;let b=&self.run.sim;let cam=custom.unwrap_or_else(||Camera::follow(s,b,w as f32/h as f32));
  let t=b.time()+self.real;
  actors::draw(&mut self.dynamic,s,b,&self.project.assets,t,cam.eye);self.dynamic.validate()?;
  self.data=frame::uniforms(s,b,&cam,w,h,t);
  self.hud.draw(s,b,&cam,self.paused,self.replay,self.mixer.muted,self.run.checkpoint.is_some(),self.hidden,self.level+1==self.count);
  if self.hidden{self.hud.verts.clear();}
  if self.run.sim.phase==Phase::Won&&self.level+1<self.count&&!self.paused&&!self.hud.verts.is_empty(){self.hud.next_chapter();}
  Ok(())
 }
 pub fn audio(&mut self,out:&mut [i16]){if self.paused{out.fill(0)}else{self.mixer.mix(out)}}
}
pub fn label(s:&Scene)->String{if s.chapter.is_empty(){s.title.clone()}else{format!("{}  ·  {}",s.title,s.chapter)}}
#[cfg(test)]mod tests{
 use super::*;use super::super::{archive::Assets,spec::Scene};
 fn sample()->Runtime{
 let scene=Scene::parse("spec 2\ntitle 测试\nworld meadow 32 0 -4\nspawn 0 0 0\nnode key relic 0 3 1\nnode end exit 0 13 2\non key checkpoint\non end+key win\nroute key end").unwrap();
 let tape=pilot::verify(&scene).unwrap().1;Runtime::new(Project{scene,tape,assets:Assets::default()})}
 #[test]fn freeze_pause_and_takeover(){
 let mut r=sample();r.advance(1.,Input::default(),0);assert_eq!(r.run.sim.tick,0);r.advance(0.1,Input::default(),PLAY);assert!(r.replay);assert_eq!(r.run.sim.tick,6);
 r.advance(0.1,Input::default(),BLUR);assert!(r.paused);assert_eq!(r.run.sim.tick,6);
 r.advance(0.1,Input::new(LEFT),PAUSE);assert!(!r.replay);assert_eq!(r.run.sim.tick,12);assert!(r.run.sim.pos.x<0.);
 }
 #[test]fn evidence_requires_manual_input_and_simulated_response(){
  let mut r=sample();let mut seen=vec![];
  let mut record=|tick,kind:&str,raw,value:f32|seen.push((tick,kind.to_owned(),raw,value));
  r.advance_observed(0.1,Input::default(),PLAY,&mut record);
  r.advance_observed(0.,Input::default(),RESET,&mut record);
  let tap=Input{bits:UP|JUMP,dx:380,dy:0};
  r.advance_observed(0.003,tap,0,&mut record);
  r.advance_observed(0.,Input::default(),BLUR,&mut record);
  r.advance_observed(0.02,Input::default(),NEXT,&mut record);
  assert!(seen.is_empty());
  r.advance(0.001,tap,0);
  r.advance_observed(0.06,Input::default(),0,|t,k,raw,v|seen.push((t,k.to_owned(),raw,v)));
  assert_eq!(seen.len(),3);
  for (i,k) in ["forward_m","jump_m","drag_rad"].iter().enumerate(){
   assert_eq!(seen[i].0,2);assert_eq!(&seen[i].1,k);assert!(seen[i].2>0);assert!(seen[i].3>0.);
  }
  r.advance_observed(0.02,Input{bits:UP|DOWN|JUMP|TURN_L,dx:380,dy:0},0,|_,_,_,_|panic!("conflicting controls or airborne jump"));
 }
 #[test]fn quick_tap_is_not_dropped(){let mut r=sample();r.advance(0.003,Input::new(JUMP),0);r.advance(0.015,Input::default(),0);assert!(r.run.sim.vel.z>0.);}
 #[test]fn demo_never_replaces_human_save_on_chapter_change(){
 let mut r=sample();r.play();
 for _ in 0..100{r.advance(0.2,Input::default(),0);assert!(!r.save_pending);}
 assert_eq!(r.run.sim.phase,Phase::Won);assert!(!r.replay);
 let src="spec 2\ntitle 测试\nspawn 0 0 0\nnode a relic 0 2 1\non a win";
 let d=super::super::archive::encode(src,&Assets::default(),&[]).unwrap();
 let book=Book::open(super::super::book::pack(&[d.clone(),d]).unwrap()).unwrap();
 assert!(!r.switch_to(&book,1).unwrap().save_pending);
 r.restart();assert!(r.switch_to(&book,1).unwrap().save_pending);
 }
 #[test]fn replay_rate_independence(){for fps in [24,30,60,144]{let mut r=sample();r.play();for _ in 0..fps*5{r.advance(1./fps as f64,Input::default(),0)}assert_eq!(r.run.sim.phase,Phase::Won);assert_eq!(r.run.sim.tick as usize,r.project.tape.len());assert_eq!(pilot::digest(&r.run.sim),pilot::digest(&pilot::replay(&r.project.scene,&r.project.tape).sim));}}
}
