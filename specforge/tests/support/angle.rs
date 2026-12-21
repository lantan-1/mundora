//! Optional Linux GLES regression. Compile the five shader pairs embedded in
//! play.html and render them with ANGLE and the shared game data. No browser DOM.
#![allow(dead_code)]
#[path="../../src/engine/mod.rs"] mod engine;
#[path="../../src/geometry.rs"] mod geometry;
#[path="../../src/json.rs"] mod json;
#[path="../../src/engine/gl.rs"] mod gl;
#[path="../../src/engine/atlas_linux.rs"] mod font;
use engine::{archive,geo,hud,shaders,book::Book,runtime::{Runtime,scenery},capture};
use std::{env,fs,path::Path,io::Write};

mod window{
    pub use super::font::atlas;
    use std::{ffi::{c_void,CStr},ptr::null_mut};
    pub type H=*mut c_void;
    #[link(name="EGL")]
    extern "C" {
        fn eglGetProcAddress(name:*const u8)->H;
        fn eglGetError()->i32;
        fn eglInitialize(display:H,major:*mut i32,minor:*mut i32)->u32;
        fn eglChooseConfig(display:H,attrs:*const i32,cfg:*mut H,limit:i32,n:*mut i32)->u32;
        fn eglCreateContext(display:H,cfg:H,shared:H,attrs:*const i32)->H;
        fn eglCreatePbufferSurface(display:H,cfg:H,attrs:*const i32)->H;
        fn eglMakeCurrent(display:H,draw:H,read:H,context:H)->u32;
        fn eglDestroyContext(display:H,context:H)->u32;
        fn eglDestroySurface(display:H,surface:H)->u32;
        fn eglTerminate(display:H)->u32;
    }
    pub unsafe fn proc_address(name:&[u8])->Result<H,String>{
        let proc=eglGetProcAddress(name.as_ptr());
        if proc.is_null(){return Err(format!("Missing {}",String::from_utf8_lossy(name)))}
        Ok(proc)
    }
    pub struct Window{d:H,s:H,c:H}
    impl Window{
        pub fn new()->Result<Self,String>{unsafe{
            let error=||format!("EGL {:#x}",eglGetError());
            let platform:unsafe extern "C" fn(u32,H,*const i32)->H=
                std::mem::transmute(proc_address(b"eglGetPlatformDisplayEXT\0")?);
            // ANGLE_PLATFORM, type Vulkan, device SwiftShader. Test-only software target.
            let d=platform(0x3202,null_mut(),[0x3203,0x3450,0x3209,0x3487,0x3038].as_ptr());
            if d.is_null()||eglInitialize(d,null_mut(),null_mut())==0{return Err(error())}
            let mut this=Self{d,s:null_mut(),c:null_mut()};
            let attrs=[0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3038];
            let mut count=0;let mut cfg=null_mut();
            if eglChooseConfig(d,attrs.as_ptr(),&mut cfg,1,&mut count)==0||count!=1{return Err(error())}
            this.c=eglCreateContext(d,cfg,null_mut(),[0x3098,3,0x3038].as_ptr());
            this.s=eglCreatePbufferSurface(d,cfg,[0x3057,8,0x3056,8,0x3038].as_ptr());
            if this.c.is_null()||this.s.is_null()||eglMakeCurrent(d,this.s,this.s,this.c)==0{return Err(error())}
            Ok(this)
        }}
        pub fn desc(&self)->String{unsafe{
            let info:unsafe extern "C" fn(u32)->*const i8=std::mem::transmute(proc_address(b"glGetString\0").unwrap());
            [0x1f01,0x1f02].map(|k|CStr::from_ptr(info(k)).to_string_lossy().into_owned()).join(" | ")
        }}
    }
    impl Drop for Window{
        fn drop(&mut self){unsafe{
            eglMakeCurrent(self.d,null_mut(),null_mut(),null_mut());
            if !self.s.is_null(){eglDestroySurface(self.d,self.s);}
            if !self.c.is_null(){eglDestroyContext(self.d,self.c);}
            eglTerminate(self.d);
        }}
    }
}

fn main()->Result<(),Box<dyn std::error::Error>>{
    let args:Vec<_>=env::args().collect();
    if args.len()!=3 {return Err("Usage: angle GAME_DIRECTORY OUTPUT.png".into())}
    let folder=Path::new(&args[1]);
    let html=fs::read_to_string(folder.join("play.html"))?;
    let src=html.split_once("const SHADERS=").ok_or("missing shader data")?.1.split_once(",GAME=").ok_or("missing game")?.0;
    let arr=json::parse(src.as_bytes())?;
    let mut pairs=Vec::new();
    for q in arr.list()?{pairs.push((q.at(0)?.text()?.to_owned(),q.at(1)?.text()?.to_owned()));}
    let pairs:[(String,String);5]=pairs.try_into().map_err(|_|"expected 5 shader pairs")?;
    if pairs!=shaders::make(true){return Err("embedded shaders differ from this build".into())}
    let book=Book::open(fs::read(folder.join("game.sfp"))?)?;
    let mut r=Runtime::load(&book,0)?;
    let world=scenery(&r.project)?;
    let win=window::Window::new()?;
    let mut gpu=gl::Gpu::with_shaders(&win,true,&pairs)?;
    gpu.upload(&world,&r.project.assets,&r.hud.chars)?;
    let (w,h)=(800,450);
    r.present(w,h,None)?;
    gpu.render(&r.data,&r.dynamic,&r.hud.verts,w as i32,h as i32)?;
    let pixels=gpu.pixels()?;
    if pixels.len()!=w*h*4||pixels.chunks_exact(4).take(w*h).all(|v|v==&pixels[..4]){
        return Err("empty frame".into())
    }
    fs::OpenOptions::new().create_new(true).write(true).open(&args[2])?.write_all(&capture::png(w,h,&pixels))?;
    println!("{} | 5 linked shader programs | {}x{} | {:08x}",gpu.desc,w,h,archive::crc32(&pixels));
    Ok(())
}
