//! SDL2 window, events and queued PCM for the standalone Linux player.
//! Prefer a direct OpenGL 3.3 drawable. The second path presents Vulkan
//! readbacks in an SDL software texture and also runs on SDL's dummy driver.
use std::{ffi::{c_char,c_void,CStr,CString},ptr::{null,null_mut}};
use crate::{engine::{capture::Studio,runtime::{label,scenery,Runtime}},gl,R};
#[path="atlas_linux.rs"] mod font;
pub use font::atlas;
pub type H=*mut c_void;
const OPENGL:u32=2;
const HIDDEN:u32=8;
const RESIZABLE:u32=0x20;
const CENTERED:i32=0x2fff0000;
// SDL_PIXELFORMAT_RGBA32 on little-endian Linux.
#[cfg(target_endian="little")]
const RGBA:u32=0x16762004;
#[cfg(target_endian="big")]
const RGBA:u32=0x16462004;

#[repr(C)]
struct AudioSpec{
    frequency:i32,format:u16,channels:u8,silence:u8,samples:u16,padding:u16,
    size:u32,callback:Option<unsafe extern "C" fn(H,*mut u8,i32)>,userdata:H,
}
// SDL2 keeps SDL_Event at 56 bytes on 64-bit Linux. Only integer fields of
// the keyboard, mouse and window variants are read after a successful poll.
#[derive(Default)]
#[repr(C,align(8))]
struct Event([u32;14]);
const _:()=assert!(std::mem::size_of::<Event>()==56);
#[link(name="libSDL2-2.0.so.0",kind="dylib",modifiers="+verbatim")]
extern "C" {
    fn SDL_Init(flags:u32)->i32;
    fn SDL_InitSubSystem(flags:u32)->i32;
    fn SDL_Quit();
    fn SDL_GetError()->*const c_char;
    fn SDL_CreateWindow(title:*const c_char,x:i32,y:i32,w:i32,h:i32,flags:u32)->H;
    fn SDL_DestroyWindow(window:H);
    fn SDL_GetWindowSize(window:H,w:*mut i32,h:*mut i32);
    fn SDL_SetWindowTitle(window:H,title:*const c_char);
    fn SDL_PollEvent(e:*mut Event)->i32;
    fn SDL_PushEvent(e:*mut Event)->i32;
    fn SDL_GL_SetAttribute(attr:i32,value:i32)->i32;
    fn SDL_GL_CreateContext(window:H)->H;
    fn SDL_GL_DeleteContext(context:H);
    fn SDL_GL_SwapWindow(window:H);
    fn SDL_GL_SetSwapInterval(interval:i32)->i32;
    fn SDL_GL_GetProcAddress(name:*const u8)->H;
    fn SDL_GL_GetDrawableSize(window:H,w:*mut i32,h:*mut i32);
    fn SDL_CreateRenderer(window:H,index:i32,flags:u32)->H;
    fn SDL_DestroyRenderer(renderer:H);
    fn SDL_CreateTexture(renderer:H,format:u32,mode:i32,w:i32,h:i32)->H;
    fn SDL_DestroyTexture(texture:H);
    fn SDL_UpdateTexture(texture:H,rect:H,pixels:*const u8,pitch:i32)->i32;
    fn SDL_RenderCopyEx(renderer:H,texture:H,src:H,dst:H,angle:f64,center:H,flip:i32)->i32;
    fn SDL_RenderReadPixels(renderer:H,rect:H,format:u32,data:*mut u8,pitch:i32)->i32;
    fn SDL_RenderPresent(renderer:H);
    fn SDL_OpenAudioDevice(name:*const c_char,capture:i32,want:*const AudioSpec,got:*mut AudioSpec,changes:i32)->u32;
    fn SDL_PauseAudioDevice(id:u32,pause:i32);
    fn SDL_GetQueuedAudioSize(id:u32)->u32;
    fn SDL_QueueAudio(id:u32,data:*const i16,len:u32)->i32;
    fn SDL_CloseAudioDevice(id:u32);
}
fn last_error()->String{
    unsafe{CStr::from_ptr(SDL_GetError()).to_string_lossy().into_owned()}
}
pub fn error(message:&str){eprintln!("Voyager · {message}")}
pub unsafe fn proc_address(name:&[u8])->R<H>{
    let p=SDL_GL_GetProcAddress(name.as_ptr());
    if p.is_null(){Err(format!("OpenGL 接口不可用 · {}",String::from_utf8_lossy(name)))}else{Ok(p)}
}
fn title_c(text:&str)->CString{CString::new(text).unwrap_or_else(|_|CString::new("Voyager").unwrap())}

pub struct Window{
    handle:H,context:H,renderer:H,
    pub keys:[bool;256],pub down:[bool;256],pub drag:[f32;2],pub wheel:f32,
    pub lost_focus:bool,pub active:bool,pub minimized:bool,
    right:bool,shifts:[bool;2],
}
impl Window{
    pub fn new(title:&str,w:i32,h:i32,visible:bool)->R<Self>{
        let title=title_c(title);
        unsafe{
            if SDL_Init(0x20)!=0{return Err(last_error())}
            let mut win=Self{handle:null_mut(),context:null_mut(),renderer:null_mut(),keys:[false;256],
                down:[false;256],drag:[0.;2],wheel:0.,lost_focus:false,active:true,minimized:false,right:false,shifts:[false;2]};
            let flags=if visible{RESIZABLE}else{HIDDEN};
            if visible&&std::env::var_os("SF_FORCE_VULKAN").is_none(){
                for (attr,value) in [(17,3),(18,3),(21,1),(5,1)]{SDL_GL_SetAttribute(attr,value);}
                let handle=SDL_CreateWindow(title.as_ptr(),CENTERED,CENTERED,w,h,flags|OPENGL|0x2000);
                if !handle.is_null(){
                    let ctx=SDL_GL_CreateContext(handle);
                    if !ctx.is_null(){
                        win.handle=handle;win.context=ctx;SDL_GL_SetSwapInterval(1);return Ok(win)
                    }
                    SDL_DestroyWindow(handle);
                }
            }
            win.handle=SDL_CreateWindow(title.as_ptr(),CENTERED,CENTERED,w,h,flags);
            if win.handle.is_null(){return Err(last_error())}
            win.renderer=SDL_CreateRenderer(win.handle,-1,1);
            if win.renderer.is_null(){return Err(last_error())}
            Ok(win)
        }
    }
    pub fn title(&self,name:&str){unsafe{SDL_SetWindowTitle(self.handle,title_c(name).as_ptr())}}
    pub fn desc(&self)->String{
        unsafe{
            let Ok(raw)=proc_address(b"glGetString\0")else{return "OpenGL 3.3".into()};
            let get:unsafe extern "C" fn(u32)->*const c_char=std::mem::transmute(raw);
            let name=|query|{
                let s=get(query);
                if s.is_null(){String::new()}else{CStr::from_ptr(s).to_string_lossy().into_owned()}
            };
            format!("{} | {}",name(0x1F01),name(0x1F02))
        }
    }
    pub fn size(&self)->(usize,usize){
        let (mut w,mut h)=(0,0);
        unsafe{
            if self.context.is_null(){SDL_GetWindowSize(self.handle,&mut w,&mut h)}
            else{SDL_GL_GetDrawableSize(self.handle,&mut w,&mut h)}
        }
        (w.clamp(1,4096)as usize,h.clamp(1,4096)as usize)
    }
    fn release(&mut self){
        self.keys.fill(false);self.down.fill(false);self.shifts.fill(false);
        self.drag=[0.;2];self.right=false;self.wheel=0.;
    }
    fn button(&mut self,k:usize,held:bool){
        if held&&!self.keys[k]{self.down[k]=true}
        self.keys[k]=held;
    }
    fn consume(&mut self,e:&Event)->bool{
        let v=&e.0;
        match v[0]{
            0x100=>return false,
            0x200=>match v[3]as u8{
                7=>{self.lost_focus=true;self.minimized=true;self.release()},
                8|9=>self.minimized=false,
                12=>self.active=true,
                13=>{self.lost_focus=true;self.active=false;self.release()},
                14=>return false,
                _=>{}
            },
            0x300|0x301=>{
                let held=v[0]==0x300;
                let k=match v[4]{
                    4..=29=>v[4]-4+65,40|88=>13,41=>27,42=>8,44=>32,58=>112,
                    79=>39,80=>37,81=>40,82=>38,
                    225|229=>{
                        self.shifts[usize::from(v[4]==229)]=held;
                        self.button(16,self.shifts[0]||self.shifts[1]);return true
                    }
                    _=>return true,
                };
                self.button(k as usize,held);
            }
            0x400 if self.right=>{self.drag[0]+=v[7]as i32 as f32;self.drag[1]+=v[8]as i32 as f32;}
            0x401|0x402=>match v[4]as u8{
                1=>self.button(1,v[0]==0x401),
                3=>self.right=v[0]==0x401,
                _=>{}
            }
            0x403=>self.wheel+=v[5]as i32 as f32*if v[6]==1{-1.}else{1.},
            _=>{}
        }
        true
    }
    pub fn pump(&mut self)->bool{
        self.lost_focus=false;self.down.fill(false);self.drag=[0.;2];self.wheel=0.;
        let mut e=Event::default();
        while unsafe{SDL_PollEvent(&mut e)}==1{
            if !self.consume(&e){return false}
        }
        true
    }
}
impl Drop for Window{
    fn drop(&mut self){unsafe{
        if !self.renderer.is_null(){SDL_DestroyRenderer(self.renderer)}
        if !self.context.is_null(){SDL_GL_DeleteContext(self.context)}
        if !self.handle.is_null(){SDL_DestroyWindow(self.handle)}
        SDL_Quit()
    }}
}


pub struct Audio{dev:u32}
impl Audio{
    pub fn open()->Option<Self>{
        let format=if cfg!(target_endian="little"){0x8010}else{0x9010};
        let want=AudioSpec{frequency:24000,format,channels:1,silence:0,samples:512,
            padding:0,size:0,callback:None,userdata:null_mut()};
        unsafe{
            if SDL_InitSubSystem(0x10)!=0{return None}
            let dev=SDL_OpenAudioDevice(null(),0,&want,null_mut(),0);
            if dev==0{return None}
            SDL_PauseAudioDevice(dev,0);Some(Self{dev})
        }
    }
    pub fn fill(&mut self,r:&mut Runtime){
        let mut pcm=[0i16;512];
        for _ in 0..4{
            if unsafe{SDL_GetQueuedAudioSize(self.dev)}>=3072{break}
            r.audio(&mut pcm);
            if unsafe{SDL_QueueAudio(self.dev,pcm.as_ptr(),1024)}!=0{break}
        }
    }
}
impl Drop for Audio{
    fn drop(&mut self){unsafe{SDL_CloseAudioDevice(self.dev)}}
}

pub enum Display{
    Direct(Box<gl::Gpu>),
    Readback{studio:Box<Studio>,image:Texture},
}
pub struct Texture{handle:H,w:usize,h:usize}
impl Drop for Texture{
    fn drop(&mut self){if !self.handle.is_null(){unsafe{SDL_DestroyTexture(self.handle)}}}
}
impl Display{
    pub fn new(win:&Window,_offscreen:bool)->R<Self>{
        if !win.context.is_null(){
            return Ok(Self::Direct(Box::new(gl::Gpu::new(win,false)?)))
        }
        let studio=Box::new(Studio::new()?);
        Ok(Self::Readback{studio,image:Texture{handle:null_mut(),w:0,h:0}})
    }
    pub fn draw(&mut self,state:&mut Runtime,win:&Window,verify:bool,shot:Option<&std::path::Path>)->R<()>{
        let (w,h)=win.size();
        match self{
            Self::Direct(gpu)=>{
                state.present(w,h,None)?;
                gpu.render(&state.data,&state.dynamic,&state.hud.verts,w as i32,h as i32)?;
                if let Some(path)=shot{crate::snapshot(path,w,h,&gpu.pixels()?)?;}
                unsafe{SDL_GL_SwapWindow(win.handle)}
            }
            Self::Readback{studio,image}=>{
                studio.draw(state,w,h,None)?;
                let frame=studio.take(w,h)?;
                if let Some(path)=shot{crate::snapshot(path,w,h,&frame.pixels)?;}
                unsafe{
                    if image.w!=w||image.h!=h{
                        let handle=SDL_CreateTexture(win.renderer,RGBA,1,w as i32,h as i32);
                        if handle.is_null(){return Err(last_error())}
                        *image=Texture{handle,w,h};
                    }
                    let pitch=(w*4)as i32;
                    if SDL_UpdateTexture(image.handle,null_mut(),frame.pixels.as_ptr(),pitch)!=0||
                       SDL_RenderCopyEx(win.renderer,image.handle,null_mut(),null_mut(),0.,null_mut(),2)!=0{
                        return Err(last_error())
                    }
                    if verify{
                        let mut actual=vec![0u8;frame.pixels.len()];
                        if SDL_RenderReadPixels(win.renderer,null_mut(),RGBA,actual.as_mut_ptr(),pitch)!=0{
                            return Err(last_error())
                        }
                        for (a,b) in actual.chunks_exact(w*4).zip(frame.pixels.chunks_exact(w*4).rev()){
                            if !a.chunks_exact(4).zip(b.chunks_exact(4)).all(|(l,r)|l[..3]==r[..3]){
                                return Err("SDL 显示缓冲区与 Vulkan 帧的 RGB 不一致".into())
                            }
                        }
                    }
                    SDL_RenderPresent(win.renderer);
                }
            }
        }
        Ok(())
    }
}
pub fn load_run(r:&Runtime,win:&Window,display:&mut Display)->R<usize>{
    win.title(&label(&r.project.scene));
    match display{
        Display::Direct(gpu)=>{let world=scenery(&r.project)?;gpu.upload(&world,&r.project.assets,&r.hud.chars)?;Ok(world.idx.len()/3)},
        Display::Readback{studio,..}=>studio.upload(r).map(|(_,triangles)|triangles),
    }
}

/// Headless installation probe. Does not open a real desktop, write saves or
/// fake any simulation flag. SDL_PushEvent goes through the same queue as play.
pub fn smoke(mut r:Runtime)->R<String>{
    let mut win=Window::new("Voyager self-test",480,270,false)?;
    let mut gpu=Display::new(&win,false)?;
    load_run(&r,&win,&mut gpu)?;
    let mut audio=Audio::open().ok_or_else(last_error)?;
    unsafe{SDL_PauseAudioDevice(audio.dev,1)}
    audio.fill(&mut r);
    let queued=unsafe{SDL_GetQueuedAudioSize(audio.dev)};
    if queued==0{return Err("SDL 音频队列为空".into())}
    let event=|kind:u32,code:u32|->R<()>{
        let mut e=Event::default();
        e.0[0]=kind;
        if kind==0x200{e.0[3]=code}else{e.0[4]=code}
        if unsafe{SDL_PushEvent(&mut e)}!=1{return Err(last_error())}
        Ok(())
    };
    let pump=|win:&mut Window|->R<(crate::Input,u32)>{
        if !win.pump(){return Err("SDL 提前退出".into())}
        Ok(crate::controls(win))
    };
    let initial=r.run.sim.pos;
    event(0x300,26)?; // W
    let (k,cmd)=pump(&mut win)?;
    if k.bits!=crate::UP||cmd!=0{return Err("移动键映射失败".into())}
    r.advance(0.1,k,cmd);
    if r.run.sim.tick!=6{return Err("移动事件未推进游戏".into())}
    let moved=initial.range(r.run.sim.pos);
    event(0x301,26)?;
    event(0x300,58)?;event(0x301,58)?; // F1 press and release in one poll
    let (k,cmd)=pump(&mut win)?;r.advance(0.1,k,cmd);
    if !r.paused||r.run.sim.tick!=6{return Err("暂停键映射失败".into())}
    event(0x300,19)?;event(0x301,19)?; // P
    let (k,cmd)=pump(&mut win)?;r.advance(0.1,k,cmd);
    if !r.replay||r.run.sim.tick!=6{return Err("自动演示启动失败".into())}
    event(0x300,4)?; // A takes over
    let (k,cmd)=pump(&mut win)?;r.advance(0.1,k,cmd);
    if r.replay||r.run.sim.tick!=12{return Err("接管输入失败".into())}
    event(0x200,13)?;
    if pump(&mut win)?.0.bits!=0||win.active{return Err("失去焦点时未清空按键".into())}
    event(0x200,12)?;pump(&mut win)?;
    if !win.active{return Err("恢复焦点失败".into())}
    gpu.draw(&mut r,&win,true,None)?;
    event(0x100,0)?;
    if win.pump(){return Err("退出事件未处理".into())}
    Ok(format!(r#"{{"ok":true,"backend":"SDL2 software presentation / Vulkan","size":[480,270],"rgb_matches":true,"queued_pcm_bytes":{queued},"movement_m":{moved:.4},"pause":true,"takeover":true,"focus_reset":true,"ticks":12}}"#))
}
