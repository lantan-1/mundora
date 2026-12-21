//! A campaign is an ordered set of independent, portable scenes.
use super::archive::{crc32,Project,Res,MAX_FILE};
pub const MAX_BOOK:usize=160*1024*1024;
pub const MAX_CHAPTERS:usize=24;
fn put(b:&mut Vec<u8>,v:usize){b.extend((v as u32).to_le_bytes())}
pub fn pack(levels:&[Vec<u8>])->Res<Vec<u8>>{
 if !(1..=MAX_CHAPTERS).contains(&levels.len()){return Err("章节数量超限")}
 if levels.len()==1{return Ok(levels[0].clone())}
 let mut bytes=b"SFC3\x01\0\0\0".to_vec();put(&mut bytes,levels.len());
 for block in levels{if block.len()>MAX_FILE||bytes.len()+block.len()+8>MAX_BOOK{return Err("章节数据超过预算")}put(&mut bytes,block.len());bytes.extend(block)}
 let check=crc32(&bytes);put(&mut bytes,check as usize);Ok(bytes)
}
pub struct Book{data:Vec<u8>,ranges:Vec<std::ops::Range<usize>>,pub fingerprint:u32,pub content_id:u32}
impl Book{
 pub fn open(data:Vec<u8>)->Res<Self>{
 if data.len()<16||data.len()>MAX_BOOK{return Err("游戏包长度异常")}
 let field=|i:usize|->Res<usize>{Ok(u32::from_le_bytes(data.get(i..i+4).ok_or("游戏包截断")?.try_into().unwrap())as usize)};
 let end=data.len()-4;let fingerprint=field(end)?as u32;
 if crc32(&data[..end])!=fingerprint{return Err("游戏包校验失败")}
 let mut ranges=vec![];
 if data.starts_with(b"SFR3")&&matches!(data[4],1..=3)&&data[5..8]==[0;3]{ranges.push(0..data.len());}
 else if data.starts_with(b"SFC3\x01\0\0\0"){
  let count=field(8)?;if !(1..=MAX_CHAPTERS).contains(&count){return Err("章节数量无效")}
  let mut cursor=12;
  for _ in 0..count{let size=field(cursor)?;cursor+=4;if !(24..=MAX_FILE).contains(&size)||cursor+size>end{return Err("章节索引越界")}ranges.push(cursor..cursor+size);cursor+=size;}
  if cursor!=end{return Err("章节包有多余数据")}
 }else{return Err("未知的游戏包格式")}
 // The outer CRC detects transmission errors, but each embedded chapter
 // ends with its own CRC. Equal-length chapters can yield the same outer CRC.
 // Index saves separately by the ordered (byte length, chapter CRC) list.
 let mut chapter_ids=Vec::with_capacity(ranges.len()*8);
 for range in &ranges{
  let level=&data[range.clone()];
  let end=level.len()-4;
  if !level.starts_with(b"SFR3")||!matches!(level[4],1..=3)||level[5..8]!=[0;3]{
   return Err("章节包头无效")
  }
  if ranges.len()>1&&crc32(&level[..end]).to_le_bytes()!=level[end..]{return Err("章节校验失败")}
  put(&mut chapter_ids,level.len());
  chapter_ids.extend(&level[end..]);
 }
 let content_id=crc32(&chapter_ids);
 Ok(Self{data,ranges,fingerprint,content_id})
 }
 pub fn len(&self)->usize{self.ranges.len()}
 pub fn project(&self,i:usize)->Res<Project>{Project::read(&self.data[self.ranges.get(i).ok_or("无此章节")?.clone()])}
}
#[cfg(test)]mod tests{
 use super::*;use super::super::archive::{Assets,encode};
 #[test]fn equal_length_edits_have_distinct_save_slots(){
 let scene=|name:&str|encode(&format!("spec 2\ntitle {name}\nspawn 0 0 0\nnode a relic 0 2 1\non a win"),&Assets::default(),&[]).unwrap();
 let a=Book::open(pack(&[scene("A"),scene("B")]).unwrap()).unwrap();
 let b=Book::open(pack(&[scene("C"),scene("B")]).unwrap()).unwrap();
 assert_eq!(a.fingerprint,b.fingerprint);
 assert_ne!(a.content_id,b.content_id);
 let file=super::super::progress::encode(&super::super::runtime::Runtime::load(&a,1).unwrap(),&a);
 assert!(super::super::progress::decode(&b,&file).is_err());
 }
 #[test]fn multi_scene_limits(){
 let a=encode("spec 2\ntitle 甲\nspawn 0 0 0\nnode a relic 0 2 1\non a win",&Assets::default(),&[]).unwrap();
 let mut file=pack(&[a.clone(),a]).unwrap();let b=Book::open(file.clone()).unwrap();assert_eq!(b.len(),2);assert_eq!(b.project(1).unwrap().scene.title,"甲");assert!(b.project(2).is_err());
 file[12]^=0x80;assert!(Book::open(file).is_err());assert!(pack(&[]).is_err());
 }
}
