//! Cooked, bounded, self-contained level. All byte counts and indices are verified on load.
use super::{spec::Scene,sim::Input};
use crate::geometry::Mesh;
use super::{math::V,ue_anim::{Pose,Quat},rig::{self,Bone,Skin}};
use std::collections::BTreeMap;
pub const MAX_FILE:usize=96*1024*1024;
pub const TEX:usize=512;
pub const PIXELS:usize=TEX*TEX*4;
pub type Res<T>=Result<T,&'static str>;
pub fn crc32(data:&[u8])->u32{
 let table:[u32;256]=std::array::from_fn(|i|{let mut x=i as u32;for _ in 0..8{x=(x>>1)^(0xedb88320&0u32.wrapping_sub(x&1));}x});
 !data.iter().fold(!0u32,|n,b|(n>>8)^table[((n as u8)^b)as usize])
}
#[derive(Default,Debug)]
pub struct Assets{pub meshes:Vec<Mesh>,pub textures:Vec<Vec<u8>>,pub skins:BTreeMap<usize,Skin>}
pub struct Project{pub scene:Scene,pub assets:Assets,pub tape:Vec<Input>}
struct Read<'a>(&'a[u8]);
impl<'a> Read<'a>{
 fn take(&mut self,n:usize)->Res<&'a[u8]>{if n>self.0.len(){return Err("数据包被截断")}let(a,b)=self.0.split_at(n);self.0=b;Ok(a)}
 fn u(&mut self)->Res<u32>{Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))}
 fn n(&mut self,max:usize)->Res<usize>{let n=self.u()?as usize;if n>max{Err("数据包计数超限")}else{Ok(n)}}
 fn f(&mut self)->Res<f32>{let v=f32::from_bits(self.u()?);if v.is_finite()&&v.abs()<=1e7{Ok(v)}else{Err("非法网格数值")}}
 fn xyz(&mut self)->Res<[f32;3]>{Ok([self.f()?,self.f()?,self.f()?])}
 fn skin(&mut self,m:&Mesh)->Res<Skin>{
 let mut bones=vec![];let mut weights=Vec::with_capacity(m.points.len());
 for _ in 0..self.n(512)?{
  let parent=self.n(512)?.checked_sub(1);let len=self.n(120)?;let name=std::str::from_utf8(self.take(len)?).map_err(|_|"骨骼名不是 UTF-8")?.to_owned();
  let q=Quat{xyz:V::from(self.xyz()?),w:self.f()?};let p=V::from(self.xyz()?);let scale=V::from(self.xyz()?);
  bones.push(Bone{name,parent,local:Pose{q,p,scale}});
 }
 for _ in &m.points{let mut list=vec![];for _ in 0..self.n(12)?{list.push((self.n(511)?as u16,self.f()?));}weights.push(list);}
 let skin=Skin{bones,weights};skin.check(m)?;Ok(skin)
 }
 fn mesh(&mut self)->Res<Mesh>{
  let(p,n,t)=(self.n(600000)?,self.n(1200000)?,self.n(400000)?);
  if self.0.len()<12*p+24*n+12*t{return Err("网格区数据长度不符")}
  let mut m=Mesh::default();
  for _ in 0..p{m.points.push(self.xyz()?)}
  for _ in 0..n{m.index.push(self.u()?);m.normals.push(self.xyz()?);m.uv.push([self.f()?,self.f()?]);}
  for _ in 0..t{m.triangles.push([self.u()?,self.u()?,self.u()?])}
  m.check()?;Ok(m)
 }
}
fn put(b:&mut Vec<u8>,n:usize){b.extend_from_slice(&(n as u32).to_le_bytes())}
fn coords(b:&mut Vec<u8>,vs:&[f32]){for f in vs{b.extend_from_slice(&f.to_le_bytes())}}
pub fn encode(src:&str,resources:&Assets,tape:&[Input])->Res<Vec<u8>>{
 let mut b=b"SFR3\x01\x00\x00\x00".to_vec();put(&mut b,src.len());b.extend_from_slice(src.as_bytes());
 put(&mut b,resources.meshes.len());for m in &resources.meshes{
  m.check()?;put(&mut b,m.points.len());put(&mut b,m.index.len());put(&mut b,m.triangles.len());
  for p in &m.points{coords(&mut b,p)}
  for(i,&a)in m.index.iter().enumerate(){put(&mut b,a as usize);coords(&mut b,&m.normals[i]);coords(&mut b,&m.uv[i])}
  for &t in m.triangles.iter().flatten(){put(&mut b,t as usize)}
  if b.len()>MAX_FILE{return Err("网格包超过限制")}
 }
 let grouped=resources.meshes.iter().filter(|m|!m.slots.is_empty()).count();
 if grouped>0{
  b[4]=3;
  // Version 3 adds a sparse table of meshes with non-default slots.
  // Count reuses the checked vertex instance length from the mesh header.
  put(&mut b,grouped);
  for(i,m)in resources.meshes.iter().enumerate(){
   if m.slots.is_empty(){continue}put(&mut b,i);b.extend(m.slots.iter().map(|&v|v as u8));
  }
 }
 if !resources.skins.is_empty()||grouped>0{
  if grouped==0{b[4]=2;}put(&mut b,resources.skins.len());
  for (&i,skin)in &resources.skins{
   skin.check(resources.meshes.get(i).ok_or("缺少骨骼对应网格")?)?;put(&mut b,i);put(&mut b,skin.bones.len());
   for bone in &skin.bones{
    put(&mut b,bone.parent.map(|i|i+1).unwrap_or(0));put(&mut b,bone.name.len());b.extend(bone.name.as_bytes());
    let p=bone.local;coords(&mut b,&p.q.xyz.arr());coords(&mut b,&[p.q.w]);coords(&mut b,&p.p.arr());coords(&mut b,&p.scale.arr());
   }
   for list in &skin.weights{put(&mut b,list.len());for &(j,w)in list{put(&mut b,j as usize);coords(&mut b,&[w]);}}
  }
 }
 put(&mut b,resources.textures.len());for p in &resources.textures{if p.len()!=PIXELS{return Err("纹理尺寸不匹配")}b.extend_from_slice(p)}
 put(&mut b,tape.len());for input in tape{put(&mut b,input.bits as usize);b.extend(input.dx.to_le_bytes());b.extend(input.dy.to_le_bytes());}
 let sum=crc32(&b);put(&mut b,sum as usize);
 if b.len()>MAX_FILE{return Err("场景包超过 96 MiB")}Ok(b)
}
impl Project{
 pub fn read(b:&[u8])->Res<Self>{
  if b.len()<24||b.len()>MAX_FILE||!b.starts_with(b"SFR3")||!matches!(b[4],1..=3)||b[5..8]!=[0;3]{return Err("无效的场景包头或版本")}
  let (payload,digest)=b.split_at(b.len()-4);if crc32(payload).to_le_bytes()!=digest{return Err("场景包 CRC 错误")}
  let mut rd=Read(&payload[8..]);let n=rd.n(262144)?;let src=std::str::from_utf8(rd.take(n)?).map_err(|_|"规格编码错误")?;
  let scene=Scene::parse(src).map_err(|_|"场景规格无效")?;
  let mut assets=Assets::default();
  if rd.n(64)?!=scene.assets.len(){return Err("网格数量不符")}
  for _ in &scene.assets{assets.meshes.push(rd.mesh()?)}
  if b[4]==3{
   let count=rd.n(assets.meshes.len())?;if count==0{return Err("空材质槽表")}
   for _ in 0..count{
    let m=assets.meshes.get_mut(rd.n(63)?).ok_or("材质槽网格索引越界")?;
    if !m.slots.is_empty(){return Err("材质槽表重复")}
    m.slots=rd.take(m.index.len())?.iter().copied().map(u16::from).collect();
    m.check()?;
   }
  }
  if b[4]>=2{for _ in 0..rd.n(64)?{
   let i=rd.n(63)?;let skin=rd.skin(assets.meshes.get(i).ok_or("骨骼网格越界")?)?;
   if assets.skins.insert(i,skin).is_some(){return Err("重复骨骼数据")}
  }}
  rig::validate(&scene,&assets).map_err(|_|"材质槽或动画轨道与资产不匹配")?;
  if rd.n(8)?!=scene.textures.len(){return Err("纹理数量不符")}
  for _ in &scene.textures{assets.textures.push(rd.take(PIXELS)?.to_vec())}
  let mut tape=vec![];for _ in 0..rd.n(36000)?{let bits=rd.u()?;if bits>super::sim::KEYS{return Err("回放包含未知按键")}let dx=i16::from_le_bytes(rd.take(2)?.try_into().unwrap());let dy=i16::from_le_bytes(rd.take(2)?.try_into().unwrap());tape.push(Input{bits,dx,dy})}
  if !rd.0.is_empty(){return Err("场景包有多余数据")}
  if tape.is_empty()!=scene.route.is_empty(){return Err("验收路线与输入记录不符")}
  let mut expanded=0usize;
  for p in &scene.pieces{if let Some(i)=scene.assets.iter().position(|a|a.id==p.shape){expanded=expanded.saturating_add(assets.meshes[i].triangles.len())}}
  if expanded>1500000{return Err("展开后模型超过场景三角形预算")}
  Ok(Project{scene,assets,tape})
 }
}
#[cfg(test)]mod tests{
 use super::*;
 const S:&str="spec 2\ntitle 归档\nspawn 0 0 0\nnode shore exit 0 6 2\non shore win\nroute shore";
 #[test]fn cooked_tape_round_trip(){let t=vec![Input{bits:7,dx:-13,dy:4};322];let mut b=encode(S,&Assets::default(),&t).unwrap();let p=Project::read(&b).unwrap();assert_eq!(p.tape,t);assert_eq!(p.scene.title,"归档");b[32]^=0x20;assert!(Project::read(&b).is_err());}
 #[test]fn truncated_archives_rejected(){let b=encode(S,&Assets::default(),&[Input::default()]).unwrap();for i in 0..b.len(){assert!(Project::read(&b[..i]).is_err());}}
}
