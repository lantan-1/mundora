//! Win32 owns only input, a drawable, and system-font rasterization.
//! The offline renderer uses an invisible private DC and FBOs. It never presents a window.
#![allow(dead_code)]
use std::{ffi::{c_void, CStr},ptr::{null,null_mut},mem::{size_of,zeroed}};
pub type H = *mut c_void;
#[repr(C)]
struct Class { style:u32, callback:unsafe extern "system" fn(H,u32,usize,isize)->isize,cls:i32,win:i32,inst:H,icon:H,cursor:H,brush:H,menu:*const u16,name:*const u16 }
#[derive(Default)]
#[repr(C)]
struct Rect { l:i32,t:i32,r:i32,b:i32 }
#[repr(C)]
struct Msg { hwnd:H,id:u32,w:usize,l:isize,time:u32,x:i32,y:i32,private:u32 }
#[repr(C)]
struct Pfd { size:u16,version:u16,flags:u32,pixel_type:u8,color:u8,shifts:[u8;6],alpha:u8,alpha_shift:u8,accum:[u8;5],z:u8,stencil:u8,aux:u8,layer:u8,reserved:u8,mask:[u32;3] }
#[link(name="kernel32")]
extern "system" {
 fn GetModuleHandleW(n:*const u16)->H;
 fn LoadLibraryExW(n:*const u16,res:H,flags:u32)->H;
 fn GetProcAddress(lib:H,n:*const u8)->H;
 fn FreeLibrary(lib:H)->i32;
}
#[link(name="user32")]
extern "system" {
 fn SetProcessDPIAware()->i32;
 fn RegisterClassW(c:*const Class)->u16;
 fn LoadCursorW(h:H,c:*const u16)->H;
 fn CreateWindowExW(ex:u32,cls:*const u16,name:*const u16,style:u32,x:i32,y:i32,w:i32,h:i32,parent:H,menu:H,inst:H,param:H)->H;
 fn PostQuitMessage(code:i32);
 fn DefWindowProcW(h:H,m:u32,w:usize,l:isize)->isize;
 fn PeekMessageW(msg:*mut Msg,w:H,min:u32,max:u32,remove:u32)->i32;
 fn DispatchMessageW(msg:*const Msg)->isize;
 fn DestroyWindow(h:H)->i32;
 fn GetDC(h:H)->H;
 fn ReleaseDC(h:H,dc:H)->i32;
 fn GetClientRect(h:H,r:*mut Rect)->i32;
 fn AdjustWindowRect(r:*mut Rect,s:u32,menu:i32)->i32;
 fn ShowWindow(h:H,k:i32)->i32;
 fn SetWindowTextW(h:H,text:*const u16)->i32;
 fn GetSystemMetrics(i:i32)->i32;
 fn GetForegroundWindow()->H;
 fn IsIconic(h:H)->i32;
 fn MessageBoxW(h:H,msg:*const u16,title:*const u16,flags:u32)->i32;
 fn SetCapture(h:H)->H;
 fn ReleaseCapture()->i32;
}
#[link(name="gdi32")]
extern "system" {
 fn ChoosePixelFormat(dc:H,p:*const Pfd)->i32;
 fn SetPixelFormat(dc:H,i:i32,p:*const Pfd)->i32;
 fn SwapBuffers(dc:H)->i32;
 fn CreateCompatibleDC(dc:H)->H;
 fn DeleteDC(dc:H)->i32;
 fn CreateDIBSection(dc:H,info:*const i32,usage:u32,bits:*mut H,section:H,offset:u32)->H;
 fn SelectObject(dc:H,obj:H)->H;
 fn DeleteObject(obj:H)->i32;
 fn CreateFontW(h:i32,w:i32,e:i32,o:i32,weight:i32,it:u32,under:u32,strike:u32,cs:u32,out:u32,clip:u32,quality:u32,pf:u32,name:*const u16)->H;
 fn SetBkMode(dc:H,m:i32)->i32;
 fn SetTextColor(dc:H,c:u32)->u32;
 fn DrawTextW(dc:H,s:*const u16,n:i32,r:*mut Rect,f:u32)->i32;
 fn GdiFlush()->i32;
}
#[link(name="opengl32")]
extern "system" {
 fn wglCreateContext(dc:H)->H;
 fn wglMakeCurrent(dc:H,rc:H)->i32;
 fn wglDeleteContext(rc:H)->i32;
 fn wglGetProcAddress(n:*const u8)->H;
 fn glGetString(e:u32)->*const i8;
}
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
pub fn error(msg:&str){unsafe{MessageBoxW(null_mut(),wide(msg).as_ptr(),wide("SpecForge Player").as_ptr(),16);}}
pub unsafe fn proc_address(name:&[u8])->Result<H,String>{
 let mut p=wglGetProcAddress(name.as_ptr());
 if [0,1,2,3,usize::MAX].contains(&(p as usize)){
  p=GetProcAddress(GetModuleHandleW(wide("opengl32.dll").as_ptr()),name.as_ptr());
 }
 if p.is_null(){Err(format!("缺少图形接口 {}",String::from_utf8_lossy(name)))}else{Ok(p)}
}
// WM_KILLFOCUS is sent synchronously. A loss and return can both occur
// inside one PeekMessage call, before GetForegroundWindow is checked.
thread_local!{static BLURRED:std::cell::Cell<H>=const{std::cell::Cell::new(null_mut())};}
unsafe extern "system" fn callback(h:H,m:u32,w:usize,l:isize)->isize {
 if m==0x8{BLURRED.set(h);ReleaseCapture();}
 if m==0x14 {1} else if m==0x10 {PostQuitMessage(0);0} else{DefWindowProcW(h,m,w,l)}
}
pub struct Window { hwnd:H,pub dc:H,rc:H,pub keys:[bool;256],pub down:[bool;256],pub drag:[f32;2], pub pos:[i32;2],pub wheel:f32,pub lost_focus:bool,pub active:bool,pub minimized:bool }
impl Window {
 pub fn new(title:&str,width:i32,height:i32,visible:bool)->Result<Window,String>{
  Self::create(title,width,height,visible,false)
 }
 pub fn exact_1080p(title:&str)->Result<Window,String>{
  Self::create(title,1920,1080,true,true)
 }
 fn create(title:&str,width:i32,height:i32,visible:bool,borderless:bool)->Result<Window,String>{
 unsafe{
  SetProcessDPIAware();
  let inst=GetModuleHandleW(null());
  let class=wide("SpecForgeGLStudio3");
  let c=Class{style:0x23,callback,cls:0,win:0,inst,icon:null_mut(),cursor:LoadCursorW(null_mut(),32512usize as _),brush:null_mut(),menu:null(),name:class.as_ptr()};
  RegisterClassW(&c);
  let style=if visible&&!borderless{0xcf0000}else{0x80000000};
  let (sw,sh)=(GetSystemMetrics(0),GetSystemMetrics(1));
  if borderless&&(sw<width||sh<height){return Err("主显示器不足 1920×1080，未切换分辨率".into())}
  let (w,h)=if borderless{(width,height)}else if visible{let f=(sw as f32*0.92/width as f32).min((sh-112) as f32/height as f32).clamp(0.2,1.); ((width as f32*f) as i32,(height as f32*f) as i32)}else{(8,8)};
  let mut r=Rect{l:0,t:0,r:w,b:h};AdjustWindowRect(&mut r,style,0);
  let hwnd=CreateWindowExW(0,class.as_ptr(),wide(title).as_ptr(),style,(sw-r.r+r.l)/2,(sh-r.b+r.t)/2-if borderless{0}else{16},r.r-r.l,r.b-r.t,null_mut(),null_mut(),inst,null_mut());
  if hwnd.is_null(){return Err("无法创建 Windows 图形上下文窗口".into());}
  let dc=GetDC(hwnd);
  let mut this=Self{hwnd,dc,rc:null_mut(),keys:[false;256],down:[false;256],drag:[0.;2],pos:[0;2],wheel:0.,lost_focus:false,active:true,minimized:false};
  let p=Pfd{size:size_of::<Pfd>() as _,version:1,flags:0x25,color:32,alpha:8,z:24,stencil:8,..zeroed()};
  let id=ChoosePixelFormat(dc,&p);
  if id==0 || SetPixelFormat(dc,id,&p)==0{return Err("显卡不支持请求的像素格式".into())}
  this.rc=wglCreateContext(dc);
  if this.rc.is_null()||wglMakeCurrent(dc,this.rc)==0{return Err("无法建立 OpenGL 上下文".into())}
  if let Ok(p)=proc_address(b"wglSwapIntervalEXT\0"){
   let f:unsafe extern "system" fn(i32)->i32=std::mem::transmute(p);f(visible as i32);
  }
  if visible{
   let lib=LoadLibraryExW(wide("imm32.dll").as_ptr(),null_mut(),0x800);
   if !lib.is_null(){
    let fun=GetProcAddress(lib,b"ImmAssociateContext\0".as_ptr());
    if !fun.is_null(){let detach:unsafe extern "system" fn(H,H)->H=std::mem::transmute(fun);detach(hwnd,null_mut());}
    FreeLibrary(lib);
   }
   ShowWindow(hwnd,5);
  }
  Ok(this)
 }}
 pub fn desc(&self)->String{unsafe{
  [0x1f01,0x1f02,0x8b8c].iter().map(|&e|{let p=glGetString(e);if p.is_null(){"?".into()}else{CStr::from_ptr(p).to_string_lossy().into_owned()}}).collect::<Vec<String>>().join(" | ")
 }}
 pub fn title(&self,name:&str){unsafe{SetWindowTextW(self.hwnd,wide(name).as_ptr());}}
 pub fn swap(&self){unsafe{SwapBuffers(self.dc);}}
 pub fn size(&self)->(usize,usize){unsafe{let mut r:Rect=zeroed();GetClientRect(self.hwnd,&mut r);(r.r.max(1) as usize,r.b.max(1) as usize)}}
 pub fn pump(&mut self)->bool{unsafe{
  self.down.fill(false);self.drag=[0.;2];self.wheel=0.;
  let mut m:Msg=zeroed();
  while PeekMessageW(&mut m,null_mut(),0,0,1)!=0 {
   match m.id {
    0x10 | 0x12 => return false,
    0x100|0x101 if m.w<256=>{let v=m.id==0x100;self.down[m.w]|=v&&!self.keys[m.w];self.keys[m.w]=v;},
    0x200=>{let p=[m.l as i16 as i32,(m.l>>16) as i16 as i32];if self.keys[2]{self.drag[0]+=(p[0]-self.pos[0]) as f32;self.drag[1]+=(p[1]-self.pos[1]) as f32;}self.pos=p;},
    0x201|0x204=>{let b=if m.id==0x201 {1}else{2};self.keys[b]=true;self.down[b]=true;if b==2{self.pos=[m.l as i16 as i32,(m.l>>16) as i16 as i32];SetCapture(self.hwnd);}},
    0x202|0x205=>{let b=if m.id==0x202{1}else{2};self.keys[b]=false;if b==2{ReleaseCapture();}},
    0x20a=>self.wheel+=(m.w>>16) as i16 as f32/120.,
    0x8=>{BLURRED.set(self.hwnd);ReleaseCapture();},
    _=>{DispatchMessageW(&m);}
   }
  }
  self.active=GetForegroundWindow()==self.hwnd;self.minimized=IsIconic(self.hwnd)!=0;
  self.lost_focus=BLURRED.replace(null_mut())==self.hwnd;
  if !self.active||self.lost_focus||self.minimized{self.keys.fill(false);self.down.fill(false);self.drag=[0.;2];self.wheel=0.;}
  true
 }}
}
impl Drop for Window{
 fn drop(&mut self){unsafe{if !self.rc.is_null(){wglMakeCurrent(null_mut(),null_mut());wglDeleteContext(self.rc);}ReleaseDC(self.hwnd,self.dc);DestroyWindow(self.hwnd);}}
}
pub fn atlas(chars:&[char])->Result<Vec<u8>,String>{unsafe{
 let dc=CreateCompatibleDC(null_mut());let mut bits=null_mut();
 let size=2048i32;
 let desc=[40,size,-size,0x200001,0,0,0,0,0,0];
 let bmp=CreateDIBSection(dc,desc.as_ptr(),0,&mut bits,null_mut(),0);
 let font=CreateFontW(-46,0,0,0,600,0,0,0,1,0,0,4,0,wide("Microsoft YaHei UI").as_ptr());
 if bits.is_null()||dc.is_null()||font.is_null(){if !font.is_null(){DeleteObject(font);}if !bmp.is_null(){DeleteObject(bmp);}if !dc.is_null(){DeleteDC(dc);}return Err("无法生成系统字体字形".into())}
 let old=SelectObject(dc,bmp);let prev=SelectObject(dc,font);
 std::ptr::write_bytes(bits as *mut u8,0,2048*2048*4);
 SetBkMode(dc,1); SetTextColor(dc,0xffffff);
 for (i,c) in chars.iter().take(1024).enumerate(){
  let (x,y)=((i%32*64) as i32,(i/32*64) as i32);
  let mut r=Rect{l:x,t:y,r:x+64,b:y+64};
  let s=wide(&c.to_string());DrawTextW(dc,s.as_ptr(),s.len() as i32-1,&mut r,0x825);
 }
 GdiFlush();
 let out=std::slice::from_raw_parts(bits as *const u32,2048*2048).iter().map(|&v|v as u8).collect();
 SelectObject(dc,prev);SelectObject(dc,old);DeleteObject(font);DeleteObject(bmp);DeleteDC(dc);Ok(out)
}}

