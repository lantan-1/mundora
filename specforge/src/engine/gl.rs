//! Small context-owned OpenGL backend. No global function pointers or driver-specific library paths.
use super::{archive::*,geo::*,shaders,window::{self,H}};
use std::{ffi::CString,ptr::null,mem::size_of_val};
type Void=*const std::ffi::c_void;
const ARRAY:u32=0x8892;const ELEMENT:u32=0x8893;
const STATIC:u32=0x88e4;const STREAM:u32=0x88e0;
const FLOAT:u32=0x1406; const UINT:u32=0x1405;const BYTE:u32=0x1401;
const TEX2:u32=0xde1;const TEX_ARRAY:u32=0x8c1a;const RGBA:u32=0x1908;
const FBO:u32=0x8d40;const COLOR0:u32=0x8ce0;const DEPTH:u32=0x1902;const DEPTH_ATT:u32=0x8d00;
const LEQUAL:u32=0x0203;const NEAREST:i32=0x2600;const LINEAR:i32=0x2601;const CLAMP:i32=0x812F;
const TRI:u32=4;const DTEST:u32=0xb71;const TIME_ELAPSED:u32=0x88bf;const QUERY_RESULT:u32=0x8866;
macro_rules! loadgl{($($k:ident($($a:ty),*)$(->$r:ty)?;)+)=>{
 #[allow(non_snake_case)]struct Gl{$($k:unsafe extern "system" fn($($a),*)$(->$r)?,)+}
 impl Gl{unsafe fn load()->Result<Self,String>{Ok(Self{$($k:std::mem::transmute::<H,unsafe extern "system" fn($($a),*)$(->$r)?>(window::proc_address(concat!("gl",stringify!($k),"\0").as_bytes())?),)+})}}
}}
loadgl!{
 CreateShader(u32)->u32; ShaderSource(u32,i32,*const *const u8,*const i32); CompileShader(u32);
 GetShaderiv(u32,u32,*mut i32);GetShaderInfoLog(u32,i32,*mut i32,*mut u8);DeleteShader(u32);
 CreateProgram()->u32;AttachShader(u32,u32);LinkProgram(u32);UseProgram(u32);
 GetProgramiv(u32,u32,*mut i32);GetProgramInfoLog(u32,i32,*mut i32,*mut u8);DeleteProgram(u32);
 GetUniformLocation(u32,*const u8)->i32;Uniform1i(i32,i32);Uniform4fv(i32,i32,*const f32);UniformMatrix4fv(i32,i32,u8,*const f32);
 GenVertexArrays(i32,*mut u32);BindVertexArray(u32);DeleteVertexArrays(i32,*const u32);
 GenBuffers(i32,*mut u32);BindBuffer(u32,u32);BufferData(u32,isize,Void,u32);DeleteBuffers(i32,*const u32);
 EnableVertexAttribArray(u32);VertexAttribPointer(u32,i32,u32,u8,i32,Void);
 GenTextures(i32,*mut u32);BindTexture(u32,u32);ActiveTexture(u32);TexParameteri(u32,u32,i32);DeleteTextures(i32,*const u32);
 TexImage2D(u32,i32,i32,i32,i32,i32,u32,u32,Void);TexImage3D(u32,i32,i32,i32,i32,i32,i32,u32,u32,Void);
 TexSubImage3D(u32,i32,i32,i32,i32,i32,i32,i32,u32,u32,Void);GenerateMipmap(u32);
 GenFramebuffers(i32,*mut u32);BindFramebuffer(u32,u32);FramebufferTexture2D(u32,u32,u32,u32,i32);CheckFramebufferStatus(u32)->u32;DeleteFramebuffers(i32,*const u32);
 DrawBuffers(i32,*const u32);ReadBuffer(u32);GetError()->u32;Viewport(i32,i32,i32,i32);ClearColor(f32,f32,f32,f32);Clear(u32);
 DepthFunc(u32);Enable(u32);Disable(u32);BlendFunc(u32,u32);PolygonOffset(f32,f32);
 ReadPixels(i32,i32,i32,i32,u32,u32,H);DrawElements(u32,i32,u32,Void);DrawArrays(u32,i32,i32);
 Finish();
 GenQueries(i32,*mut u32);DeleteQueries(i32,*const u32);BeginQuery(u32,u32);EndQuery(u32);GetQueryObjectui64v(u32,u32,*mut u64);
}
#[derive(Default,Copy,Clone)]
struct Program{id:u32,vp:i32,light:i32,cascade:i32,d:i32}
#[derive(Default,Copy,Clone)]
struct Batch{vao:u32,vbo:u32,ebo:u32,count:i32}
impl Gl{
 unsafe fn check(&self,stage:&str)->Result<(),String>{let e=(self.GetError)();if e!=0{Err(format!("{stage}: OpenGL {e:#x}"))}else{Ok(())}}
 unsafe fn shader(&self,kind:u32,src:&str)->Result<u32,String>{
  let sh=(self.CreateShader)(kind);let data=src.as_bytes();let len=data.len()as i32;
  (self.ShaderSource)(sh,1,&data.as_ptr(),&len);(self.CompileShader)(sh);
  let mut ok=0;(self.GetShaderiv)(sh,0x8b81,&mut ok);
  if ok==0{let mut buf=[0u8;8192];let mut n=0;(self.GetShaderInfoLog)(sh,8191,&mut n,buf.as_mut_ptr());(self.DeleteShader)(sh);return Err(String::from_utf8_lossy(&buf[..n as usize]).into_owned())}
  Ok(sh)
 }
 unsafe fn program(&self,vs:&str,fs:&str)->Result<Program,String>{
  let v=self.shader(0x8b31,vs)?;let f=self.shader(0x8b30,fs)?;let p=(self.CreateProgram)();(self.AttachShader)(p,v);(self.AttachShader)(p,f);(self.LinkProgram)(p);
  (self.DeleteShader)(v);(self.DeleteShader)(f);let mut ok=0;
  (self.GetProgramiv)(p,0x8b82,&mut ok);if ok==0{let mut buf=[0u8;4096];let mut n=0;(self.GetProgramInfoLog)(p,4095,&mut n,buf.as_mut_ptr());return Err(String::from_utf8_lossy(&buf[..n as usize]).into_owned())}
  (self.UseProgram)(p);let loc=|s:&str|(self.GetUniformLocation)(p,CString::new(s).unwrap().as_ptr().cast());
  for(i,n)in ["u_noise","u_shadow","u_textures","u_image","u_depth","u_font"].iter().enumerate(){(self.Uniform1i)(loc(n),i as i32)}
  Ok(Program{id:p,vp:loc("u_vp"),light:loc("u_light"),cascade:loc("u_cascade"),d:loc("u_d[0]")})
 }
 unsafe fn bind(&self,p:Program,uniforms:&[f32;128]){
  (self.UseProgram)(p.id);
  if p.vp>=0{(self.UniformMatrix4fv)(p.vp,1,0,uniforms.as_ptr())}
  if p.light>=0{(self.UniformMatrix4fv)(p.light,1,0,uniforms[16..].as_ptr())}
  if p.d>=0{(self.Uniform4fv)(p.d,24,uniforms[32..].as_ptr());}
 }
 unsafe fn batch(&self,hud:bool)->Batch{
  let mut b=Batch::default();(self.GenVertexArrays)(1,&mut b.vao);(self.BindVertexArray)(b.vao);
  (self.GenBuffers)(1,&mut b.vbo);(self.BindBuffer)(ARRAY,b.vbo);
  (self.GenBuffers)(1,&mut b.ebo);(self.BindBuffer)(ELEMENT,b.ebo);
  let attrs:&[(i32,u32,u8,usize)]=if hud{&[(2,FLOAT,0,0),(2,FLOAT,0,8),(4,BYTE,1,16)]}else{&[(3,FLOAT,0,0),(3,FLOAT,0,12),(2,FLOAT,0,24),(4,BYTE,1,32),(4,BYTE,1,36)]};
  for(i,&(n,t,norm,offset))in attrs.iter().enumerate(){(self.EnableVertexAttribArray)(i as u32);(self.VertexAttribPointer)(i as u32,n,t,norm,if hud{20}else{40},offset as Void);}
  b
 }
 unsafe fn update(&self,b:&mut Batch,g:&Geo,usage:u32){
  (self.BindVertexArray)(b.vao);(self.BindBuffer)(ARRAY,b.vbo);(self.BufferData)(ARRAY,size_of_val(g.verts.as_slice())as isize,g.verts.as_ptr().cast(),usage);
  (self.BindBuffer)(ELEMENT,b.ebo);(self.BufferData)(ELEMENT,size_of_val(g.idx.as_slice())as isize,g.idx.as_ptr().cast(),usage);b.count=g.idx.len()as i32;
 }
 unsafe fn draw(&self,b:Batch){if b.count>0{(self.BindVertexArray)(b.vao);(self.DrawElements)(TRI,b.count,UINT,null());}}
 unsafe fn unit(&self,unit:u32,t:u32,id:u32){(self.ActiveTexture)(0x84c0+unit);(self.BindTexture)(t,id);}
 unsafe fn params(&self,t:u32,filter:i32,wrap:i32){(self.TexParameteri)(t,0x2801,filter);(self.TexParameteri)(t,0x2800,if filter==NEAREST{NEAREST}else{LINEAR});(self.TexParameteri)(t,0x2802,wrap);(self.TexParameteri)(t,0x2803,wrap);}
 unsafe fn tex(&self,unit:u32,id:u32,internal:i32,format:u32,w:i32,h:i32,filter:i32,data:Void){
  self.unit(unit,TEX2,id);self.params(TEX2,filter,if unit==0{0x2901}else{CLAMP});
  (self.TexImage2D)(TEX2,0,internal,w,h,0,format,if format==DEPTH{UINT}else{BYTE},data);
 }
 unsafe fn attach(&self,id:u32,color:u32,z:u32)->Result<(),String>{
  (self.BindFramebuffer)(FBO,id);
  if color!=0{(self.FramebufferTexture2D)(FBO,COLOR0,TEX2,color,0)}else{(self.DrawBuffers)(1,&0);(self.ReadBuffer)(0);}
  if z!=0{(self.FramebufferTexture2D)(FBO,DEPTH_ATT,TEX2,z,0)}
  let status=(self.CheckFramebufferStatus)(FBO);if status!=0x8cd5{return Err(format!("帧缓冲不可用 {status:#x}"))}Ok(())
 }
}
pub struct Gpu{
 gl:Gl,progs:[Program;5],batches:[Batch;3],textures:[u32;7],fbos:[u32;3],size:(i32,i32),offscreen:bool,pub desc:String,
 timer:u32,timing_enabled:bool,last_gpu_ms:Option<f64>,
}
impl Gpu{
 pub fn new(win:&window::Window,offscreen:bool)->Result<Self,String>{
  Self::with_shaders(win,offscreen,&shaders::make(false))
 }
 pub fn with_shaders(win:&window::Window,offscreen:bool,programs:&[(String,String);5])->Result<Self,String>{unsafe{
  let gl=Gl::load()?;let mut progs=[Program::default();5];
  for(i,(vs,fs))in programs.iter().enumerate(){progs[i]=gl.program(vs,fs).map_err(|m|format!("着色器 {i} 编译失败 · {m}"))?;}
  let batches=[gl.batch(false),gl.batch(false),gl.batch(true)];
  let mut textures=[0u32;7];(gl.GenTextures)(7,textures.as_mut_ptr());let mut fbos=[0u32;3];(gl.GenFramebuffers)(3,fbos.as_mut_ptr());
  gl.tex(1,textures[1],0x81a6,DEPTH,4096,2048,LINEAR,null());
  (gl.TexParameteri)(TEX2,0x884c,0x884e);(gl.TexParameteri)(TEX2,0x884d,LEQUAL as i32);
  gl.attach(fbos[0],0,textures[1])?;
  let noise=shaders::noise_bytes();gl.tex(0,textures[0],0x8058,RGBA,256,256,0x2703,noise.as_ptr().cast());(gl.GenerateMipmap)(TEX2);
  if cfg!(windows){(gl.Enable)(0x809d);}(gl.DepthFunc)(LEQUAL);(gl.ClearColor)(0.,0.,0.,1.);
  gl.check("初始化")?;
  let timer=if cfg!(windows){let mut q=0;(gl.GenQueries)(1,&mut q);q}else{0};
  Ok(Self{gl,progs,batches,textures,fbos,size:(0,0),offscreen,desc:win.desc(),timer,timing_enabled:false,last_gpu_ms:None})
 }}
 pub fn timestamp_supported(&self)->bool{self.timer!=0}
 pub fn enable_timing(&mut self,enabled:bool){self.timing_enabled=enabled&&self.timer!=0;}
 pub fn last_gpu_ms(&self)->Option<f64>{self.last_gpu_ms}
 pub fn upload(&mut self,world:&Geo,assets:&Assets,chars:&[char])->Result<(),String>{unsafe{
  let gl=&self.gl;gl.update(&mut self.batches[0],world,STATIC);
  let atlas=window::atlas(chars)?;
  gl.tex(5,self.textures[5],0x8229,0x1903,2048,2048,0x2703,atlas.as_ptr().cast());(gl.GenerateMipmap)(TEX2);
  gl.unit(2,TEX_ARRAY,self.textures[2]);gl.params(TEX_ARRAY,0x2703,0x2901);
  let layers=assets.textures.len().max(1)as i32;
  (gl.TexImage3D)(TEX_ARRAY,0,0x8058,TEX as i32,TEX as i32,layers,0,RGBA,BYTE,null());
  for(i,t)in assets.textures.iter().enumerate(){(gl.TexSubImage3D)(TEX_ARRAY,0,0,0,i as i32,TEX as i32,TEX as i32,1,RGBA,BYTE,t.as_ptr().cast());}
  (gl.GenerateMipmap)(TEX_ARRAY);gl.check("上传场景")
 }}
 fn resize(&mut self,w:i32,h:i32)->Result<(),String>{unsafe{
  let gl=&self.gl;if self.size==(w,h){return Ok(())}
  if !(1..=8192).contains(&w)||!(1..=8192).contains(&h){return Err("渲染目标尺寸超限".into())}
  gl.tex(3,self.textures[3],0x8058,RGBA,w,h,0x2703,null());(gl.GenerateMipmap)(TEX2);
  gl.tex(4,self.textures[4],0x81a6,DEPTH,w,h,NEAREST,null());
  gl.attach(self.fbos[1],self.textures[3],self.textures[4])?;
  if self.offscreen{gl.tex(6,self.textures[6],0x8058,RGBA,w,h,LINEAR,null());gl.attach(self.fbos[2],self.textures[6],0)?;}
  gl.check("调整画面")?;self.size=(w,h);Ok(())
 }}
 pub fn render(&mut self,u:&[f32;128],actors:&Geo,hud:&[super::hud::UiVertex],w:i32,h:i32)->Result<(),String>{unsafe{
  self.resize(w,h)?;let gl=&self.gl;let timed=self.timing_enabled&&self.timer!=0;self.last_gpu_ms=None;
  if timed{(gl.BeginQuery)(TIME_ELAPSED,self.timer);}
  gl.update(&mut self.batches[1],actors,STREAM);
  (gl.Disable)(0x0be2);(gl.Enable)(DTEST);(gl.BindFramebuffer)(FBO,self.fbos[0]);(gl.Viewport)(0,0,2048,2048);(gl.Clear)(0x100);
  (gl.Enable)(0x8037);(gl.PolygonOffset)(1.3,1.45);gl.bind(self.progs[0],u);
  for tile in 0..2{
   (gl.Viewport)(tile*2048,0,2048,2048);
   (gl.Uniform1i)(self.progs[0].cascade,tile);
   gl.draw(self.batches[0]);gl.draw(self.batches[1]);
  }
  (gl.Disable)(0x8037);
  (gl.BindFramebuffer)(FBO,self.fbos[1]);(gl.Viewport)(0,0,w,h);(gl.Clear)(0x4100);
  (gl.Disable)(DTEST);gl.bind(self.progs[1],u);(gl.DrawArrays)(TRI,0,3);
  (gl.Enable)(DTEST);gl.bind(self.progs[2],u);gl.draw(self.batches[0]);gl.draw(self.batches[1]);
  (gl.BindFramebuffer)(FBO,if self.offscreen{self.fbos[2]}else{0});
  gl.unit(3,TEX2,self.textures[3]);(gl.GenerateMipmap)(TEX2);(gl.Disable)(DTEST);
  gl.bind(self.progs[3],u);(gl.DrawArrays)(TRI,0,3);
  if !hud.is_empty(){let b=self.batches[2];(gl.BindVertexArray)(b.vao);(gl.BindBuffer)(ARRAY,b.vbo);
   (gl.BufferData)(ARRAY,size_of_val(hud)as isize,hud.as_ptr().cast(),STREAM);
   (gl.Enable)(0xbe2);(gl.BlendFunc)(0x0302,0x0303);gl.bind(self.progs[4],u);(gl.DrawArrays)(TRI,0,hud.len()as i32);(gl.Disable)(0xbe2);
  }
  gl.check("绘制")?;
  if timed{(gl.EndQuery)(TIME_ELAPSED);let mut ns=0;(gl.GetQueryObjectui64v)(self.timer,QUERY_RESULT,&mut ns);self.last_gpu_ms=Some(ns as f64/1_000_000.);}
  Ok(())
 }}
 pub fn pixels(&self)->Result<Vec<u8>,String>{unsafe{
  let(w,h)=self.size;let mut buf=vec![0u8;(w*h*4)as usize];
  (self.gl.ReadPixels)(0,0,w,h,RGBA,BYTE,buf.as_mut_ptr().cast());self.gl.check("读取画面")?;
  Ok(buf)
 }}
 pub fn sync(&self){unsafe{(self.gl.Finish)()}}
}
impl Drop for Gpu{fn drop(&mut self){unsafe{
 let gl=&self.gl;(gl.UseProgram)(0);for p in self.progs{(gl.DeleteProgram)(p.id)}
 for b in self.batches{(gl.DeleteVertexArrays)(1,&b.vao);(gl.DeleteBuffers)(1,&b.vbo);(gl.DeleteBuffers)(1,&b.ebo);}
 (gl.DeleteFramebuffers)(3,self.fbos.as_ptr());(gl.DeleteTextures)(7,self.textures.as_ptr());if self.timer!=0{(gl.DeleteQueries)(1,&self.timer);}
}}}
