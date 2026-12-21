//! Bone hierarchy, reference-space skinning and explicit text animation tracks.
use super::{archive::{Assets,Res},math::*,spec::{err,Effect,Scene,Solid,R},ue_anim::*};
use crate::geometry::Mesh;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Axis{X,Y,Z,Pitch,Roll,Yaw}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Mode{Once,Loop,PingPong}
#[derive(Clone,Debug)]
pub struct Track{pub part:usize,pub joint:Option<String>,pub axis:Axis,pub mode:Mode,pub curve:Interpolation,pub keys:Vec<Key>,pub line:usize}
impl Track{
 pub fn parse(words:&[&str],line:usize,s:&Scene)->R<Self>{
  let bad=||err("E_TRACK",line,"动画通道格式不正确","track 部件[.骨名] x|y|z|pitch|roll|yaw loop|once|pingpong linear|step|cubic 0:值 秒:值[:入斜率:出斜率[:入权重:出权重]] ...，仅 cubic 支持权重 0..36000 或 auto");
  if !(7..=133).contains(&words.len()){return Err(bad())}
  let (name,joint)=if let Some((p,j))=words[1].split_once('.') {if j.is_empty()||j.len()>120{return Err(bad())}(p,Some(j.to_owned()))}else{(words[1],None)};
  let part=s.pieces.iter().position(|p|p.id==name).ok_or_else(||err("E_REFERENCE",line,"动画目标部件不存在","先声明 part，骨骼轨道使用 part_id.BoneName"))?;
  let p=&s.pieces[part];if p.solid!=Solid::None{return Err(err("E_TRACK_SOLID",line,"装饰动画不能直接移动静态碰撞体","将装饰部件设为 none，碰撞体独立定义"))}
  if joint.is_some()&&!s.assets.iter().any(|a|a.id==p.shape){return Err(err("E_BONE",line,"骨骼轨道需要蒙皮模型","使用已声明的骨骼网格资产"))}
  let axis=match words[2]{"x"=>Axis::X,"y"=>Axis::Y,"z"=>Axis::Z,"pitch"=>Axis::Pitch,"roll"=>Axis::Roll,"yaw"=>Axis::Yaw,_=>return Err(bad())};
  if s.tracks.iter().any(|t|t.part==part&&t.joint==joint&&t.axis==axis){return Err(err("E_TRACK",line,"重复的动画通道","同一部件或骨骼的同一轴只允许一条轨道"))}
  let mode=match words[3]{"once"=>Mode::Once,"loop"=>Mode::Loop,"pingpong"=>Mode::PingPong,_=>return Err(bad())};
  let curve=match words[4]{"step"=>Interpolation::Step,"linear"=>Interpolation::Linear,"cubic"=>Interpolation::Cubic,_=>return Err(bad())};
  let mut keys=Vec::new();let mut last=-1.;
  for w in &words[5..]{
   let fields=w.split(':').take(7).collect::<Vec<_>>();
   if !matches!(fields.len(),2|4|6)||fields.len()==6&&curve!=Interpolation::Cubic{return Err(bad())}
   let number=|i:usize|fields[i].parse::<f32>().ok().filter(|n|n.is_finite()&&n.abs()<=36000.).ok_or_else(bad);
   let time=number(0)?;
   if time<=last||!(0.0..=3600.).contains(&time)||last<0.&&time!=0.{return Err(bad())}
   let mut key=Key{time,value:number(1)?,..Key::default()};
   if fields.len()>=4{key.arrive=number(2)?;key.leave=number(3)?;}
   if fields.len()==6{
    let weight=|i:usize|->R<Option<f32>>{
     if fields[i]=="auto"{return Ok(None)}
     let value=number(i)?;if value<0.{return Err(bad())}Ok(Some(value))
    };
    key.arrive_weight=weight(4)?;key.leave_weight=weight(5)?;
   }
   keys.push(key);last=time;
  }
  if last<1./60.{return Err(bad())}
  Ok(Self{part,joint,axis,mode,curve,keys,line})
 }
 pub fn value(&self,seconds:f32)->f32{
  let end=self.keys.last().unwrap().time;
  let t=match self.mode{Mode::Once=>seconds.clamp(0.,end),Mode::Loop=>seconds.rem_euclid(end),Mode::PingPong=>end-(seconds.rem_euclid(end*2.)-end).abs()};
  let k=self.keys.partition_point(|v|v.time<t).clamp(1,self.keys.len()-1);
  eval_keys(self.keys[k-1],self.keys[k],t,self.curve)
 }
 pub fn weighted(&self)->bool{
  self.keys.windows(2).any(|w|w[0].leave_weight.is_some()||w[1].arrive_weight.is_some())
 }
 pub fn apply(&self,p:&mut Pose,seconds:f32){
  let v=self.value(seconds);
  let axis=match self.axis{Axis::X=>{p.p.x+=v;return},Axis::Y=>{p.p.y+=v;return},Axis::Z=>{p.p.z+=v;return},Axis::Pitch=>X,Axis::Roll=>-Y,Axis::Yaw=>-Z};
  p.q=p.q.compose(Quat::axis(axis,v.to_radians())).normalized();
 }
}
#[derive(Clone,Debug)]
pub struct Bone{pub name:String,pub parent:Option<usize>,pub local:Pose}
#[derive(Clone,Debug)]
pub struct Skin{pub bones:Vec<Bone>,pub weights:Vec<Vec<(u16,f32)>>}
impl Skin{
 pub fn check(&self,m:&Mesh)->Res<()>{
  if self.bones.is_empty()||self.bones.len()>512||self.weights.len()!=m.points.len(){return Err("骨骼或权重计数不符")}
  let mut names=std::collections::BTreeSet::new();
  for(i,b)in self.bones.iter().enumerate(){
   if b.name.is_empty()||b.name.len()>120||!names.insert(b.name.as_str())||b.name.chars().any(char::is_control){return Err("无效骨骼名")}
   if b.parent.is_some_and(|j|j>=i){return Err("非法骨骼层级")}
   let p=b.local;let n=p.q.dot(p.q);
   if !p.p.finite()||!n.is_finite()||(n-1.).abs()>0.001||!p.scale.arr().iter().all(|x|(1e-6..=10000.).contains(x)){return Err("无效骨骼姿态")}
  }
  for weights in &self.weights{
   if weights.is_empty()||weights.len()>12{return Err("顶点蒙皮影响数超限")}
   let mut sum=0.;for &(j,w)in weights{if j as usize>=self.bones.len()||!(0.0..=1.0).contains(&w){return Err("骨骼索引或权重越界")}sum+=w}
   if (sum-1.).abs()>0.005{return Err("顶点权重之和不等于一")}
  }Ok(())
 }
 pub fn component_pose(&self,tracks:&[&Track],time:f32)->Vec<Pose>{
  let mut pose=Vec::<Pose>::with_capacity(self.bones.len());
  for b in &self.bones{
   let mut local=b.local;for tr in tracks{if tr.joint.as_ref()==Some(&b.name){tr.apply(&mut local,time)}}
   pose.push(if let Some(j)=b.parent{pose[j].child(local)}else{local});
  }pose
 }
 pub fn pose(&self,tracks:&[&Track],time:f32)->SkinPose<'_>{
  let bind=self.component_pose(&[],0.);
  let now=self.component_pose(tracks,time);
  let palette=bind.into_iter().zip(now).map(|(rest,posed)|{
   // Keep the bind pivot separate to avoid subtracting large translations
   // when constructing basis vectors. Preserve the old safe inverse scale.
   let offset=Pose{p:O,..rest};
   let position=|axis|posed.q.rotate(offset.inverse_position(axis)*posed.scale);
   let normal=|axis|posed.q.rotate(rest.q.unrotate(axis));
   BoneMap{pivot:rest.p,
    point:Transform{p:posed.p,x:position(X),y:position(Y),z:position(Z)},
    normal:Transform{p:O,x:normal(X),y:normal(Y),z:normal(Z)}}
  }).collect();
  SkinPose{skin:self,palette}
 }
 pub fn deform(&self,src:&Mesh,tracks:&[&Track],time:f32)->Mesh{
  let bind=self.component_pose(&[],0.);let now=self.component_pose(tracks,time);
  let mut out=src.clone();
  for (i,p)in out.points.iter_mut().enumerate(){
   let rest=V::from(*p);let mut q=O;
   for &(j,w)in &self.weights[i]{let j=j as usize;q+=now[j].position(bind[j].inverse_position(rest))*w;}
   *p=q.arr();
  }
  for(i,n)in out.normals.iter_mut().enumerate(){
   let rest=V::from(*n);let mut q=O;
   for &(j,w)in &self.weights[src.index[i]as usize]{let j=j as usize;q+=now[j].q.rotate(bind[j].q.unrotate(rest))*w;}
   *n=q.norm().arr();
  }out
 }
}
struct BoneMap{pivot:V,point:Transform,normal:Transform}
pub struct SkinPose<'a>{skin:&'a Skin,palette:Vec<BoneMap>}
impl SkinPose<'_>{
 // A split vertex shares position weights but may have a distinct normal.
 #[inline]
 pub fn vertex(&self,i:usize,point:V,normal:V)->(V,V){
  let (mut p,mut n)=(O,O);
  for &(j,w) in &self.skin.weights[i]{
   let b=&self.palette[j as usize];
   p+=b.point.point(point-b.pivot)*w;
   n+=b.normal.vector(normal)*w;
  }
  (p,n.norm())
 }
}
pub fn validate(s:&Scene,a:&Assets)->R<()>{
 let mut total=0usize;
 if s.assets.len()!=a.meshes.len(){return Err(err("E_ASSET",0,"网格数量不符","重新载入所有资产"))}
 let slots:Vec<_>=a.meshes.iter().map(|m|m.used_slots()).collect();
 for rule in &s.rules{
  if let Effect::Paint(part,slot,_)=rule.effect{
   let shape=&s.pieces[part].shape;
   let j=s.assets.iter().position(|src|&src.id==shape).ok_or_else(||err("E_SLOT",rule.line,"换材质目标不是导入网格","检查 asset 和 part"))?;
   if !slots[j].contains(&slot){return Err(err("E_SLOT",rule.line,format!("{shape} 未使用材质槽 {slot}"),format!("选择模型使用的槽号 {:?}",slots[j])))}
  }
 }
 for (i,p)in s.pieces.iter().enumerate(){
  if !p.slots.is_empty(){
   let j=s.assets.iter().position(|src|src.id==p.shape).ok_or_else(||err("E_SLOT",p.line,"材质槽需要已导入网格","检查 asset 和 part"))?;
   for (&index,&(_,line))in &p.slots{
    if !slots[j].contains(&index){return Err(err("E_SLOT",line,format!("{} 未使用材质槽 {index}",p.shape),format!("选择模型使用的槽号 {:?}",slots[j])))}
   }
  }
  let mut tracks=s.tracks.iter().filter(|t|t.part==i).peekable();if tracks.peek().is_none()&&!s.paintable.contains(&i)&&!s.travel.contains_key(&i){continue}
  let Some(j)=s.assets.iter().position(|src|src.id==p.shape)else{continue};
  total+=a.meshes[j].index.len();if total>300000{return Err(err("E_TRACK_SIZE",p.line,"动画网格展开后超出预算","减少动态顶点实例至 300000 以内"))}
  for t in tracks{if let Some(joint)=&t.joint{
   if !a.skins.get(&j).is_some_and(|skin|skin.bones.iter().any(|b|&b.name==joint)){
    return Err(err("E_BONE",t.line,format!("模型没有骨骼 {joint}"),"使用 skeleton 命令检查资产中的骨骼名"))
   }
  }}
 }Ok(())
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn text_weights_are_explicit_optional_and_bounded(){
  let src="spec 2\ntitle 翼\nspawn 0 0 0\npart m box FFFFFF 0 5 0 2 2 2 0 none\ntrack m yaw once cubic 0:0:0:0:auto:0.1 1:100:0:0:0.6:auto\nnode z zone 3 2 1\non z win";
  let s=Scene::parse(src).unwrap();let t=&s.tracks[0];
  assert!(t.weighted());assert_eq!(t.keys[0].arrive_weight,None);
  assert_eq!(t.value(0.),0.);assert!(t.value(0.5)>65.);assert_eq!(t.value(1.),100.);
  let auto=Scene::parse(&src.replace("0.1","auto").replace("0.6","auto")).unwrap();
  assert!(!auto.tracks[0].weighted());assert_eq!(auto.tracks[0].value(0.5),50.);
  for invalid in ["-0.1","NaN","inf","36001","","auto:1"]{
   assert!(Scene::parse(&src.replace("0.1",invalid)).is_err(),"{invalid}");
  }
  assert!(Scene::parse(&src.replace("cubic","linear")).is_err());
  assert!(Scene::parse(&src.replace(":auto:0.1",":0.1")).is_err());
 }
 #[test]fn text_track_bounds(){let src="spec 2\ntitle 曲线\nspawn 0 0 0\npart m box FFFFFF 0 5 0 2 2 2 0 none\ntrack m yaw pingpong cubic 0:0 2:100\nnode z zone 3 2 1\non z win";
 let s=Scene::parse(src).unwrap();assert_eq!(s.tracks[0].value(3.),50.);assert!(Scene::parse(&src.replace("2:100","0:3")).is_err());assert!(Scene::parse(&src.replace("0 none","0 box")).is_err());}
}
