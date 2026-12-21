//! Narrow C ABI for WebGL2. Views are valid up to the next mutating call.
#![allow(dead_code)]
mod engine;
mod geometry;
use engine::{archive::Res,book::{Book,MAX_BOOK},geo::Geo,pilot,progress,runtime::*,shaders,sim::*};
use std::cell::RefCell;
struct Client{book:Book,r:Runtime,world:Geo,noise:Vec<u8>,font:String,label:String,serial:u32,save:Vec<u8>,pcm:Vec<i16>}
#[derive(Default)]
struct Host{input:Vec<u8>,client:Option<Client>,error:String}
thread_local!{static HOST:RefCell<Host>=RefCell::new(Host::default());}
fn act(f:impl FnOnce(&mut Client)->Res<()>)->i32{HOST.with_borrow_mut(|host|{
 let result=host.client.as_mut().ok_or("场景尚未初始化").and_then(f);
 match result{Ok(())=>1,Err(e)=>{host.error=e.into();0}}
})}
impl Client{
 fn replace(&mut self,mut r:Runtime)->Res<()>{
  r.mixer.muted=self.r.mixer.muted;
  self.world=Geo::default();self.world=scenery(&r.project)?;
  self.label=label(&r.project.scene);self.font=r.hud.chars.iter().collect();
  self.r=r;self.serial+=1;Ok(())
 }
}
// A host must not silently ship an older runtime that cannot read section tables.
#[no_mangle]pub extern "C" fn specforge_abi_3_8()->u32{0x0003_0008}
#[no_mangle]pub extern "C" fn reserve(n:usize)->usize{HOST.with_borrow_mut(|h|{
 if n>MAX_BOOK||n==0{return 0}h.input=vec![0;n];h.input.as_mut_ptr()as usize
})}
#[no_mangle]pub extern "C" fn start(chapter:usize)->i32{HOST.with_borrow_mut(|h|{
 let result=(||->Res<Client>{
 let book=Book::open(std::mem::take(&mut h.input))?;let r=Runtime::load(&book,chapter)?;let world=scenery(&r.project)?;
 let font=r.hud.chars.iter().collect();let label=label(&r.project.scene);
 Ok(Client{book,r,world,noise:shaders::noise_bytes(),font,label,serial:1,save:vec![],pcm:vec![0;2048]})
 })();
 match result{Ok(c)=>{h.client=Some(c);1},Err(e)=>{h.error=e.into();0}}
})}
#[no_mangle]pub extern "C" fn restore()->i32{HOST.with_borrow_mut(|h|{
 let data=std::mem::take(&mut h.input);let Some(c)=h.client.as_mut()else{return 0};
 match progress::decode(&c.book,&data).and_then(|r|c.replace(r)){Ok(())=>1,Err(_)=>{c.r.run.sim.say("没有可读取的存档",140);0}}
})}
#[no_mangle]pub extern "C" fn frame(dt:f64,buttons:u32,dx:i32,dy:i32,cmd:u32,w:u32,h:u32)->i32{
 act(|c|{
  let u=Input{bits:buttons&KEYS,dx:dx.clamp(-32767,32767)as i16,dy:dy.clamp(-32767,32767)as i16};
  c.r.advance(dt,u,cmd);
  if let Some(next)=c.r.switch.take(){let r=c.r.switch_to(&c.book,next)?;c.replace(r)?}
  if c.r.save_pending{c.save=progress::encode(&c.r,&c.book);c.r.save_pending=false}
  c.r.present(w as usize,h as usize,None)
 })
}
#[no_mangle]pub extern "C" fn mix(n:usize)->usize{HOST.with_borrow_mut(|h|{
 let Some(c)=h.client.as_mut()else{return 0};if n>4096{return 0}c.pcm.resize(n,0);c.r.audio(&mut c.pcm);c.pcm.as_ptr()as usize
})}
#[no_mangle]pub extern "C" fn release_static(){HOST.with_borrow_mut(|h|{if let Some(c)=h.client.as_mut(){c.world=Geo::default();}})}
#[no_mangle]pub extern "C" fn saved(){HOST.with_borrow_mut(|h|{if let Some(c)=h.client.as_mut(){c.save.clear();}})}
#[no_mangle]pub extern "C" fn query(k:u32)->usize{HOST.with_borrow(|h|{
 if k==90{return h.error.as_ptr()as usize}if k==91{return h.error.len()}
 let Some(c)=h.client.as_ref()else{return 0};let r=&c.r;let g=&r.dynamic;
 match k{
  0=>c.serial as usize,1=>c.world.verts.as_ptr()as usize,2=>c.world.verts.len(),3=>c.world.idx.as_ptr()as usize,4=>c.world.idx.len(),
  5=>g.verts.as_ptr()as usize,6=>g.verts.len(),7=>g.idx.as_ptr()as usize,8=>g.idx.len(),9=>r.data.as_ptr()as usize,
  10=>r.hud.verts.as_ptr()as usize,11=>r.hud.verts.len(),12=>c.noise.as_ptr()as usize,
  13=>c.font.as_ptr()as usize,14=>c.font.len(),15=>r.project.assets.textures.len(),16=>c.label.as_ptr()as usize,17=>c.label.len(),
  18=>r.run.sim.tick as usize,19=>r.run.sim.phase as usize,20=>pilot::digest(&r.run.sim)as usize,
  21=>r.project.tape.len(),22=>c.book.fingerprint as usize,23=>c.save.as_ptr()as usize,24=>c.save.len(),25=>r.level,26=>r.count,
  27=>r.paused as usize,28=>r.replay as usize,29=>r.mixer.muted as usize,30=>c.book.content_id as usize,
  32..=39=>r.project.assets.textures.get((k-32)as usize).map(|a|a.as_ptr()as usize).unwrap_or_default(),
  _=>0
 }
})}
