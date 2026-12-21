//! One HUD draw list for native, browser and headless screenshots. Coordinates are authored at 1600x900.
use super::{frame::Camera,math::*,sim::*,spec::*};
use std::{collections::BTreeMap,f32::consts::{PI,TAU}};
#[repr(C)]#[derive(Copy,Clone,Debug)]
pub struct UiVertex{pub x:f32,pub y:f32,pub u:f32,pub v:f32,pub c:[u8;4]}
const _:()=assert!(std::mem::size_of::<UiVertex>()==20);
const PAPER:u32=0xfff7e4;const GOLD:u32=0xffda88;const MINT:u32=0x85efcf;const DARK:u32=0x0a1722;
const WORDS:&str="共鸣斩击近战蓄满量按住长剑护盾能量读取区敌来袭归终已无可的章节存档读取没有无法写入本地进度载上一章已保存，探索区域空格左不令以休会体依则初利加变叠和在实对少循或把挡撞改条永添环留眠碰胜至被规象赖远都链风望原失落的回廊你已完成旅途天穹碎片本章完成继续下一章再玩一次返回本章关卡已结束行动受阻时间耗尽生命耗尽坠入深水任务失败上个检查点重试重新出发暂停游戏操作指南继续前进移动镜头视角转向瞄准鼠标右键拖动方向键疾跑跳跃闪避交互能量射击普通攻击锁定敌人靠近信标激活拾取晶石宝物治疗泉收集到达目标触发门已开启唤醒解锁关闭守卫倒下击退敌人消灭自动演示真人接管输入即可退出开关声音静音显示隐藏界面返回重开关卡长按按住轻按冲刺施放释放一击下潜确认使用蓄能值强度场景保存记录当前位置距离米秒分得用时积分巡航回放中任意按键接管向北南西东帮助开启记录已更新已启用需要清除所有抵达目的地前往攻击飞行目标信号修复重新开始点击主菜单切换地图验证未提供路线自由探索运行下一段手动接管靠近按下·—◆×，。 /＋：！・当前关卡已记录检查点播放原路收集点燃剩余受伤后复活重来章目标返回旅程目的高地充能射击完成进度向导事件公里挑战结束按关闭自动试玩游戏已暂停从头再来静音与恢复已关闭切换自动移动重置从检查点恢复状态";
pub struct Hud{pub verts:Vec<UiVertex>,pub chars:Vec<char>,index:BTreeMap<char,usize>}
fn glyph_width(c:char,size:f32)->f32{
 if c==' '{size*0.352}else if !c.is_ascii(){size*1.04}else if "il.I!|:'".contains(c){size*0.344}else if "MW@%".contains(c){size*0.93}else if c.is_ascii_uppercase(){size*0.69}else{size*0.604}
}
pub fn measure(s:&str,sz:f32)->f32{s.chars().map(|c|glyph_width(c,sz)).sum()}
fn rgba(c:u32,a:f32)->[u8;4]{[(c>>16)as u8,(c>>8)as u8,c as u8,(a*255.).round().clamp(0.,255.)as u8]}
impl Hud{
 pub fn new(s:&Scene)->Self{
  let mut chars=vec![];let mut index=BTreeMap::new();
  let mut add=|c:char|{if !index.contains_key(&c)&&chars.len()<1024{index.insert(c,chars.len());chars.push(c);}};
  for c in (32u8..127).map(char::from).chain(WORDS.chars()).chain(s.title.chars()).chain(s.brief.chars()).chain(s.chapter.chars()){add(c)}
  for q in &s.items{for c in q.name.chars(){add(c)}}
  for r in &s.rules{if let Effect::Message(m)|Effect::Task(m)=&r.effect{for c in m.chars(){add(c)}}if let Effect::Speech(from,speech)=&r.effect{for c in from.chars().chain(speech.chars()){add(c)}}}
  Self{verts:Vec::with_capacity(7000),chars,index}
 }
 fn quad(&mut self,points:[[f32;2];4],colors:[[u8;4];4],uv:[f32;4]){
  let [u0,v0,u1,v1]=uv;let uv=[[u0,v0],[u1,v0],[u1,v1],[u0,v1]];
  for j in [0,1,2,0,2,3]{self.verts.push(UiVertex{x:points[j][0],y:points[j][1],u:uv[j][0],v:uv[j][1],c:colors[j]});}
 }
 fn grad(&mut self,x:f32,y:f32,w:f32,h:f32,c:u32,a:[f32;4]){self.quad([[x,y],[x+w,y],[x+w,y+h],[x,y+h]],a.map(|f|rgba(c,f)),[-1.;4]);}
 fn rect(&mut self,x:f32,y:f32,w:f32,h:f32,c:u32,a:f32){self.grad(x,y,w,h,c,[a;4])}
 fn triangle(&mut self,a:[f32;2],b:[f32;2],d:[f32;2],c:u32,k:f32){for [x,y]in [a,b,d]{self.verts.push(UiVertex{x,y,u:-1.,v:-1.,c:rgba(c,k)})}}
 fn line(&mut self,x:f32,y:f32,xx:f32,yy:f32,w:f32,c:u32,a:f32){let d=((x-xx).powi(2)+(y-yy).powi(2)).sqrt().max(0.001);
 let b=(yy-y)*w*0.5/d;let h=(x-xx)*w*0.5/d;self.quad([[x-b,y-h],[xx-b,yy-h],[xx+b,yy+h],[x+b,y+h]],[rgba(c,a);4],[-1.;4]);}
 fn arc(&mut self,x:f32,y:f32,r:f32,start:f32,len:f32,w:f32,c:u32,k:f32){let n=((r*len.abs()*0.28)as i32).clamp(10,100);let mut a=start;
 for j in 1..=n{let b=start+len*j as f32/n as f32;self.line(x+a.cos()*r,y+a.sin()*r,x+b.cos()*r,y+b.sin()*r,w,c,k);a=b;}}
 fn ring(&mut self,x:f32,y:f32,r:f32,w:f32,c:u32,k:f32){self.arc(x,y,r,0.,TAU,w,c,k)}
 fn disk(&mut self,x:f32,y:f32,r:f32,c:u32,k:f32){let mut q=[x+r,y];for j in 1..=48{let a=j as f32*TAU/48.;let p=[x+r*a.cos(),y+r*a.sin()];self.triangle([x,y],q,p,c,k);q=p;}}
 fn diamond(&mut self,x:f32,y:f32,r:f32,w:f32,c:u32,a:f32){let p=[(0.,-r),(r,0.),(0.,r),(-r,0.),(0.,-r)];for pair in p.windows(2){self.line(x+pair[0].0,y+pair[0].1,x+pair[1].0,y+pair[1].1,w,c,a)}}
 fn jewel(&mut self,x:f32,y:f32,r:f32,c:u32){self.quad([[x,y-r],[x+r*0.72,y],[x,y+r],[x-r*0.72,y]],[rgba(c,1.);4],[-1.;4]);}
 fn raw(&mut self,mut x:f32,y:f32,size:f32,s:&str,c:u32,a:f32){
  let span=size*64./46.;
  for ch in s.chars(){let advance=glyph_width(ch,size);let i=self.index.get(&ch).copied().unwrap_or(self.index[&'?']);
   if ch!=' '{let(u,v)=((i%32)as f32/32.,(i/32)as f32/32.);let delta=1./32.;let pad=0.8/2048.;
    let left=x+(advance-span)*0.5;let top=y-span*0.5;
    self.quad([[left,top],[left+span,top],[left+span,top+span],[left,top+span]],[rgba(c,a);4],[u+pad,v+pad,u+delta-pad,v+delta-pad]);}
   x+=advance;
  }
 }
 fn text(&mut self,x:f32,y:f32,size:f32,s:&str,c:u32,a:f32){self.raw(x+1.,y+2.,size,s,0x061424,a*0.73);self.raw(x,y,size,s,c,a)}
 fn center(&mut self,x:f32,y:f32,size:f32,s:&str,c:u32,a:f32){self.text(x-measure(s,size)*0.5,y,size,s,c,a)}
 fn key(&mut self,x:f32,y:f32,w:f32,k:&str){self.rect(x-w*0.5,y-13.,w,26.,0xf5f1df,0.91);let size=if k.len()>=4{14.}else{17.};self.raw(x-measure(k,size)*0.5,y,size,k,0x162731,1.);}
 fn badge(&mut self,x:f32,y:f32,r:f32,c:u32){
  self.disk(x,y,r*0.93,DARK,0.84);self.ring(x,y,r,0.95,c,0.9);self.ring(x,y,r*0.78,1.,c,0.44);
  for i in 0..8{let a=i as f32*PI*0.25;let(s,k)=a.sin_cos();let q=if i%2==0{1.21}else{0.92};self.line(x+k*r*0.56,y+s*r*0.56,x+k*r*q,y+s*r*q,1.5,c,0.9);}
  self.diamond(x,y,r*0.61,2.1,c,1.);self.jewel(x,y,r*0.36,c);
 }
 fn compass(&mut self,s:&Scene,b:&Sim){
  let x=800.;let y=51.;
  self.grad(x-249.,y-1.,249.,1.5,PAPER,[0.,0.65,0.65,0.]);self.grad(x,y-1.,249.,1.5,PAPER,[0.65,0.,0.,0.65]);
  for i in 0..24{let a=i as f32*PI/12.;let d=wrap(a-b.yaw);if d.abs()>1.52{continue}
   let q=x+158.*d;let alpha=1.-smooth(1.,1.5,d.abs());self.rect(q,y-4.,1.5,if i%3==0{12.}else{6.},0xfff3d9,alpha);
   if i%6==0{self.center(q,y-17.,16.,["N","E","S","W"][i/6],PAPER,alpha);}
  }
  self.triangle([x-5.,y+11.],[x+5.,y+11.],[x,y+4.],PAPER,1.);
  if let Some(i)=b.goal(s){
   let a=wrap((b.entities[i].p-b.pos).az()-b.yaw);
   let u=x+158.*a.clamp(-1.48,1.48);self.diamond(u,y,8.,2.3,0x332626,0.92);self.jewel(u,y,8.,GOLD);
   if a.abs()>1.48{let m=a.signum();self.triangle([u+14.*m,y],[u+7.*m,y-3.5],[u+7.*m,y+3.5],GOLD,1.);}
  }
 }
 fn marker(&mut self,s:&Scene,b:&Sim,cam:&Camera){
  if let Some(i)=b.goal(s){
   let q=&b.entities[i];let a=&s.items[i];let d=b.pos.range(q.p);
   let at=q.p+Z*if a.kind==Kind::Exit{4.4}else if a.kind.enemy(){3.12}else{2.35};
   if let Some([x,y])=cam.screen(at){
    if (44.0..1556.).contains(&x)&&(125.0..748.).contains(&y)&&d>a.radius*0.85{
     self.diamond(x,y,11.,3.6,DARK,0.76);self.diamond(x,y,10.,2.3,GOLD,1.);self.jewel(x,y,5.,PAPER);
     let text=format!("{}  {:0.0} m",a.name,d);let w=measure(&text,17.)+23.;
     let cx=x.clamp(w*0.5+16.,1584.-w*0.5);self.rect(cx-w*0.5,y-41.,w,25.,DARK,0.61);self.center(cx,y-29.,17.,&text,PAPER,1.);
    }
   }
  }
  let target=b.aim_target(s,s.reach);
  for (i,a) in s.items.iter().enumerate(){
   let q=&b.entities[i];if !a.kind.enemy()||!q.active||q.done||b.pos.range(q.p)>24.{continue}
   if !b.space(s).visible(b.pos+Z*1.25,q.p+Z*1.13){continue}
   if let Some([x,y])=cam.screen(q.p+Z*if a.kind==Kind::Drone{2.33}else{2.83}){
    if (80.0..1520.).contains(&x)&&(85.0..800.).contains(&y){
     let w=if a.kind==Kind::Boss{154.}else if a.kind==Kind::Warden{94.}else{64.};
     self.rect(x-w*0.5-1.,y-2.,w+2.,7.,DARK,0.84);self.rect(x-w*0.5,y-1.,w*(q.hp/a.health),4.,if q.flash>0{PAPER}else{0xff7459},1.);
     if q.charge>0{self.center(x,y-18.,23.,"!",0xffac5a,1.);}
    }
   }
   if Some(i)==target{if let Some([x,y])=cam.screen(q.p+Z*1.31){
    for j in 0..4{self.arc(x,y,26.,j as f32*PI*0.5+0.51,0.56,2.1,GOLD,0.96);}
   }}
  }
 }
 fn controls(&mut self,b:&Sim,replay:bool,mute:bool,has_tape:bool){
  self.grad(0.,755.,1600.,145.,0x031322,[0.,0.,0.74,0.74]);
  let info=if replay{"自动试玩  ·  移动即可接管"}
  else if has_tape&&b.tick==0{"WASD 移动    右键 视角    空格 跳跃    P 自动试玩    F1 帮助"}
  else{"WASD 移动    右键 视角    空格 跳跃    Shift 疾跑    F1 帮助"};
  self.center(737.,854.,16.,info,PAPER,0.93);
  let choices=[("F","共鸣",b.energy>=0.999),("K","斩击",b.slash==0),("Q","闪避",b.cooldown==0),("E","交互",b.prompt.is_some()),("J","射击",b.attack==0)];
  for(i,(key,label,active))in choices.iter().enumerate(){let x=1141.+i as f32*90.;let y=796.;
   let c=if *active{GOLD}else{0xb1c2bb};
   self.disk(x,y,30.,DARK,0.67);self.ring(x,y,31.5,1.7,c,0.82);
   self.ring(x,y,27.,0.75,c,0.36);
   if i==0{self.arc(x,y,25.,-PI*0.5,TAU*b.energy,2.8,MINT,1.);self.diamond(x,y,14.,2.,c,1.);self.diamond(x,y,8.,1.5,c,1.);}
   if i==1{self.line(x-12.,y+13.,x+13.,y-13.,3.,c,1.);self.line(x-13.,y+1.,x-1.,y+13.,3.,c,1.);self.line(x-4.,y+1.,x+12.,y-12.,2.,c,0.9);}
   if i==2{for k in [-1.,1.]{let a=x+k*5.;self.line(a-4.,y-11.,a+5.,y,2.6,c,1.);self.line(a+5.,y,a-4.,y+11.,2.6,c,1.);}}
   if i==3{self.diamond(x,y,15.,2.,c,1.);self.jewel(x,y,7.,c);}
   if i==4{self.ring(x,y,10.,1.6,c,1.);self.disk(x,y,3.2,c,1.);for j in 0..4{let a=PI*0.5*j as f32;self.line(x+a.cos()*7.,y+a.sin()*7.,x+a.cos()*16.,y+a.sin()*16.,1.8,c,1.);}}
   self.key(x-16.,y+50.,23.,key);self.text(x+1.,y+50.,15.,label,PAPER,0.97);
  }
  if mute{self.text(1492.,33.,16.,"M  静音",PAPER,0.9);}
 }
 fn plate(&mut self,s:&Scene,b:&Sim,help:bool,checkpoint:bool,ending:bool){
  self.rect(0.,0.,1600.,900.,0x061522,0.56);
  self.rect(408.,165.,784.,570.,0x091d27,0.942);
  self.rect(408.,165.,784.,2.,GOLD,0.93);self.rect(408.,733.,784.,2.,GOLD,0.93);
  self.badge(800.,220.,26.,GOLD);
  if help{
   self.center(800.,285.,34.,"游戏已暂停",PAPER,1.);
   for (j,(l,r))in [("WASD    /    Shift","移动  /  疾跑"),("方向键    /    右键拖动","视角"),("空格    /    Q","跳跃  /  闪避"),("J    /    鼠标左键","瞄准射击"),("K    /    F","近战斩击  /  能量共鸣"),("E    /    M","交互  /  静音"),("R    /    T","从检查点恢复  /  从头再来"),("P    /    H","自动试玩  /  隐藏界面"),("L    /    Enter","读取存档  /  继续下一章")].iter().enumerate(){
    let y=335.+j as f32*35.;self.text(522.,y,20.,l,GOLD,1.);self.text(846.,y,20.,r,PAPER,1.);
   }
   self.center(800.,666.,23.,"Esc   /   F1     继续游戏",MINT,1.);
  }else{
   let win=b.phase==Phase::Won;
   self.center(800.,299.,42.,if win&&ending{"你已完成旅途"}else if win{"本章完成"}else{&b.fail},if win{GOLD}else{0xff997a},1.);
   let caption=super::runtime::label(s);self.center(800.,366.,(685./measure(&caption,1.)).min(24.),&caption,PAPER,0.93);
   self.rect(595.,405.,410.,1.,GOLD,0.53);
   self.center(800.,470.,25.,&format!("用时  {:0.1} 秒       积分  {}",b.time(),b.score),PAPER,1.);
   self.center(800.,553.,21.,if !win&&checkpoint{"R    从检查点恢复"}else{"R    再玩一次"},MINT,1.);
   self.center(800.,610.,18.,if s.route.is_empty(){"T   从头再来"}else{"T   从头再来      /      P   自动试玩"},PAPER,0.85);
  }
 }
 pub fn draw(&mut self,s:&Scene,b:&Sim,cam:&Camera,help:bool,replay:bool,mute:bool,checkpoint:bool,hide:bool,ending:bool){
  self.verts.clear();
  if hide&&b.phase==Phase::Playing&&!help{return}
  if b.shot.is_some()&&!help&&b.phase==Phase::Playing{
   self.rect(0.,0.,1600.,46.,0x03111a,0.97);
   self.rect(0.,854.,1600.,46.,0x03111a,0.97);
   self.center(800.,877.,19.,b.task(s),PAPER,1.);
   self.text(1325.,877.,16.,"WASD  移动即可接管",GOLD,0.97);
   return
  }
  self.grad(0.,0.,1600.,152.,0x031722,[0.68,0.68,0.,0.]);
  self.grad(0.,0.,500.,158.,0x041825,[0.43,0.,0.,0.]);
  self.badge(77.,70.,29.,GOLD);
  let label=if s.chapter.is_empty(){s.title.clone()}else{s.chapter.clone()};
  let size=(359./measure(&label,1.)).min(27.);
  self.text(127.,49.,size,&label,GOLD,1.);
  let task=b.task(s);
  let size=(445./measure(task,1.)).min(20.);
  self.text(127.,84.,size,task,PAPER,0.98);
  self.compass(s,b);
  self.marker(s,b,cam);
  if s.duration>0{let secs=(s.duration.saturating_sub(b.tick)+59)/60;self.center(1450.,64.,30.,&format!("{:02} : {:02}",secs/60,secs%60),if secs<15{0xff8553}else{PAPER},1.);}
  else{let n=s.items.iter().enumerate().filter(|(_,a)|matches!(a.kind,Kind::Relay|Kind::Relic|Kind::Crystal)).collect::<Vec<_>>();
   if !n.is_empty(){let collected=n.iter().filter(|(i,_)|b.entities[*i].done).count();self.diamond(1414.,61.,13.,1.6,GOLD,1.);self.jewel(1414.,61.,7.,GOLD);self.text(1442.,61.,24.,&format!("{collected} / {}",n.len()),PAPER,0.95);}
  }
  self.controls(b,replay,mute,!s.route.is_empty());
  let x=74.;let y=814.;
  self.text(x,y-24.,18.,&format!("{:0.0}  /  {:0.0}",b.hp,s.max_hp),PAPER,1.);
  self.grad(x,y,277.,12.,0x0b1921,[0.84,0.67,0.69,0.89]);
  let hp=(b.hp/s.max_hp).clamp(0.,1.);
  self.rect(x+2.,y+2.,273.*hp,8.,if hp>0.28{MINT}else{0xff7057},1.);
  self.rect(x+2.,y+2.,273.*hp,2.,PAPER,0.43);
  self.rect(x,y+19.,210.,5.,DARK,0.8);self.rect(x+1.,y+20.,208.*b.stamina,3.,GOLD,0.96);
  self.jewel(57.,y+5.,11.,MINT);
  if b.tick<b.until&&!b.toast.is_empty(){
   let text=&b.toast;let w=measure(text,21.)+66.;let a=((b.until-b.tick)as f32/18.).min(1.);
   self.rect(800.-w*0.5,127.,w,43.,DARK,0.73*a);self.center(800.,148.,21.,text,GOLD,a);
  }
  if b.tick<b.spoke_until&&!b.speech.is_empty()&&b.phase==Phase::Playing{
   let base=if b.prompt.is_some(){598.}else{714.};let u=((b.spoke_until-b.tick) as f32/24.).min(1.);
   let sz=(890./measure(&b.speech,1.)).min(22.);let w=measure(&b.speech,sz).max(measure(&b.speaker,19.)+24.)+80.;
   self.grad(800.-w*0.5,base-42.,w,78.,0x08181d,[0.35*u,0.35*u,0.82*u,0.82*u]);
   self.center(800.,base-22.,19.,&b.speaker,GOLD,u);
   self.center(800.,base+10.,sz,&b.speech,PAPER,u);
  }
  if let Some(i)=b.prompt{
   let txt=format!("激活  {}",s.items[i].name);let w=measure(&txt,21.)+93.;
   self.rect(800.-w*0.5,648.,w,52.,DARK,0.87);self.key(800.-w*0.5+31.,674.,28.,"E");self.text(800.-w*0.5+60.,674.,21.,&txt,PAPER,1.);
  }
  if b.hit>0{for i in 0..4{let k=PI*0.5*i as f32+PI*0.25;self.line(800.+k.cos()*5.,450.+k.sin()*5.,800.+k.cos()*14.,450.+k.sin()*14.,2.4,PAPER,0.94);}}
  if help||b.phase!=Phase::Playing{self.plate(s,b,help,checkpoint,ending);}
 }
}
impl Hud {
 pub fn next_chapter(&mut self){
  self.rect(567.,634.,466.,42.,DARK,0.96);
  self.center(800.,655.,22.,"Enter     继续下一章",GOLD,1.);
 }
 /// Add a compact capture-only performance panel. It is intentionally fed by
 /// the caller so the scene protocol remains unchanged.
 pub fn frame_overlay(&mut self,frame_ms:Option<f64>,gpu_ms:Option<f64>){
  let frame=frame_ms.map_or("--".to_owned(),|v|format!("{v:.2}"));
  let gpu=gpu_ms.map_or("--".to_owned(),|v|format!("{v:.2}"));
  self.rect(1212.,12.,374.,34.,DARK,0.82);
  self.text(1226.,29.,16.,&format!("FRAME {frame} ms   GPU {gpu} ms"),PAPER,0.98);
 }
}
