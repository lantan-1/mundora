//! Spec 2: all references and resource bounds are checked before execution.
use super::math::*;
#[path="spline_spec.rs"] mod paths;
use std::collections::{BTreeMap,BTreeSet};
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Error{pub code:&'static str,pub line:usize,pub message:String,pub fix:String}
pub type R<T>=Result<T,Error>;
pub fn err(code:&'static str,line:usize,msg:impl Into<String>,fix:impl Into<String>)->Error{Error{code,line,message:msg.into(),fix:fix.into()}}
#[derive(Copy,Clone,Debug,PartialEq,Eq)]
pub enum Biome{Meadow,Desert,Frost,Isles}
#[derive(Copy,Clone,Debug,PartialEq,Eq)]
pub enum Sky{Day,Dusk,Night,Dawn}
#[derive(Copy,Clone,Debug,PartialEq,Eq)]
pub enum Kind{Boss,Relic,Relay,Exit,Crystal,Fire,Camp,Drone,Warden,Pad,Zone,Heal,Timer}
impl Kind{pub fn enemy(self)->bool{matches!(self,Self::Drone|Self::Warden|Self::Boss)}
pub fn name(self)->&'static str{match self{Self::Boss=>"boss",Self::Relic=>"relic",Self::Relay=>"relay",Self::Exit=>"exit",Self::Crystal=>"crystal",Self::Fire=>"hazard",Self::Camp=>"camp",Self::Drone=>"drone",Self::Warden=>"warden",Self::Pad=>"pad",Self::Zone=>"zone",Self::Heal=>"heal",Self::Timer=>"timer"}}}
#[derive(Clone,Debug)]
pub struct Item{pub id:String,pub kind:Kind,pub p:V,pub radius:f32,pub health:f32,pub speed:f32,pub damage:f32,pub sight:f32,pub name:String,pub line:usize}
#[derive(Copy,Clone,Debug,PartialEq,Eq)]
pub enum Solid{None,Box,Round,Ramp,Gate}
#[derive(Clone,Debug)]
pub struct Piece{pub slots:BTreeMap<u16,(Material,usize)>,pub source:Option<Transform>,pub absolute:bool,pub id:String,pub shape:String,pub mat:Material,pub p:V,pub size:V,pub yaw:f32,pub solid:Solid,pub line:usize}
#[derive(Clone,Debug)]
pub struct Scatter{pub line:usize,pub style:String,pub p:V,pub radius:f32,pub count:usize,pub scale:f32}
#[derive(Clone,Debug)]
pub struct Islet{pub p:V,pub rad:V,pub z:f32,pub beach:f32,pub axis:V}
#[derive(Clone,Debug)]
pub struct Trail{pub width:f32,pub points:Vec<V>}
#[derive(Copy,Clone,Debug,PartialEq)]
pub struct Material{pub color:u32,pub rough:f32,pub metal:f32,pub glow:f32,pub tex:u8}
impl Material{
 pub fn flat(color:u32)->Self{Self{color,rough:0.82,metal:0.,glow:0.,tex:0}}
 pub fn metal(color:u32)->Self{Self{color,rough:0.32,metal:0.73,glow:0.,tex:0}}
 pub fn glow(color:u32,e:f32)->Self{Self{color,rough:0.45,metal:0.,glow:e,tex:0}}
 pub fn scale(self,k:f32)->Self{Self{color:tint(self.color,k),..self}}
 pub fn style(self,tex:u8)->Self{Self{tex,..self}}
}
#[derive(Clone,Debug)]
pub struct Asset{pub id:String,pub path:String,pub line:usize}
#[derive(Clone,Debug,PartialEq)]
pub enum Effect{Shot(usize),Task(String),Play(usize),Paint(usize,u16,Material),Speech(String,String),Open(usize),Win,Lose,Score(i32),Heal(f32),Save,Message(String),Enable(usize),Disable(usize),Objective(usize),Sound(u8),Teleport(usize)}
#[derive(Clone,Debug)]
pub struct Rule{pub requires:Vec<usize>,pub effect:Effect,pub line:usize}
#[derive(Clone,Copy,Debug)]
pub struct Viewpoint{pub eye:V,pub at:V,pub fov:f32}
#[derive(Clone,Debug)]
pub struct Shot{pub id:String,pub ticks:u32,pub blend:super::ue_blend::Blend,pub from:Viewpoint,pub to:Viewpoint,pub rail:Option<super::ue_spline::Rail>}
impl Shot{
 pub fn sample(&self,elapsed:u32)->Viewpoint{
  let t=self.blend.at(elapsed as f32/(self.ticks-1)as f32);
  if let Some(rail)=&self.rail{
   let (eye,at)=rail.at(t,self.from.at);
   return Viewpoint{eye,at,fov:mix(self.from.fov,self.to.fov,t)}
  }
  Viewpoint{eye:self.from.eye.lerp(self.to.eye,t),at:self.from.at.lerp(self.to.at,t),fov:mix(self.from.fov,self.to.fov,t)}
 }
}
#[derive(Clone,Debug)]
pub struct Scene {
 pub shots:Vec<Shot>,
 pub splines:BTreeMap<String,std::sync::Arc<super::ue_spline::Spline>>,
 pub travel:BTreeMap<usize,super::ue_spline::Travel>,
 pub cued:BTreeSet<usize>,pub paintable:BTreeSet<usize>,
 pub stage:Option<(f32,u32)>,pub islands:Vec<Islet>,pub reach:f32,pub tracks:Vec<super::rig::Track>,pub title:String,pub chapter:String,pub brief:String,pub seed:u32,pub biome:Biome,pub sky:Sky,pub extent:f32,pub relief:f32,pub sea:f32,
 pub sun:V,pub fog:f32,pub exposure:f32,pub density:f32,pub weather:f32,
 pub spawn:V,pub yaw:f32,pub speed:f32,pub jump:f32,pub max_hp:f32,pub damage:f32,pub arm:f32,pub pitch:f32,pub fov:f32,
 pub accent:u32,pub cloth:u32,pub duration:u32,pub items:Vec<Item>,pub pieces:Vec<Piece>,pub scatters:Vec<Scatter>,pub trails:Vec<Trail>,pub rules:Vec<Rule>,pub dormant:Vec<usize>,pub route:Vec<usize>,pub assets:Vec<Asset>,pub textures:Vec<Asset>,pub route_line:usize,pub spawn_line:usize,
}
impl Default for Scene{
 fn default()->Self{Self{shots:Vec::new(),splines:BTreeMap::new(),travel:BTreeMap::new(),cued:BTreeSet::new(),paintable:BTreeSet::new(),stage:None,islands:vec![],reach:18.,tracks:vec![],title:String::new(),chapter:String::new(),brief:String::new(),seed:55,biome:Biome::Meadow,sky:Sky::Day,extent:56.,relief:1.,sea:-3.6,sun:v(-0.45,0.6,0.65).norm(),fog:0.012,exposure:1.,density:1.,weather:0.,spawn:O,yaw:0.,speed:5.4,jump:7.6,max_hp:100.,damage:27.,arm:5.6,pitch:13f32.to_radians(),fov:58f32.to_radians(),accent:0x76f8de,cloth:0xb62e22,duration:0,items:vec![],pieces:vec![],scatters:vec![],trails:vec![],rules:vec![],dormant:vec![],route:vec![],assets:vec![],textures:vec![],route_line:0,spawn_line:0}}
}
pub const SHAPES:&[&str]=&["box","sphere","pillar","cone","ramp","rock","pine","cypress","tree","arch","spire","ring","ruin","tower","banner","lantern","bridge","obelisk","shrine","wall","crystal","mill","house","gate","platform","disc","collider","temple","palm","brazier","sail"];
pub const KINDS:&[&str]=&["relic","relay","exit","crystal","hazard","camp","drone","warden","boss","pad","zone","heal","timer"];
fn ident(s:&str)->bool{!s.is_empty()&&s.len()<=40&&s.as_bytes()[0].is_ascii_alphabetic()&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_'||b==b'-')&&s!="start"}
fn color(s:&str,l:usize)->R<u32>{if s.len()==6&&s.bytes().all(|b|b.is_ascii_hexdigit()){Ok(u32::from_str_radix(s,16).unwrap())}else{Err(err("E_COLOR",l,format!("无效颜色 {s}"),"请写六位 RGB，例如 C04828"))}}
fn limit(s:String,n:usize,l:usize)->R<String>{if s.is_empty()||s.chars().any(|c|c.is_control())||s.chars().count()>n{Err(err("E_TEXT",l,"文本为空、过长或包含控制符",format!("使用 1 到 {n} 个可见字符")))}else{Ok(s)}}
pub fn safe_path(s:&str)->bool{!s.is_empty()&&s.len()<=240&&!s.starts_with('/')&&!s.contains(['\\',':','*','?','"','<','>','|'])&&s.split('/').all(|p|!p.is_empty()&&p!="."&&p!=".."&&!p.ends_with(['.',' '])&&!p.chars().any(|c|c.is_control()))}
struct Row<'a>{t:Vec<&'a str>,l:usize}
impl Row<'_>{
 fn invalid(&self,form:&str)->Error{err("E_SYNTAX",self.l,format!("指令 {} 的参数不完整或不受支持",self.t[0]),form)}
 fn count(&self,n:usize,form:&str)->R<()>{if self.t.len()!=n{Err(self.invalid(form))}else{Ok(())}}
 fn f(&self,i:usize,a:f32,b:f32)->R<f32>{let s=self.t.get(i).copied().unwrap_or("");s.parse::<f32>().ok().filter(|x|x.is_finite()&&(a..=b).contains(x)).ok_or_else(||err("E_RANGE",self.l,format!("{} 第 {} 个参数 {} 越界",self.t[0],i,s),format!("数值范围 {a} 到 {b}")))}
 fn angle(&self,i:usize)->R<f32>{Ok(self.f(i,-3600.,3600.)?.to_radians())}
 fn n(&self,i:usize,a:u32,b:u32)->R<u32>{let s=self.t.get(i).copied().unwrap_or("");s.parse::<u32>().ok().filter(|x|(a..=b).contains(x)).ok_or_else(||err("E_RANGE",self.l,format!("无效整数 {s}"),format!("整数范围 {a} 到 {b}")))}
 fn xy(&self,i:usize)->R<V>{Ok(v(self.f(i,-2048.,2048.)?,self.f(i+1,-2048.,2048.)?,0.))}
 fn text(&self,i:usize,max:usize)->R<String>{limit(self.t.get(i..).unwrap_or_default().join(" "),max,self.l)}
}
impl Scene{
 pub fn item(&self,id:&str)->Option<usize>{self.items.iter().position(|a|a.id==id)}
 pub fn height(&self,p:V)->f32{
  if let Some((height,_))=self.stage{return height}
  let (x,y)=(p.x,p.y);let s=self.seed;
  let roll=(noise(x*0.043,y*0.043,s)*0.88+noise(x*0.101,y*0.101,s^0xd2)*0.19+noise(x*0.3,y*0.3,s^33)*0.038)*self.relief;
  if !self.islands.is_empty(){
   let mut z=self.sea-5.5;
   for island in &self.islands{
    let q=(p-island.p).flat();let r=island.rad;
    let a=q.dot(island.axis)/r.y;let b=q.dot(v(island.axis.y,-island.axis.x,0.))/r.x;
    let k=(a*a+b*b).sqrt();
    let slope=smooth(1.-island.beach,1.12,k+roll*0.066);
    z=z.max(mix(island.z+roll,self.sea-5.5,slope));
   }return z
  }
  let d=p.flat().len()/self.extent;
  let coast=smooth(0.77,1.05,d+0.065*noise(x*0.06,y*0.06,s^131));
  roll - coast*if self.biome==Biome::Isles{9.}else{3.2}
 }
 pub fn deck(&self,p:V,r:f32)->V{
  let mut q=p;
  for t in &self.pieces{if t.solid==Solid::Box&&matches!(t.shape.as_str(),"bridge"|"platform"){
   let a=t.frame().local(p);if a.x.abs()<=t.size.x*0.5+r&&a.y.abs()<=t.size.y*0.5+r{q.z=q.z.max(t.p.z+t.size.z)}
  }}q
 }
 pub fn normal(&self,p:V)->V{let d=0.17;v(self.height(p-X*d)-self.height(p+X*d),self.height(p-Y*d)-self.height(p+Y*d),2.*d).norm()}
 pub fn ground(&self,p:V)->V{p+Z*self.height(p)}
 pub fn parse(src:&str)->R<Self>{
  if src.len()>262144{return Err(err("E_SIZE",0,"场景规格超过 256 KiB","拆分为较小的场景"))}
  let mut s=Self::default();let mut single=BTreeSet::new();let mut names=BTreeSet::new();let mut materials=BTreeMap::new();
  let mut late=vec![];let mut first=true;let mut lighting=false;let mut scatter_count=0;
  for (i,raw) in src.trim_start_matches('\u{feff}').lines().enumerate(){
   let row=raw.trim();if row.is_empty()||row.starts_with('#'){continue}
   let l=i+1;let r=Row{l,t:row.split_whitespace().collect()};let f=&r.t;let op=f[0];
   if first&&row!="spec 2"{return Err(err("E_VERSION",l,"三维场景缺少版本声明","第一条指令使用 spec 2"))}first=false;
   if matches!(op,"spec"|"title"|"chapter"|"brief"|"seed"|"world"|"sky"|"light"|"weather"|"density"|"stage"|"spawn"|"player"|"reach"|"camera"|"colors"|"limit"|"route")&&!single.insert(op){return Err(err("E_DUPLICATE",l,format!("重复的 {op} 指令"),"同类全局指令仅保留一条"))}
   if matches!(op,"part"|"uepart"|"ueframe"|"node"|"enemy"|"asset"|"texture"|"material"|"timer"|"shot"|"spline"|"railshot"){
    let id=f.get(1).copied().unwrap_or("");
    if !ident(id)||!names.insert(id){return Err(err("E_ID",l,format!("标识符 {id} 重复或无效"),"使用字母开头、至多 40 位的唯一英文标识符，可含数字、下划线和连字符"))}
   }
   match op{
    "spec"=>{},
    "title"=>s.title=r.text(1,24)?,
    "chapter"=>s.chapter=r.text(1,42)?,
    "brief"=>s.brief=r.text(1,46)?,
    "seed"=>{r.count(2,"seed 517")?;s.seed=r.n(1,0,u32::MAX)?;},
    "world"=>{r.count(5,"world meadow|desert|frost|isles 半径 起伏 水面高度")?;s.biome=match f[1]{"meadow"=>Biome::Meadow,"desert"=>Biome::Desert,"frost"=>Biome::Frost,"isles"=>Biome::Isles,_=>return Err(r.invalid("world meadow 56 1 -3"))};s.extent=r.f(2,12.,180.)?;s.relief=r.f(3,0.,4.)?;s.sea=r.f(4,-40.,5.)?;},
    "sky"=>{r.count(2,"sky day|dusk|night|dawn")?;s.sky=match f[1]{"day"=>Sky::Day,"dusk"=>Sky::Dusk,"night"=>Sky::Night,"dawn"=>Sky::Dawn,_=>return Err(r.invalid("sky day|dusk|night|dawn"))};},
    "light"=>{r.count(5,"light 方位角 仰角 雾密度 曝光")?;let a=r.angle(1)?;let p=r.f(2,6.,85.)?.to_radians(); s.sun=forward(a)*p.cos()+Z*p.sin();s.fog=r.f(3,0.001,0.08)?;s.exposure=r.f(4,0.2,3.)?;lighting=true;},
    "weather"=>{r.count(2,"weather 强度")?;s.weather=r.f(1,0.,1.)?;},
    "stage"=>{r.count(3,"stage 地面高度 RGB")?;s.stage=Some((r.f(1,-40.,180.)?,color(f[2],l)?));},
    "density"=>{r.count(2,"density 植被密度")?;s.density=r.f(1,0.,1.5)?;},
    "spawn"=>{r.count(4,"spawn x y 方向角")?;s.spawn=r.xy(1)?;s.yaw=r.angle(3)?;s.spawn_line=l;},
    "player"=>{r.count(5,"player 跑速 跳跃速度 生命值 攻击力")?;s.speed=r.f(1,1.,14.)?;s.jump=r.f(2,0.,16.)?;s.max_hp=r.f(3,1.,2000.)?;s.damage=r.f(4,0.,1000.)?;},
    "reach"=>{r.count(2,"reach 射程")?;s.reach=r.f(1,3.,45.)?;},
    "camera"=>{r.count(4,"camera 跟随距离 俯角 垂直视场角")?;s.arm=r.f(1,1.5,16.)?;s.pitch=r.f(2,-24.,74.)?.to_radians();s.fov=r.f(3,33.,90.)?.to_radians();},
    "colors"=>{r.count(3,"colors 光效颜色 披风颜色")?;s.accent=color(f[1],l)?;s.cloth=color(f[2],l)?;},
    "limit"=>{r.count(2,"limit 秒")?;s.duration=r.n(1,1,3600)?*60;},
    "asset"|"texture"=>{r.count(3,"asset 名称 相对路径，或 ue/BasicShapes/Cube.uasset")?;if !safe_path(f[2])||SHAPES.contains(&f[1]){return Err(err("E_ASSET_PATH",l,"路径不安全或使用了保留形状名","使用项目内相对路径，UE 路径以前缀 ue/ 开头"))}let a=Asset{id:f[1].into(),path:f[2].into(),line:l};if op=="asset"{s.assets.push(a)}else{s.textures.push(a)}},
    "material"=>{if !(6..=7).contains(&f.len()){return Err(r.invalid("material 名称 RRGGBB 粗糙度 金属度 自发光 [纹理名]"))}let tex=if f.len()==7{let ix=s.textures.iter().position(|a|a.id==f[6]).ok_or_else(||err("E_REFERENCE",l,"纹理未声明","在材质之前声明 texture"))?;if ix>=8{return Err(r.invalid("最多声明 8 张纹理"))}32+ix as u8}else{0};materials.insert(f[1],Material{color:color(f[2],l)?,rough:r.f(3,0.04,1.)?,metal:r.f(4,0.,1.)?,glow:r.f(5,0.,8.)?,tex});},
    "uepart"|"ueframe"=>{
     r.count(if op=="uepart"{13}else{16},"uepart id 模型 材质 UE厘米X Y Z Pitch Yaw Roll SX SY SZ，或 ueframe id 模型 材质 UE厘米X Y Z X轴向量 Y轴向量 Z轴向量")?;
     if !s.assets.iter().any(|a|a.id==f[2]&&a.path.to_ascii_lowercase().ends_with(".uasset")){return Err(err("E_SHAPE",l,"原生坐标实例需要 UE 网格","先用 asset 声明 .uasset 模型"))}
     let mat=if let Some(m)=materials.get(f[3]){*m}else{Material::flat(color(f[3],l)?)};
     let triple=|i:usize,bound:f32|->R<V>{Ok(v(r.f(i,-bound,bound)?,r.f(i+1,-bound,bound)?,r.f(i+2,-bound,bound)?))};
     let p=triple(4,204800.)?;
     let ue=if op=="uepart"{super::ue_math::scale_rotation_translation(p,triple(7,3600.)?,triple(10,10000.)?)}
     else{Transform{p,x:triple(7,10000.)?,y:triple(10,10000.)?,z:triple(13,10000.)?}};
     if ue.x.dot(ue.y.cross(ue.z)).abs()<1e-9{return Err(err("E_TRANSFORM",l,"变换不可逆","检查缩放和坐标轴，三个轴必须线性无关"))}
     let t=super::ue_math::world_matrix(ue);
     s.pieces.push(Piece{slots:BTreeMap::new(),source:Some(Transform{p:O,..t}),absolute:true,id:f[1].into(),shape:f[2].into(),mat,p:t.p,size:v(1.,1.,1.),yaw:0.,solid:Solid::None,line:l});
    }
    "part"=>{r.count(12,"part id 形状 材质 x y z 宽 深 高 偏航角 none|box|round|ramp|gate")?;
     let shape=f[2];if !SHAPES.contains(&shape)&&!s.assets.iter().any(|a|a.id==shape){return Err(err("E_SHAPE",l,format!("未注册模型 {shape}"),"先用 asset 声明模型，或选用内置形状"))}
     let mat=if let Some(m)=materials.get(f[3]){*m}else{Material::flat(color(f[3],l)?)};
     let solid=match f[11]{"none"=>Solid::None,"box"=>Solid::Box,"round"=>Solid::Round,"ramp"=>Solid::Ramp,"gate"=>Solid::Gate,_=>return Err(r.invalid("碰撞选择 none|box|round|ramp|gate"))};
     let (absolute,z)=if let Some(n)=f[6].strip_prefix('='){(true,n.parse::<f32>().ok().filter(|x|(-60.0..=200.).contains(x)).ok_or_else(||r.invalid("绝对高度使用 =0.25 等数值"))?)}else{(false,r.f(6,-60.,200.)?)};
     s.pieces.push(Piece{slots:BTreeMap::new(),source:None,absolute,id:f[1].into(),shape:shape.into(),mat,p:r.xy(4)?+Z*z,size:v(r.f(7,0.01,300.)?,r.f(8,0.01,300.)?,r.f(9,0.01,300.)?),yaw:r.angle(10)?,solid,line:l});},
    "scatter"=>{r.count(7,"scatter 风格 x y 半径 数量 比例")?;if !matches!(f[1],"rock"|"pine"|"tree"|"ruin"|"cypress"|"crystal"|"grass"|"flower"|"obelisk"|"house"|"palm"|"temple"){return Err(r.invalid("风格使用 rock pine tree ruin cypress crystal grass flower obelisk house palm temple"))}
     let count=r.n(5,1,1500)? as usize;scatter_count+=count;s.scatters.push(Scatter{line:l,style:f[1].into(),p:r.xy(2)?,radius:r.f(4,0.1,300.)?,count,scale:r.f(6,0.04,20.)?});},
    "islet"=>{r.count(8,"islet x y 横半径 纵半径 平台高度 岸宽比例 方向角")?;
     s.islands.push(Islet{p:r.xy(1)?,rad:v(r.f(3,2.,220.)?,r.f(4,2.,220.)?,0.),z:r.f(5,-20.,30.)?,beach:r.f(6,0.02,0.86)?,axis:forward(r.angle(7)?)});},
    "path"=>{if f.len()<6||f.len()%2!=0||f.len()>130{return Err(r.invalid("path 宽度 x1 y1 x2 y2 [x3 y3 ...]"))}let mut points=vec![];for i in (2..f.len()).step_by(2){points.push(r.xy(i)?)}s.trails.push(Trail{width:r.f(1,0.25,16.)?,points});},
    "node"|"enemy"|"timer"=>{
     let mut a=Item{id:f[1].into(),kind:Kind::Timer,p:O,radius:1.,health:1.,speed:0.,damage:0.,sight:0.,name:f[1].into(),line:l};
     if op=="timer"{r.count(3,"timer id 秒")?;a.health=r.f(2,0.016,3600.)?;}
     else if op=="enemy"{if f.len()<9{return Err(r.invalid("enemy id drone|warden|boss x y 生命 速度 伤害 视距 [名称]"))}
      a.kind=match f[2]{"drone"=>Kind::Drone,"warden"=>Kind::Warden,"boss"=>Kind::Boss,_=>return Err(r.invalid("enemy id drone|warden|boss x y 生命 速度 伤害 视距 [名称]"))};
      a.p=r.xy(3)?;a.health=r.f(5,1.,15000.)?;a.speed=r.f(6,0.,10.)?;a.damage=r.f(7,0.,1000.)?;a.sight=r.f(8,1.,90.)?;if f.len()>9{a.name=r.text(9,20)?}}
     else{if f.len()<6{return Err(r.invalid("node id 类型 x y 半径 [名称]"))}
      a.kind=match f[2]{"relic"=>Kind::Relic,"relay"=>Kind::Relay,"exit"=>Kind::Exit,"crystal"=>Kind::Crystal,"hazard"=>Kind::Fire,"camp"=>Kind::Camp,"pad"=>Kind::Pad,"zone"=>Kind::Zone,"heal"=>Kind::Heal,_=>return Err(r.invalid("节点类型使用 relic relay exit crystal hazard camp pad zone heal"))};
      a.p=r.xy(3)?;a.radius=r.f(5,0.3,45.)?;if f.len()>6{a.name=r.text(6,20)?}}
     s.items.push(a);},
    "slot"=>{
     r.count(4,"slot 部件名 材质槽编号 材质名或六位颜色")?;
     let piece=s.pieces.iter_mut().find(|p|p.id==f[1]).ok_or_else(||err("E_REFERENCE",l,"材质槽目标不存在","先声明 part、uepart 或 ueframe"))?;
     if !s.assets.iter().any(|a|a.id==piece.shape){return Err(err("E_SLOT",l,"内置形状不提供导入材质槽","只在导入网格的实例上使用 slot"))}
     let index=r.n(2,0,255)? as u16;
     let material=if let Some(m)=materials.get(f[3]){*m}else{Material::flat(color(f[3],l)?)};
     if piece.slots.insert(index,(material,l)).is_some(){return Err(err("E_SLOT",l,"同一部件的材质槽重复","每个部件的同一槽只能覆盖一次"))}
    }
    "spline"=>s.add_spline(&r)?,
    "travel"=>s.add_travel(&r)?,
    "railshot"=>s.add_railshot(&r)?,
    "shot"=>{
     if !matches!(f.len(),11|18){return Err(r.invalid("shot 名称 秒 缓动 眼睛XYZ 目标XYZ 视场角 [结束眼睛XYZ 目标XYZ 视场角]"))}
     if s.shots.len()>=64{return Err(err("E_BUDGET",l,"分镜数量过多","每章最多 64 个镜头"))}
     let ticks=(r.f(2,0.1,30.)?*60.).round() as u32;
     let blend=super::ue_blend::Blend::parse(f[3]).ok_or_else(||err("E_SHOT",l,"未知的镜头缓动","使用 linear、sinusoidal、cubic 或 schema 2 中的其他缓动"))?;
     let pos=|j|->R<V>{Ok(v(r.f(j,-2048.,2048.)?,r.f(j+1,-2048.,2048.)?,r.f(j+2,-2048.,2048.)?))};
     let frame=|j|->R<Viewpoint>{Ok(Viewpoint{eye:pos(j)?,at:pos(j+3)?,fov:r.f(j+6,10.,125.)?.to_radians()})};
     let from=frame(4)?;let to=if f.len()==18{frame(11)?}else{from};
     // Minimize the horizontal sight vector over the entire move, including the interior.
     let a=(from.at-from.eye).flat();let d=(to.at-to.eye).flat()-a;
     let u=(-a.dot(d)/d.len2().max(1e-12)).clamp(0.,1.);
     if (a+d*u).len()<0.01{return Err(err("E_SHOT",l,"镜头路径会穿过目标或变成垂直视角","调整两个关键帧，水平方向始终留出至少 0.01 米"))}
     s.shots.push(Shot{id:f[1].into(),ticks,blend,from,to,rail:None});
    }
    "track"=>{let t=super::rig::Track::parse(&f,l,&s)?;s.tracks.push(t);},
    "on"|"dormant"|"route"=>late.push(r),
    _=>return Err(err("E_DIRECTIVE",l,format!("无法识别指令 {op}"),"运行 specforge schema 2 获取支持的指令与示例"))
   }
   if s.islands.len()>48||s.tracks.len()>256||s.items.len()>256||s.pieces.len()>1024||s.assets.len()>64||s.textures.len()>8||s.trails.len()>96||scatter_count>4500||late.len()>512{return Err(err("E_BUDGET",l,"超过场景资源上限","拆分关卡，或减少对象、规则、散布和资源数量"))}
  }
  for key in ["spec","title","spawn"]{if !single.contains(key){return Err(err("E_REQUIRED",0,format!("缺少 {key}"),"至少写入 spec 2、title、spawn 和胜利规则"))}}
  if s.stage.is_some()&&!s.islands.is_empty(){return Err(err("E_TERRAIN",0,"平面地台和岛屿不能同时设置","保留 stage 或 islet 中的一种"))}
  if !lighting{match s.sky{Sky::Night=>{s.sun=v(-0.24,0.82,0.51).norm();s.fog=0.018;},Sky::Dusk|Sky::Dawn=>{s.sun=v(-0.36,0.93,0.24).norm();s.fog=0.016;},_=>{}}}
  if s.spawn.len()>s.extent-0.5{return Err(err("E_BOUNDS",s.spawn_line,"出生点越过世界边界","减小出生坐标或增大 world 半径"))}
  s.spawn=s.ground(s.spawn);
  for i in 0..s.items.len(){let p=s.items[i].p;if p.len()>s.extent-0.1{return Err(err("E_BOUNDS",s.items[i].line,"交互对象越过世界边界","移动到 world 半径内"))}s.items[i].p=s.ground(p);}
  for i in 0..s.pieces.len(){if !s.pieces[i].absolute{s.pieces[i].p=s.ground(s.pieces[i].p);}}
  // The mesh includes two raised rails. Mirror them in the static collision set.
  let mut rails=vec![];
  for p in &s.pieces{if p.shape=="bridge"&&p.solid==Solid::Box{
   for side in [-1.,1.]{
    let mut rail=p.clone();rail.id=format!("#rail:{side}:{}",p.id);rail.shape="#collision".into();
    rail.p=p.frame().point(v(side*p.size.x*0.49,0.,p.size.z));
    rail.size=v(0.25,p.size.y,0.74);rails.push(rail);
   }
  }}
  s.pieces.extend(rails);
  // Explicit bridge decks carry items over open water and provide a surface for navigation.
  for i in 0..s.items.len(){s.items[i].p=s.deck(s.items[i].p,0.);}
  s.spawn=s.deck(s.spawn,0.);
  for r in late{
   let f=&r.t;let l=r.l;
   let resolve=|id:&str|s.item(id).ok_or_else(||err("E_REFERENCE",l,format!("缺少对象 {id}"),"引用已声明的 node、enemy 或 timer 标识符"));
   if f[0]=="dormant"{r.count(2,"dormant 节点名称")?;let i=resolve(f[1])?;s.dormant.push(i);continue}
   if f[0]=="route"{if f.len()<2||f.len()>129{return Err(r.invalid("route 目标1 目标2 ...，最多 128 个目标"))}
    let order=f[1..].iter().map(|id|resolve(id)).collect::<R<Vec<_>>>()?;s.route=order;s.route_line=l;continue}
   if f.len()<3{return Err(r.invalid("on 事件1+事件2 效果 [参数]"))}
   let requires=if f[1]=="start"{vec![]}else{f[1].split('+').map(resolve).collect::<R<Vec<_>>>()?};
   let arg=||if f.len()==4{Ok(f[3])}else{Err(r.invalid("此动作需要且仅需一个参数"))};
   let effect=match f[2]{
    "task"=>Effect::Task(r.text(3,46)?),
    "shot"=>{
     let id=arg()?;
     Effect::Shot(s.shots.iter().position(|a|a.id==id).ok_or_else(||err("E_REFERENCE",l,format!("找不到镜头 {id}"),"先用 shot 或 railshot 定义分镜"))?)
    },
    "play"=>{
     let id=arg()?;
     let part=s.pieces.iter().position(|p|p.id==id).ok_or_else(||err("E_REFERENCE",l,format!("找不到动画部件 {id}"),"使用已有的 part 或 UE 实例"))?;
     if !s.travel.contains_key(&part)&&!s.tracks.iter().any(|t|t.part==part){return Err(err("E_TRACK",l,format!("{id} 没有动画轨道"),"为该部件声明 travel 或为部件及骨骼声明 track"))}
     s.cued.insert(part);Effect::Play(part)
    },
    "paint"=>{
     r.count(6,"on 条件 paint 部件名 材质槽编号 材质名或六位颜色")?;
     let part=s.pieces.iter().position(|p|p.id==f[3]).ok_or_else(||err("E_REFERENCE",l,"换材质目标不存在","使用已有的 part 或 UE 实例"))?;
     if !s.assets.iter().any(|a|a.id==s.pieces[part].shape){return Err(err("E_SLOT",l,"内置形状不提供导入材质槽","只在导入网格的实例上使用 paint"))}
     let slot=r.n(4,0,255)? as u16;
     let material=if let Some(m)=materials.get(f[5]){*m}else{Material::flat(color(f[5],l)?)};
     s.paintable.insert(part);Effect::Paint(part,slot,material)
    },
    "open"=>{let id=arg()?;Effect::Open(s.pieces.iter().position(|p|p.id==id&&p.solid==Solid::Gate).ok_or_else(||err("E_REFERENCE",l,format!("{id} 未声明为可开门体"),"对应 part 的碰撞方式应为 gate"))?)},
    "win" if f.len()==3=>Effect::Win,"lose" if f.len()==3=>Effect::Lose,
    "score"=>{arg()?;Effect::Score(r.n(3,0,100000)?as i32)},
    "heal"=>{arg()?;Effect::Heal(r.f(3,0.,10000.)?)},
    "checkpoint" if f.len()==3=>Effect::Save,
    "message"=>Effect::Message(r.text(3,40)?),
    "say" if f.len()>=5=>Effect::Speech(limit(f[3].to_owned(),12,l)?,r.text(4,56)?),
    "enable"=>Effect::Enable(resolve(arg()?)?),"disable"=>Effect::Disable(resolve(arg()?)?),
    "guide"=>Effect::Objective(resolve(arg()?)?),"teleport"=>Effect::Teleport(resolve(arg()?)?),
    "sound"=>{arg()?;Effect::Sound(r.n(3,1,9)?as u8)},
    _=>return Err(r.invalid("效果支持 win lose open task shot play paint score heal checkpoint message say enable disable guide teleport sound"))
   };
   s.rules.push(Rule{requires,effect,line:l});
  }
  if !s.rules.iter().any(|r|r.effect==Effect::Win){return Err(err("E_GOAL",0,"没有胜利条件","添加 on 对象名 win"))}
  if s.rules.iter().any(|r|r.requires.is_empty()&&matches!(r.effect,Effect::Win|Effect::Lose)){return Err(err("E_GOAL",0,"启动时直接结束游戏","为结果指定有效触发条件"))}
  if s.brief.is_empty(){s.brief="探索区域，完成目标".into()}
  Ok(s)
 }
}
#[cfg(test)]mod tests{
 use super::*;
 const BASIC:&str="spec 2\ntitle 测试\nspawn 0 0 0\nnode hub relay 0 6 2 信标\nnode end exit 0 15 2 终点\non hub+end win\nroute hub end\n";
 #[test]fn spec2_refs(){let s=Scene::parse(BASIC).unwrap();assert_eq!(s.route,[0,1]);assert_eq!(s.rules[0].requires,[0,1]);}
 #[test]fn bad_refs(){let e=Scene::parse(&BASIC.replace("+end","+gone")).unwrap_err();assert_eq!((e.code,e.line),("E_REFERENCE",6));}
 #[test]fn no_panic_on_truncation(){for n in 0..BASIC.len(){if BASIC.is_char_boundary(n){let _=Scene::parse(&BASIC[..n]);}}for d in ["node","enemy","part","material","timer","asset","on","dormant","path","route","weather","limit","spawn"]{assert!(Scene::parse(&format!("spec 2\n{d}")).is_err())}}
 #[test]fn rejects_bad_values(){assert_eq!(Scene::parse(&BASIC.replace("0 0 0","0 NaN 0")).unwrap_err().code,"E_RANGE");assert_eq!(Scene::parse(&BASIC.replace("node end","node hub")).unwrap_err().code,"E_ID");assert!(!safe_path("../a"));assert!(!safe_path("file:stream"));assert!(safe_path("模型/木桥.obj"));}
}
