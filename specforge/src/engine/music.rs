//! Local event-driven synthesizer. No recorded samples, decoders, or sound files.
use super::math::hash;
use std::f32::consts::PI;
pub const RATE:u32=24000;
const TAU:f32=2.*PI;
struct Voice{age:u32,n:u32,phase:f32,start:f32,end:f32,level:f32,noise:f32,attack:f32}
pub struct Mixer{voices:Vec<Voice>,cursor:u32,seed:u32,scale:i32,pub muted:bool}
impl Mixer{
 pub fn new(seed:u32)->Self{Self{voices:Vec::with_capacity(36),cursor:0,seed,scale:[0,-2,3,5][(seed%4)as usize],muted:false}}
 fn tone(&mut self,f:f32,g:f32,time:f32,vol:f32,noise:f32,fade:f32){
  if self.voices.len()>=32{self.voices.remove(0);}
  self.voices.push(Voice{age:0,n:(time*RATE as f32)as u32,phase:0.,start:f,end:g,level:vol,noise,attack:fade*RATE as f32})
 }
 pub fn event(&mut self,id:u8){
  match id{
   1=>self.tone(145.,520.,0.27,0.072,0.29,0.006),
   2=>{self.tone(659.,659.,0.85,0.102,0.,0.008);self.tone(987.,988.,1.1,0.06,0.,0.075)},
   3=>{self.tone(820.,102.,0.17,0.135,0.13,0.001);self.tone(196.,43.,0.12,0.132,0.36,0.002)},
   4=>self.tone(315.,52.,0.41,0.108,0.78,0.07),
   5=>{self.tone(104.,32.,1.65,0.142,0.32,0.024);self.tone(174.,174.,1.9,0.068,0.,0.17)},
   6=>self.tone(178.,52.,0.37,0.21,0.36,0.002),
   7=>{self.tone(118.,28.,0.6,0.17,0.49,0.002);self.tone(1200.,227.,0.38,0.067,0.14,0.005)},
   8=>{for(i,n)in [0,7,12,16,19,24].iter().enumerate(){let f=220.*2f32.powf((*n+self.scale)as f32/12.);self.tone(f,f,3.7,0.115,0.,0.012+i as f32*0.126);}},
   9=>{self.tone(195.,78.,1.54,0.12,0.,0.06);self.tone(130.,87.,2.,0.12,0.02,0.08)},
   10=>self.tone(79.,50.,0.116,0.043,0.67,0.003),
   11=>self.tone(380.,603.,0.43,0.045,0.07,0.05),
   12=>{self.tone(270.,49.,0.22,0.106,0.62,0.018);self.tone(1104.,757.,0.39,0.051,0.03,0.01)},
   13=>{for n in [0,7,12,16]{let f=110.*2f32.powf(n as f32/12.);self.tone(f*1.5,f,1.37,0.105,0.03,0.036)}self.tone(95.,27.,0.78,0.135,0.45,0.016)},
   _=>{}
  }
 }
 fn melody(&mut self){
  let beat=self.cursor/11250;
  let chord=(beat/8%8)as usize;
  let base=[0,-5,-8,-3,0,-5,-3,-5][chord]+self.scale;
  let freq=|m:i32|110.*2f32.powf(m as f32/12.);
  if beat%8==0{for n in [0,7,12]{let f=freq(base+n);self.tone(f,f*1.001,6.,0.031,0.,0.72);}}
  let line=[19,24,26,31,-1,28,26,-1,24,-1,19,16,19,-1,24,-1,16,19,24,-1,26,24,19,-1,14,19,-1,21,19,-1,-1,-1];
  let n=line[(beat%32)as usize];if n>0{let f=freq(n+self.scale);self.tone(f,f,1.8,0.042,0.,0.016);self.tone(2.*f,2.*f,0.8,0.011,0.,0.023);}
 }
 pub fn mix(&mut self,out:&mut [i16]){
  if self.muted{out.fill(0);self.voices.clear();return}
  for sample in out{
   if self.cursor%11250==0{self.melody();}
   let nz=(hash(self.cursor.wrapping_add(self.seed))>>8)as f32/8388608.-1.;let mut x=0.;
   for v in &mut self.voices{
    let u=v.age as f32/v.n as f32;
    let freq=v.start+(v.end-v.start)*(1.-(1.-u).powi(3));v.phase+=freq*TAU/RATE as f32;
    if v.phase>TAU{v.phase-=TAU}
    let env=(v.age as f32/v.attack).min(1.)*(1.-u).powi(3);
    x+=env*v.level*((1.-v.noise)*v.phase.sin()+v.noise*nz);v.age+=1;
   }
   self.voices.retain(|v|v.age<v.n);*sample=(x/(1.+x.abs())*30200.)as i16;self.cursor=self.cursor.wrapping_add(1);
  }
 }
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn audio_events_and_mute(){let mut m=Mixer::new(22);m.event(3);let mut pcm=[0;2400];m.mix(&mut pcm);assert!(pcm.iter().any(|v|*v>800));m.muted=true;m.mix(&mut pcm);assert_eq!(pcm,[0;2400]);}
}
