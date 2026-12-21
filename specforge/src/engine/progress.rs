//! Versioned checkpoints store inputs, never arbitrary memory. Reconstruct with the same simulation.
use super::{archive::{crc32,Res},book::Book,pilot::digest,runtime::Runtime,sim::*};
pub const MAX_SAVE:usize=108000*8+28;
pub fn encode(r:&Runtime,book:&Book)->Vec<u8>{
 let n=r.saved.min(r.input_log.len()).min(108000);
 let mut data=b"SFS4".to_vec();
 for v in [book.fingerprint,r.level as u32,n as u32,r.run.checkpoint.as_ref().filter(|_|n>0).map(|s|digest(s)).unwrap_or(0),book.content_id]{data.extend(v.to_le_bytes())}
 for input in &r.input_log[..n]{data.extend(input.bits.to_le_bytes());data.extend(input.dx.to_le_bytes());data.extend(input.dy.to_le_bytes());}
 let check=crc32(&data);data.extend(check.to_le_bytes());data
}
pub fn decode(book:&Book,b:&[u8])->Res<Runtime>{
 if b.len()<24||b.len()>MAX_SAVE{return Err("存档头错误")}
 let header=match &b[..4]{
  b"SFS3"=>20, // Legacy saves are read in place and never overwritten.
  b"SFS4" if b.len()>=28&&b[20..24]==book.content_id.to_le_bytes()=>24,
  _=>return Err("存档头或章节标识错误")
 };
 let field=|i:usize|u32::from_le_bytes(b[i..i+4].try_into().unwrap());
 let n=field(12)as usize;
 if n>108000||book.fingerprint!=field(4)||n*8+header+4!=b.len()||n==0&&field(16)!=0||crc32(&b[..b.len()-4])!=field(b.len()-4){return Err("存档损坏或属于另一版本")}
 let mut r=Runtime::load(book,field(8)as usize)?;
 for word in b[header..b.len()-4].chunks_exact(8){
  let k=Input{bits:u32::from_le_bytes(word[..4].try_into().unwrap()),dx:i16::from_le_bytes(word[4..6].try_into().unwrap()),dy:i16::from_le_bytes(word[6..].try_into().unwrap())};
  if k.bits==1<<15{
   if k.dx!=0||k.dy!=0||r.run.checkpoint.is_none(){return Err("无效的检查点重试")}
   r.run.retry(&r.project.scene)
  }else if k.bits<=KEYS&&r.run.sim.phase==Phase::Playing{r.run.step(&r.project.scene,k);r.run.sim.sounds.clear();}else{return Err("非法存档按键")}
  r.input_log.push(k);
 }
 if n>0{
  if r.run.checkpoint.as_ref().is_none_or(|s|s.tick!=r.run.sim.tick||digest(s)!=field(16)){return Err("无法还原此检查点")}
  r.run.retry(&r.project.scene);r.saved=n;
  if n<108000{r.input_log.push(Input::new(1<<15))}
  r.run.sim.say("从检查点恢复",150);
 }
 Ok(r)
}
#[cfg(test)]mod tests{
 use super::*;use super::super::{archive,spec::Scene,pilot};
 #[test]fn roundtrip_restores_only_the_verified_checkpoint(){
  let src="spec 2\ntitle 恢复\nspawn 0 -6 0\nnode mark relic 0 0 1.3\nnode end exit 0 8 1\non mark checkpoint\non mark+end win\nroute mark end";
  let s=Scene::parse(src).unwrap();let tape=pilot::verify(&s).unwrap().1;
  let book=Book::open(archive::encode(src,&archive::Assets::default(),&tape).unwrap()).unwrap();
  let mut r=Runtime::load(&book,0).unwrap();for i in tape{r.advance(1./60.,i,0);}
  let mut file=encode(&r,&book);let v=decode(&book,&file).unwrap();assert_eq!(v.run.sim.phase,Phase::Playing);assert_eq!(v.run.sim.tick,r.run.checkpoint.unwrap().tick);assert!(v.run.sim.entities[0].done);
  let mut legacy=file[..file.len()-4].to_vec();
  legacy[..4].copy_from_slice(b"SFS3");legacy.drain(20..24);
  legacy.extend(crc32(&legacy).to_le_bytes());
  assert_eq!(decode(&book,&legacy).unwrap().run.sim.tick,v.run.sim.tick);
  file[23]^=7;assert!(decode(&book,&file).is_err());
 }
}
