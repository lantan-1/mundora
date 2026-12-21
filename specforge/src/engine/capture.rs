//! Offscreen GPU readback, image statistics and a dependency-free truecolor PNG writer.
use super::{archive::crc32,frame::Camera,runtime::{scenery,Runtime}};
#[cfg(windows)] use super::{gl::Gpu,window::Window};
#[cfg(all(target_os="linux",feature="vulkan"))] use super::vulkan::Gpu;
#[cfg(not(any(windows,all(target_os="linux",feature="vulkan"))))]
use unavailable::Gpu;

// The dependency-free compiler can inspect, simulate and cook without a GPU.
#[cfg(not(any(windows,all(target_os="linux",feature="vulkan"))))]
mod unavailable {
    use super::super::{archive::Assets,geo::Geo,hud::UiVertex};
    pub struct Gpu { pub desc: String }
    fn disabled<T>() -> Result<T,String> {
        Err("此工具仅含无图形核心。Linux 离屏渲染请运行 build.sh 构建 Vulkan 版本".into())
    }
    impl Gpu {
        pub fn new() -> Result<Self,String> { disabled() }
        pub fn upload(&mut self,_:&Geo,_:&Assets,_:&[char]) -> Result<(),String> { disabled() }
        pub fn render(&mut self,_:&[f32],_:&Geo,_:&[UiVertex],_:i32,_:i32) -> Result<(),String> { disabled() }
        pub fn pixels(&self) -> Result<Vec<u8>,String> { disabled() }
    }
}
pub struct Studio{gpu:Gpu,#[cfg(windows)] _window:Window}
impl Studio{
 pub fn device_desc(&self)->&str{&self.gpu.desc}
 pub fn software(&self)->Option<bool>{
  #[cfg(all(target_os="linux",feature="vulkan"))] {Some(self.gpu.software)}
  #[cfg(windows)] {
   let driver=self.device_desc().to_ascii_lowercase();
   Some(["llvmpipe","swiftshader","softpipe","gdi generic","microsoft basic render","software rasterizer"].iter().any(|s|driver.contains(s)))
  }
  #[cfg(not(any(windows,all(target_os="linux",feature="vulkan"))))] {None}
 }
 #[cfg(not(windows))]
 pub fn new()->Result<Self,String>{Ok(Self{gpu:Gpu::new()?})}
 #[cfg(windows)]
 pub fn new()->Result<Self,String>{let window=Window::new("SpecForge offscreen",8,8,false)?;let gpu=Gpu::new(&window,true)?;Ok(Self{gpu,_window:window})}
 pub fn upload(&mut self,r:&Runtime)->Result<(usize,usize),String>{
  let g=scenery(&r.project)?;self.gpu.upload(&g,&r.project.assets,&r.hud.chars)?;Ok((g.verts.len(),g.idx.len()/3))
 }
 pub fn draw(&mut self,r:&mut Runtime,w:usize,h:usize,cam:Option<Camera>)->Result<(),String>{
  r.present(w,h,cam)?;self.gpu.render(&r.data,&r.dynamic,&r.hud.verts,w as i32,h as i32)
 }
 pub fn draw_timed(&mut self,r:&mut Runtime,w:usize,h:usize,cam:Option<Camera>,frame_ms:Option<f64>,gpu_ms:Option<f64>,lighting:Option<f32>,material:Option<f32>,lamps:bool)->Result<(),String>{
  r.present(w,h,cam)?;
  if let Some(mode)=lighting{r.data[88]=mode;}
  if let Some(mode)=material{r.data[92]=mode;}
  if !lamps{for i in 0..4{r.data[115+i*4]=0.;}}
  if frame_ms.is_some()||gpu_ms.is_some(){r.hud.frame_overlay(frame_ms,gpu_ms);}
  self.gpu.render(&r.data,&r.dynamic,&r.hud.verts,w as i32,h as i32)
 }
 pub fn enable_timing(&mut self,enabled:bool){
  #[cfg(all(target_os="linux",feature="vulkan"))] self.gpu.enable_timing(enabled);
  #[cfg(windows)] self.gpu.enable_timing(enabled);
 }
 pub fn timestamp_supported(&self)->bool{
  #[cfg(all(target_os="linux",feature="vulkan"))] {return self.gpu.timestamp_supported()}
  #[cfg(windows)] {return self.gpu.timestamp_supported()}
  #[cfg(not(any(all(target_os="linux",feature="vulkan"),windows)))] {false}
 }
 pub fn last_gpu_ms(&self)->Option<f64>{
  #[cfg(all(target_os="linux",feature="vulkan"))] {return self.gpu.last_gpu_ms()}
  #[cfg(windows)] {return self.gpu.last_gpu_ms()}
  #[cfg(not(any(all(target_os="linux",feature="vulkan"),windows)))] {None}
 }
 pub fn take(&self,w:usize,h:usize)->Result<Image,String>{
  Image::from_rgba(w,h,self.gpu.pixels()?)
 }
}
pub struct Image{pub w:usize,pub h:usize,pub levels:usize,pub mean:f64,pub pixels:Vec<u8>}
impl Image{
 pub fn from_rgba(w:usize,h:usize,data:Vec<u8>)->Result<Self,String>{
  if w*h*4!=data.len(){return Err("像素读回长度异常".into())}
  let mut bins=[false;256];let mut sum=0u64;
  for p in data.chunks_exact(4){let y=(u32::from(p[0])*54+u32::from(p[1])*183+u32::from(p[2])*19)>>8;bins[y as usize]=true;sum+=u64::from(y);}
  let levels=bins.into_iter().filter(|&x|x).count();
  if levels<4{return Err("输出接近纯色，请检查渲染设备、场景和相机".into())}
  Ok(Image{w,h,levels,mean:sum as f64/(w*h)as f64,pixels:data})
 }
 pub fn report(&self)->String{format!(r#"{{"width":{},"height":{},"luma_levels":{},"mean_luma":{:.2},"rgba_bottom_up_crc32":"{:08x}"}}"#,self.w,self.h,self.levels,self.mean,crc32(&self.pixels))}
 pub fn png(&self)->Vec<u8>{png(self.w,self.h,&self.pixels)}
}
fn chunk(png:&mut Vec<u8>,kind:&[u8;4],data:&[u8]){
 png.extend((data.len()as u32).to_be_bytes());let start=png.len();png.extend(kind);png.extend(data);let crc=crc32(&png[start..]);png.extend(crc.to_be_bytes());
}
pub fn png(w:usize,h:usize,bottom_up:&[u8])->Vec<u8>{
 let mut png=b"\x89PNG\r\n\x1a\n".to_vec();let mut ihdr=Vec::new();
 ihdr.extend((w as u32).to_be_bytes());ihdr.extend((h as u32).to_be_bytes());ihdr.extend([8,2,0,0,0]);chunk(&mut png,b"IHDR",&ihdr);
 let mut data=Vec::with_capacity((w*3+1)*h);
 for row in bottom_up.chunks_exact(w*4).rev(){data.push(0);for p in row.chunks_exact(4){data.extend(&p[..3])}}
 let mut z=vec![0x78,0x01];let mut a=1u32;let mut b=0u32;
 let mut iter=data.chunks(65535).peekable();
 while let Some(block)=iter.next(){let len=block.len()as u16;z.push(iter.peek().is_none()as u8);z.extend(len.to_le_bytes());z.extend((!len).to_le_bytes());z.extend(block);
  for part in block.chunks(4096){for &x in part{a+=u32::from(x);b+=a;}a%=65521;b%=65521;}
 }
 z.extend(((b<<16)|a).to_be_bytes());chunk(&mut png,b"IDAT",&z);chunk(&mut png,b"IEND",&[]);png
}
#[cfg(test)]mod tests{use super::*;#[test]fn png_row_order(){let b=png(1,2,&[255,0,0,255,0,255,0,255]);assert!(b.windows(8).any(|v|v==[0,0,255,0,0,255,0,0]));}}
