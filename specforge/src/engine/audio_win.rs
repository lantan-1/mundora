//! Streaming PCM via WinMM. Queued buffers live in stable heap allocations until reset.
use super::{music::RATE,runtime::Runtime};
use std::{ffi::c_void,mem::size_of,ptr::null_mut};
type H=*mut c_void;
#[repr(C)]
struct Format{format:u16,channels:u16,rate:u32,bytes:u32,align:u16,bits:u16,extra:u16}
#[repr(C)]
struct Header{data:*mut i16,length:u32,used:u32,user:usize,flags:u32,loops:u32,next:*mut Header,reserved:usize}
#[link(name="winmm")]extern "system"{
 fn waveOutOpen(h:*mut H,id:u32,f:*const Format,cb:usize,instance:usize,flags:u32)->u32;
 fn waveOutPrepareHeader(h:H,b:*mut Header,n:u32)->u32;
 fn waveOutUnprepareHeader(h:H,b:*mut Header,n:u32)->u32;
 fn waveOutWrite(h:H,b:*mut Header,n:u32)->u32;
 fn waveOutReset(h:H)->u32;
 fn waveOutClose(h:H)->u32;
}
const COUNT:u32=size_of::<Header>()as u32;
struct Buffer{header:Header,data:[i16;480],queued:bool,prepared:bool}
pub struct Audio{handle:H,buffers:Box<[Buffer;4]>}
impl Audio{
 pub fn open()->Option<Self>{unsafe{
  let f=Format{format:1,channels:1,rate:RATE,bytes:RATE*2,align:2,bits:16,extra:0};
  let mut h=null_mut();if waveOutOpen(&mut h,!0,&f,0,0,0)!=0{return None}
  let mut device=Self{handle:h,buffers:Box::new(std::array::from_fn(|_|Buffer{header:std::mem::zeroed(),data:[0;480],queued:false,prepared:false}))};
  for b in device.buffers.iter_mut(){b.header.data=b.data.as_mut_ptr();b.header.length=960;if waveOutPrepareHeader(h,&mut b.header,COUNT)!=0{return None}b.prepared=true;}
  Some(device)
 }}
 pub fn fill(&mut self,run:&mut Runtime){unsafe{
  for b in self.buffers.iter_mut(){
   if !b.queued||std::ptr::read_volatile(&raw const b.header.flags)&1!=0{
    run.audio(&mut b.data);
    b.queued=waveOutWrite(self.handle,&mut b.header,COUNT)==0;
   }
  }
 }}
}
impl Drop for Audio{fn drop(&mut self){unsafe{
 waveOutReset(self.handle);
 for b in self.buffers.iter_mut(){if b.prepared{waveOutUnprepareHeader(self.handle,&mut b.header,COUNT);}}
 waveOutClose(self.handle);
}}}
