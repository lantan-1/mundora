//! Shared authoritative fixed-step world. Presentation cannot set flags or advance objectives.
use super::{collision::*,math::*,nav,spec::*};
use std::collections::BTreeMap;
pub const DT:f32=1./60.;
pub const UP:u32=1;pub const DOWN:u32=2;pub const LEFT:u32=4;pub const RIGHT:u32=8;
pub const JUMP:u32=16;pub const DASH:u32=32;pub const FIRE:u32=64;pub const USE:u32=128;
pub const SPRINT:u32=256;pub const TURN_L:u32=512;pub const TURN_R:u32=1024;
pub const AIM_UP:u32=2048;pub const AIM_DOWN:u32=4096;
pub const BLADE:u32=8192;pub const BURST:u32=16384;pub const KEYS:u32=32767;
#[derive(Default,Debug,Clone,Copy,PartialEq,Eq)]
#[repr(C)]pub struct Input{pub bits:u32,pub dx:i16,pub dy:i16}
impl Input{
 pub fn new(bits:u32)->Self{Self{bits,..Self::default()}}
 pub fn has(self,b:u32)->bool{self.bits&b!=0}
 pub fn delta(self,pos:u32,neg:u32)->f32{(self.has(pos)as i32-self.has(neg)as i32)as f32}
 pub fn aim(&mut self,a:f32){self.dx=(wrap(a)*8192.).round().clamp(-32767.,32767.)as i16}
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Phase{Playing,Won,Lost}
#[derive(Clone,Debug)]
pub struct Entity{pub p:V,pub hp:f32,pub active:bool,pub done:bool,pub time:u32,pub angle:f32,pub charge:u32,pub wait:u32,pub aim:V,pub waypoint:V,pub flash:u32,pub chase:bool,pub born:u32}
impl Entity{fn new(a:&Item)->Self{Self{p:a.p,hp:a.health,active:true,done:false,time:0,angle:3.14,charge:0,wait:38,aim:a.p,waypoint:a.p,flash:0,chase:false,born:0}}}
#[derive(Clone,Debug)]
pub struct Fx{pub p:V,pub q:V,pub life:u16,pub age:u16,pub color:u32,pub kind:u8}
#[derive(Debug,Clone)]
pub struct Event{pub tick:u32,pub name:&'static str,pub target:String}
#[derive(Debug,Clone)]
pub struct Sim{
 pub shot:Option<(usize,u32)>,pub task_rule:Option<usize>,
 pub play_tick:BTreeMap<usize,u32>,pub painted:BTreeMap<usize,BTreeMap<u16,Material>>,
 pub energy:f32,pub slash:u32,pub streak:u32,pub combo:u32,pub burst:u32,pub speaker:String,pub speech:String,pub spoke_until:u32,pub tick:u32,pub phase:Phase,pub pos:V,pub vel:V,pub face:f32,pub yaw:f32,pub pitch:f32,pub grounded:bool,pub hp:f32,pub score:i32,pub stamina:f32,pub strides:f32,
 pub dash:u32,pub cooldown:u32,pub attack:u32,pub invuln:u32,pub hurt:u32,pub hit:u32,pub air:u32,pub buffer:u32,pub dash_dir:V,
 pub entities:Vec<Entity>,pub gates:Vec<bool>,pub opened:Vec<u32>,pub fired:Vec<bool>,pub target:Option<usize>,pub prompt:Option<usize>,pub toast:String,pub until:u32,pub fx:Vec<Fx>,pub sounds:Vec<u8>,pub log:Vec<Event>,pub save:bool,pub fail:String,pub last_keys:u32,pub landing:f32
}
impl Sim{
 pub fn new(s:&Scene)->Self{
 let mut entities:Vec<_>=s.items.iter().map(Entity::new).collect();for &i in &s.dormant{entities[i].active=false;}
 let gates=vec![false;s.pieces.len()];let spot=Space{scene:s,gates:&gates};
 let mut pos=s.spawn;pos.z=spot.floor(pos,pos.z+STEP,RADIUS);
 let mut a=Self{shot:None,task_rule:None,play_tick:BTreeMap::new(),painted:BTreeMap::new(),energy:0.,slash:0,streak:0,combo:0,burst:0,speaker:String::new(),speech:String::new(),spoke_until:0,tick:0,phase:Phase::Playing,pos,vel:O,face:s.yaw,yaw:s.yaw,pitch:s.pitch,grounded:true,hp:s.max_hp,score:0,stamina:1.,strides:0.,dash:0,cooldown:0,attack:0,invuln:0,hurt:0,hit:0,air:0,buffer:0,dash_dir:Y,entities,gates,opened:vec![0;s.pieces.len()],fired:vec![false;s.rules.len()],target:None,prompt:None,toast:String::new(),until:0,fx:vec![],sounds:vec![],log:vec![],save:false,fail:String::new(),last_keys:0,landing:0.};a.rules(s);a
 }
 pub fn space<'a>(&'a self,s:&'a Scene)->Space<'a>{Space{scene:s,gates:&self.gates}}
 pub fn validate(&self,s:&Scene)->R<()>{
  if !self.space(s).free(self.pos,RADIUS)||self.pos.z<s.sea-0.15{return Err(err("E_SPAWN_BLOCKED",s.spawn_line,"出生点被实体阻挡或在水下","移动 spawn 或改变碰撞体和水面高度"))}
  for (i,a) in s.items.iter().enumerate(){
   if a.kind.enemy()&&!self.space(s).free(a.p,0.35){return Err(err("E_ENEMY_BLOCKED",a.line,format!("敌人 {} 与实体重叠",a.id),"把敌人移到空地"))}
   if s.dormant.contains(&i)&&!s.rules.iter().any(|r|r.effect==Effect::Enable(i)){return Err(err("E_DORMANT",a.line,format!("{} 永远不会启用",a.id),"添加 on ... enable 指令或移除 dormant"))}
  }
  let mut available:Vec<_>=self.entities.iter().map(|a|a.active).collect();let mut possible=false;
  for _ in 0..=s.items.len(){let mut change=false;for r in &s.rules{if r.requires.iter().all(|&i|available[i]){
   match r.effect {Effect::Enable(j) if !available[j]=>{available[j]=true;change=true},Effect::Win=>possible=true,_=>{}}
  }}if !change{break}}
  if !possible{return Err(err("E_DEPENDENCY",0,"所有胜利条件都被休眠对象的依赖循环锁住","至少留一条可以从初始活跃对象触发的规则链"))}
  Ok(())
 }
 pub fn task<'a>(&self,s:&'a Scene)->&'a str{
  if let Some(i)=self.task_rule{if let Effect::Task(ref text)=s.rules[i].effect{return text}}
  &s.brief
 }
 pub fn time(&self)->f32{self.tick as f32*DT}
 /// Ambient tracks may idle before the first input. Cued tracks are part of
 /// simulation time and must survive input replay, retry and save restoration.
 pub fn track_time(&self,s:&Scene,part:usize,ambient:f32)->f32{
  if !s.cued.contains(&part){return ambient}
  self.play_tick.get(&part).map_or(0.,|start|self.tick.saturating_sub(*start)as f32*DT)
 }
 pub fn completed(&self)->usize{self.entities.iter().filter(|a|a.done).count()}
 pub fn event(&mut self,name:&'static str,target:&str){if self.log.len()<8192{self.log.push(Event{tick:self.tick,name,target:target.to_owned()})}}
 pub fn say(&mut self,m:impl Into<String>,ticks:u32){self.toast=m.into();self.until=self.tick+ticks;}
 pub fn sound(&mut self,k:u8){if self.sounds.len()<24{self.sounds.push(k);}}
 pub fn effect(&mut self,p:V,q:V,kind:u8,color:u32,life:u16){if self.fx.len()<256{self.fx.push(Fx{p,q,life,age:0,kind,color});}}
 pub fn goal(&self,s:&Scene)->Option<usize>{
  let valid=|&i:&usize|{let a=&self.entities[i];a.active&&!a.done&&s.items[i].kind!=Kind::Timer};
  if let Some(i)=self.target.filter(valid){return Some(i)}
  if let Some(i)=s.route.iter().copied().find(valid){return Some(i)}
  s.rules.iter().filter(|r|r.effect==Effect::Win).flat_map(|r|r.requires.iter().copied()).find(valid)
 }
 fn set_done(&mut self,s:&Scene,i:usize){
  if self.entities[i].done{return}
  let a=&s.items[i];let p=self.entities[i].p;
  self.entities[i].done=true;self.entities[i].time=self.tick;
  self.event(if a.kind.enemy(){"defeat"}else{"activate"},&a.id);
  match a.kind{
   Kind::Timer|Kind::Zone|Kind::Fire=>{},
   Kind::Exit=>{self.sound(2);},
   Kind::Pad=>{self.sound(4);},
   Kind::Drone|Kind::Warden|Kind::Boss=>{self.sound(7);self.effect(p+Z,O,2,0xff842d,39);self.score+=100;},
   _=>{self.sound(2);self.effect(p+Z*0.72,O,2,s.accent,36);self.score+=25;self.say(format!("{}  ·  已激活",a.name),105);}
  }
 }
 fn rules(&mut self,s:&Scene){
  for(i,r)in s.rules.iter().enumerate(){
   if self.fired[i]||!r.requires.iter().all(|&j|self.entities[j].done){continue}
   self.fired[i]=true;
   match &r.effect{
    Effect::Shot(j)=>{self.shot=Some((*j,self.tick));self.event("shot",&s.shots[*j].id);},
    Effect::Task(text)=>{self.task_rule=Some(i);self.event("task",text);},
    Effect::Play(j)=>{
     self.play_tick.insert(*j,self.tick);self.event("play",&s.pieces[*j].id);
    },
    Effect::Paint(j,slot,material)=>{
     self.painted.entry(*j).or_default().insert(*slot,*material);
     self.event("paint",&format!("{}.{}",s.pieces[*j].id,slot));
    },
    Effect::Open(j)=>{self.gates[*j]=true;self.opened[*j]=self.tick;self.sound(5);self.event("open",&s.pieces[*j].id);},
    Effect::Score(n)=>self.score+=*n,
    Effect::Save=>{self.save=true;self.say("已记录检查点",95);self.event("checkpoint","");},
    Effect::Heal(v)=>self.hp=(self.hp+v).min(s.max_hp),
    Effect::Message(text)=>self.say(text.clone(),164),
    Effect::Speech(speaker,line)=>{self.speaker=speaker.clone();self.speech=line.clone();self.spoke_until=self.tick+(self.speech.chars().count() as u32*6+118).clamp(192,420);self.event("say",speaker);},
    Effect::Objective(j)=>{self.target=Some(*j);self.event("guide",&s.items[*j].id);},
    Effect::Enable(j)=>{let q=&mut self.entities[*j];if !q.active{q.active=true;q.born=self.tick;}self.event("enable",&s.items[*j].id);},
    Effect::Disable(j)=>{self.entities[*j].active=false;self.event("disable",&s.items[*j].id);},
    Effect::Teleport(j)=>{self.pos=self.entities[*j].p;self.vel=O;self.effect(self.pos,O,2,s.accent,30);self.event("teleport",&s.items[*j].id);},
    Effect::Sound(k)=>self.sound(*k),
    Effect::Win=>{self.phase=Phase::Won;self.sound(8);self.event("win","");break},
    Effect::Lose=>{self.lose("任务失败");break}
   }
  }
 }
 fn lose(&mut self,reason:&str){self.phase=Phase::Lost;self.fail=reason.into();self.sound(9);self.event("lost",reason);}
 fn damage(&mut self,v:f32,id:&str){
  if self.invuln>0||self.phase!=Phase::Playing||v<=0.{return}
  self.hp=(self.hp-v).max(0.);self.energy=(self.energy+0.13).min(1.);self.hurt=21;self.invuln=36;self.sound(6);self.event("damage",id);
  if self.hp<=0.{self.lose("生命耗尽")}
 }
 pub fn aim_target(&self,s:&Scene,max:f32)->Option<usize>{
  let face=forward(self.yaw);let mut best=-99f32;let mut found=None;
  let space=self.space(s);
  for(i,(a,b))in s.items.iter().zip(&self.entities).enumerate(){
   if !b.active||b.done||!(a.kind.enemy()||a.kind==Kind::Crystal){continue}
   let dif=(b.p-self.pos).flat();let d=dif.len();let angle=face.dot(dif.norm());
   if d>max||angle<0.48&&d>3.0{continue}
   let score=angle*2.1-d*0.052+if Some(i)==self.target{0.22}else{0.};
   if score>best&&space.visible(self.pos+Z*1.14,b.p+Z*1.25){found=Some(i);best=score;}
  }found
 }
 fn shoot(&mut self,s:&Scene){
  if self.attack>0||self.dash>0||self.slash>0||self.burst>10||s.damage<=0.{return}
  let hit=self.aim_target(s,s.reach);self.attack=14;self.sound(3);
  let origin=self.pos+Z*1.17+right(self.face)*0.32+forward(self.face)*0.38;
  let end=if let Some(i)=hit{
   let b=&mut self.entities[i];let a=&s.items[i];b.hp=(b.hp-s.damage).max(0.);b.flash=8;b.chase=true;
   if a.kind.enemy(){self.energy=(self.energy+0.079).min(1.);}
   let killed=b.hp==0.;let p=b.p+Z*if a.kind==Kind::Drone{1.46}else{1.06};
   self.face=(p-self.pos).az();self.hit=8;self.effect(p,O,1,0xffce76,13);
   if killed{self.set_done(s,i);}p
  }else{
   let target=origin+forward(self.yaw)*s.reach-Z*((self.pitch-0.16).sin()*s.reach*0.8);
   origin.lerp(target,self.space(s).trace(origin,target,0.02))
  };
  self.effect(origin,end,0,s.accent,9);
 }
 fn area_strike(&mut self,s:&Scene,radius:f32,scale:f32,all:bool){
  let mut hits=0;
  for (i,a)in s.items.iter().enumerate(){
   let q=&self.entities[i];if !q.active||q.done||(!a.kind.enemy()&&a.kind!=Kind::Crystal){continue}
   let delta=q.p-self.pos;
   if delta.flat().len()>radius||delta.z.abs()>2.8||!all&&forward(self.face).dot(delta.flat().norm())< -0.23{continue}
   if !self.space(s).visible(self.pos+Z*1.15,q.p+Z*1.14){continue}
   let q=&mut self.entities[i];q.hp=(q.hp-s.damage*scale).max(0.);
   q.flash=11;q.chase=true;if a.kind!=Kind::Boss&&(all||self.combo==2){q.charge=0;q.wait=q.wait.max(27);}
   let died=q.hp==0.;let p=q.p;hits+=1;
   self.effect(p+Z*1.25,O,1,s.accent,18);
   if died{self.set_done(s,i)}
  }
  if hits>0{self.hit=10;if !all{self.energy=(self.energy+hits as f32*0.15).min(1.);}}
 }
 fn blade(&mut self,s:&Scene){
  if self.slash>0||self.dash>0||self.burst>0||self.attack>7||s.damage<=0.{return}
  self.combo=if self.streak>0{(self.combo+1)%3}else{0};self.streak=53;
  self.slash=if self.combo==2{26}else{19};
  if let Some(i)=self.aim_target(s,3.5){self.face=(self.entities[i].p-self.pos).az()}else{self.face=self.yaw;}
  self.area_strike(s,if self.combo==2{3.7}else{3.15},if self.combo==2{3.75}else{2.04},false);
  self.event("blade",match self.combo{0=>"1",1=>"2",_=>"3"});self.sound(12);
 }
 fn pulse(&mut self,s:&Scene){
  if self.energy<0.999||self.burst>0||s.damage<=0.{return}
  self.energy=0.;self.burst=39;self.invuln=self.invuln.max(42);self.hp=(self.hp+s.max_hp*0.22).min(s.max_hp);
  self.area_strike(s,10.5,4.9,true);self.effect(self.pos+Z*0.16,O,5,s.accent,42);self.sound(13);self.event("pulse","");
 }
 fn enemies(&mut self,s:&Scene){
  let mut searches=0;
  for(i,a)in s.items.iter().enumerate(){
   let b=&mut self.entities[i];if b.done||!b.active||!a.kind.enemy(){continue}
   b.flash=b.flash.saturating_sub(1);b.wait=b.wait.saturating_sub(1);
   let boss=a.kind==Kind::Boss;
   let ranged=a.kind==Kind::Drone||boss;let reach=if boss{20.}else if ranged{13.5}else{2.35};
   let mut p=b.p;let d=self.pos.range(p);let to=(self.pos-p).flat().norm();
   let w=Space{scene:s,gates:&self.gates};
   let clear=w.visible(p+Z*1.35,self.pos+Z*1.13);
   if d<a.sight&&clear||d<4.0{b.chase=true}else if d>a.sight*1.85{b.chase=false}
   if b.charge>0{
    b.charge-=1;
    if b.charge==0{
     let aim=b.aim;let origin=p+Z*if ranged{1.48}else{1.05};b.wait=if boss{if b.hp<a.health*0.5{39}else{62}}else if ranged{98}else{60};
     let success=self.pos.range(aim)<if boss{2.74}else if ranged{1.35}else{1.86}&&d<reach+0.9&&(self.pos.z-aim.z).abs()<1.1&&clear;
     self.effect(origin,aim+Z*0.52,if ranged{0}else{3},0xff5238,14);
     if boss{self.effect(aim+Z*0.05,O,6,0xff5238,25);self.sound(7);}
     if success{self.damage(a.damage,&a.id);}
    }continue
   }
   if b.chase&&d<=reach&&clear&&b.wait==0{
    b.charge=if boss{if b.hp<a.health*0.5{42}else{65}}else if ranged{53}else{38};b.aim=self.pos;b.angle=to.az();self.sound(11);continue
   }
   let dest=if b.chase{
    if !clear&&searches<2&&((self.tick+i as u32*11)%52==2||b.waypoint==a.p){
     searches+=1;
     b.waypoint=nav::path(&w,p,self.pos,0.48,950).first().copied().unwrap_or(self.pos);
    }
    if !clear{b.waypoint}else{self.pos}
   }else{a.p+forward((self.tick as f32*0.009)+i as f32*3.4)*1.85};
   let dir=(dest-p).flat().norm();
   let approach=if !b.chase{0.35}else if d>reach*0.74||!clear{1.}else if ranged&&d<5.5{-0.74}else{0.};
   let mut vel=dir*(a.speed*approach);let mut grounded=true;
   w.advance(&mut p,&mut vel,&mut grounded,DT,0.42);
   if p.z>s.sea-0.1{b.p=p}
   let gaze=if b.chase{to}else{dir};if gaze.len2()>0.01{b.angle=super::ue_math::fixed_turn(b.angle.to_degrees(),gaze.az().to_degrees(),7.5).to_radians();}
  }
 }
 fn collect(&mut self,s:&Scene,interact:bool){
  self.prompt=None;let mut best=f32::MAX;
  for(i,a)in s.items.iter().enumerate(){
   let b=&self.entities[i];if !b.active||a.kind.enemy()||a.kind==Kind::Crystal{continue}
   if a.kind==Kind::Timer{if !b.done&&(self.tick-b.born)as f32>=a.health*60.{self.set_done(s,i)}continue}
   let d=self.pos.range(b.p);let inside=d<=a.radius&&(self.pos.z-b.p.z).abs()<=2.1;
   if a.kind==Kind::Exit{if inside&&!b.done{self.set_done(s,i)}else if !inside{self.entities[i].done=false}continue}
   if !inside{continue}
   if a.kind==Kind::Fire{if self.pos.z-b.p.z<0.92{self.damage(18.,&a.id);self.set_done(s,i);}continue}
   if a.kind==Kind::Pad&&self.grounded{self.vel.z=s.jump.max(8.)*1.65;self.grounded=false;self.set_done(s,i);continue}
   if b.done{continue}
   if matches!(a.kind,Kind::Relay|Kind::Camp){
    if d<best&&self.space(s).visible(self.pos+Z,b.p+Z){self.prompt=Some(i);best=d;}continue
   }
   if a.kind==Kind::Heal{self.hp=(self.hp+s.max_hp*0.45).min(s.max_hp);}
   self.set_done(s,i);
  }
  if interact{if let Some(i)=self.prompt{
   self.set_done(s,i);self.prompt=None;
   if s.items[i].kind==Kind::Camp{self.hp=s.max_hp;self.save=true;self.event("checkpoint",&s.items[i].id);}
  }}
 }
 pub fn step(&mut self,s:&Scene,input:Input){
  if self.phase!=Phase::Playing{return}
  self.tick+=1;self.save=false;
  if let Some((i,start))=self.shot{
   let clip=&s.shots[i];
   if self.tick-start>=clip.ticks{self.shot=None;self.event("shot_end",&clip.id)}
   else if input.dx!=0||input.dy!=0||input.bits&!(USE|SPRINT)!=0{
    self.shot=None;self.event("shot_skip",&clip.id)
   }
  }
  self.fx.retain_mut(|f|{f.age+=1;f.age<f.life});
  for v in [&mut self.slash,&mut self.burst,&mut self.streak,&mut self.dash,&mut self.cooldown,&mut self.attack,&mut self.invuln,&mut self.hurt,&mut self.hit,&mut self.buffer]{*v=v.saturating_sub(1);}
  self.landing*=0.84;
  let rising=input.bits&!self.last_keys;self.last_keys=input.bits;
  self.yaw=wrap(self.yaw+input.dx as f32/8192.+input.delta(TURN_R,TURN_L)*DT*2.35);
  self.pitch=(self.pitch+input.dy as f32/8192.+input.delta(AIM_DOWN,AIM_UP)*DT*1.5).clamp(-0.45,1.29);
  let intent=(forward(self.yaw)*input.delta(UP,DOWN)+right(self.yaw)*input.delta(RIGHT,LEFT)).norm();
  let moving=intent.len2()>0.1;let sprint=input.has(SPRINT)&&moving&&self.stamina>0.05;
  if rising&DASH!=0&&self.cooldown==0&&self.stamina>=0.24{
   self.dash=13;self.cooldown=32;self.stamina-=0.24;self.invuln=self.invuln.max(16);
   self.dash_dir=if moving{intent}else{forward(self.face)};self.sound(4);self.event("dash","");
  }
  if self.dash>0{let d=self.dash_dir*(s.speed*2.82);self.vel.x=d.x;self.vel.y=d.y;self.face=self.dash_dir.az();
   if self.dash%2==0{self.effect(self.pos+Z*0.64,O,1,s.accent,12);}
  }else{
   let want=intent*(s.speed*if sprint{1.48}else{1.});
   let gain=if self.grounded{if moving{0.29}else{0.42}}else{0.095};
   self.vel.x=mix(self.vel.x,want.x,gain);self.vel.y=mix(self.vel.y,want.y,gain);
   if moving{self.face=wrap(self.face+wrap(intent.az()-self.face)*0.24);}
   self.stamina=(self.stamina+if sprint{-0.0026}else{0.006}).clamp(0.,1.);
  }
  if rising&JUMP!=0{self.buffer=8;}
  if self.buffer>0&&self.air<6&&s.jump>0.{
   self.vel.z=s.jump;self.grounded=false;self.air=8;self.buffer=0;self.sound(1);self.event("jump","");
  }
  self.vel=super::ue_math::fall_velocity(self.vel,-Z*21.8,DT,42.);
  let old=self.pos;let drop=self.vel.z;let previous=self.grounded;
  let space=Space{scene:s,gates:&self.gates};space.advance(&mut self.pos,&mut self.vel,&mut self.grounded,DT,RADIUS);
  if self.grounded{
   if !previous&&drop< -3.5 {self.landing=(-drop*0.023).min(0.35);self.effect(self.pos+Z*0.08,O,3,0xd6bd8e,15);}
   self.air=0;self.strides+=old.range(self.pos)*2.7;
  }else{self.air=self.air.saturating_add(1)}
  if self.pos.z<s.sea-0.28{self.lose("坠入深水");return}
  if rising&BURST!=0{self.pulse(s)}
  if input.has(BLADE){self.blade(s)}
  if input.has(FIRE){self.shoot(s)}
  self.collect(s,rising&USE!=0);
  if self.phase!=Phase::Playing{return}
  self.rules(s);if self.phase!=Phase::Playing{return}
  self.enemies(s);
  if self.phase==Phase::Playing&&s.duration>0&&self.tick>=s.duration{self.lose("时间耗尽");}
 }
}
#[derive(Clone)]
pub struct Run{pub sim:Sim,pub checkpoint:Option<Sim>}
impl Run{pub fn new(s:&Scene)->Self{Self{sim:Sim::new(s),checkpoint:None}}
 pub fn step(&mut self,s:&Scene,input:Input){self.sim.step(s,input);if self.sim.save&&self.sim.phase==Phase::Playing{self.sim.save=false;let mut save=self.sim.clone();save.fx.clear();save.sounds.clear();save.vel=O;save.last_keys=0;self.checkpoint=Some(save);}}
 pub fn retry(&mut self,s:&Scene){self.sim=self.checkpoint.clone().unwrap_or_else(||Sim::new(s));self.sim.invuln=70;self.sim.hp=s.max_hp;}
}


#[cfg(test)]mod combat_tests{
 use super::*;
 fn scene(extra:&str)->Scene{Scene::parse(&format!("spec 2\ntitle 交锋\nworld meadow 40 0 -3\nspawn 0 0 0\nplayer 6 8 120 30\n{extra}\non a win")).unwrap()}
 #[test]fn blade_combo_requires_cooldown(){
  let s=scene("enemy a warden 0 2 500 0 0 7");let mut r=Run::new(&s);
  for _ in 0..39{r.step(&s,Input::new(BLADE));}
  assert_eq!(r.sim.combo,2);assert_eq!(r.sim.log.iter().filter(|e|e.name=="blade").count(),3);assert!((r.sim.entities[0].hp-265.1).abs()<0.01);
 }
 #[test]fn burst_needs_energy_and_line_of_sight(){
  let s=scene("enemy a drone 0 5 400 0 5 8\nenemy b warden 3 0 240 0 8 12\npart wall box 225566 0 2 -1 3 0.6 5 0 box");
  let mut r=Run::new(&s);r.step(&s,Input::new(BURST));assert_eq!(r.sim.entities[1].hp,240.);
  r.step(&s,Input::default());r.sim.energy=1.;r.sim.hp=41.;r.step(&s,Input::new(BURST));
  assert_eq!(r.sim.entities[0].hp,400.);assert!(r.sim.entities[1].hp<100.);assert_eq!(r.sim.energy,0.);assert!(r.sim.hp>65.&&r.sim.invuln>=39);
 }
 #[test]fn boss_telegraph_precedes_hit_and_dodge_survives(){
  let s=scene("enemy a boss 0 8 600 1 90 19");let mut r=Run::new(&s);
  for _ in 0..40{r.step(&s,Input::default())}assert!(r.sim.entities[0].charge>50);assert_eq!(r.sim.hp,120.);
  let mut idle=r.clone();for _ in 0..70{idle.step(&s,Input::default())}assert_eq!(idle.sim.hp,30.);
  for n in 0..70{r.step(&s,Input::new(if n==55{RIGHT|DASH}else{0}))}assert_eq!(r.sim.hp,120.);
 }
 #[test]fn shot_range_is_authored(){let s=scene("reach 6\nenemy a warden 0 9 30 0 2 7");let mut r=Run::new(&s);r.step(&s,Input::new(FIRE));assert_eq!(r.sim.entities[0].hp,30.);}
}
