#![cfg_attr(windows,windows_subsystem="windows")]
#![allow(dead_code)]
mod geometry;
mod window_meter;
mod engine;
use engine::{book::{Book,MAX_BOOK},capture::Studio,pilot,progress,runtime::*,sim::*};
#[cfg(windows)]use engine::{audio_win::Audio,gl::Gpu,window::{self,Window}};
#[cfg(target_os="linux")]#[path="engine/window_linux.rs"]mod window;
#[cfg(target_os="linux")]#[path="engine/gl.rs"]mod gl;
#[cfg(target_os="linux")]use engine::{archive,geo,hud,shaders};
#[cfg(target_os="linux")]use window::{Audio,Display as Gpu,Window,load_run};
use std::{env,fs,io::{Read,Write},path::{Path,PathBuf},process::ExitCode,time::{Duration,Instant}};
type R<T>=Result<T,String>;
fn read(path:&Path,max:usize)->R<Vec<u8>>{
 let mut data=vec![];fs::File::open(path).map_err(|_|"无法打开游戏数据，请在解压后保留 game.sfp")?.take(max as u64+1).read_to_end(&mut data).map_err(|_|"无法读取游戏数据")?;
 if data.len()>max{return Err("数据过大".into())}Ok(data)
}
fn result_file(path:&Path,s:&str)->R<()>{
 fs::OpenOptions::new().create_new(true).write(true).open(path).and_then(|mut f|f.write_all(s.as_bytes())).map_err(|_|"验证结果路径无效或已存在".into())
}
fn verify(book:&Book)->R<String>{
 let mut studio=Studio::new()?;let mut chapters=vec![];
 for i in 0..book.len(){
  let mut r=Runtime::load(book,i)?;r.run.sim.validate(&r.project.scene).map_err(|e|e.message)?;
  let (v,t)=studio.upload(&r)?;let n=r.project.tape.len();
  let expected=pilot::replay(&r.project.scene,&r.project.tape);
  if n>0{r.play()}
  let mut marks=vec![];
  for tick in [0,n/3,n*2/3,n]{
   while (r.run.sim.tick as usize)<tick{
    let before=r.run.sim.tick;r.advance(1./60.,Input::default(),0);if before==r.run.sim.tick{return Err("自动试玩提前终止".into())}
   }
   studio.draw(&mut r,1280,720,None)?;let img=studio.take(1280,720)?;
   marks.push(format!(r#"{{"tick":{tick},"image":{}}}"#,img.report()));
   if n==0{break}
  }
  if n>0&&(r.run.sim.phase!=Phase::Won||pilot::digest(&r.run.sim)!=pilot::digest(&expected.sim)){return Err("回放终态不匹配".into())}
  let mut pcm=[0i16;4096];r.audio(&mut pcm);
  let peak=pcm.iter().map(|v|v.unsigned_abs()).max().unwrap_or(0);
  chapters.push(format!(r#"{{"chapter":{},"vertices":{v},"triangles":{t},"ticks":{n},"won":{},"digest":"{:08x}","synth_pcm_peak":{peak},"frames":[{}]}}"#,i+1,r.run.sim.phase==Phase::Won,pilot::digest(&r.run.sim),marks.join(",")));
 }
 let platform=if cfg!(windows){"Win64"}else{"Linux"};
 Ok(format!(r#"{{"ok":true,"player":"SpecForge {platform}","chapters":[{}]}}"#,chapters.join(",")))
}
fn controls(win:&Window)->(Input,u32){
 let mut bits=0;let mut cmd=0;
 for (k,v) in [(87,UP),(83,DOWN),(65,LEFT),(68,RIGHT),(32,JUMP),(81,DASH),(74,FIRE),(1,FIRE),(75,BLADE),(70,BURST),(69,USE),(16,SPRINT),(37,TURN_L),(39,TURN_R),(38,AIM_UP),(40,AIM_DOWN)]{
  if win.keys[k]||win.down[k]{bits|=v}
 }
 for (k,v) in [(27,PAUSE),(112,PAUSE),(80,PLAY),(82,RETRY),(84,RESET),(77,MUTE),(72,HIDE),(13,NEXT),(76,CONTINUE),(8,PREV)]{
  if win.down[k]{cmd|=v}
 }
 let axis=|x:f32|x.round().clamp(-32767.,32767.)as i16;
 (Input{bits,dx:axis(win.drag[0]*38.),dy:axis(win.drag[1]*32.-win.wheel*375.)},cmd)
}
fn save(r:&Runtime,path:&Path,book:&Book)->bool{
 let data=progress::encode(r,book);
 let mut opt=fs::OpenOptions::new();opt.write(true);
 if path.exists(){
  if fs::symlink_metadata(path).map_or(true,|m|!m.is_file()||m.is_symlink()){return false}
  let Ok(old)=read(path,progress::MAX_SAVE)else{return false};
  if old.len()<28||!old.starts_with(b"SFS4")||old[4..8]!=book.fingerprint.to_le_bytes()||old[20..24]!=book.content_id.to_le_bytes(){return false}
  opt.truncate(true);
 }else{opt.create_new(true);}
 opt.open(path).and_then(|mut f|f.write_all(&data)).is_ok()
}
#[cfg(windows)]
fn load_run(r:&Runtime,win:&Window,gpu:&mut Gpu)->R<usize>{
 win.title(&label(&r.project.scene));let world=scenery(&r.project)?;gpu.upload(&world,&r.project.assets,&r.hud.chars)?;Ok(world.idx.len()/3)
}
fn snapshot(path:&Path,w:usize,h:usize,pixels:&[u8])->R<()>{
 if pixels.len()!=4*w*h{return Err("窗口读回长度异常".into())}
 fs::File::create_new(path).and_then(|mut f|f.write_all(&engine::capture::png(w,h,pixels))).map_err(|e|e.to_string())
}
fn play(book:&Book,dir:&Path,first:usize,auto:bool,csv:Option<&Path>,shots:Option<&Path>,exact_1080p:bool,actions:Option<&Path>,auto_exit:Option<Duration>)->R<()>{
 let mut evidence=actions.map(fs::File::create_new).transpose().map_err(|e|e.to_string())?;
 let mut epoch=0u32;
 let mut seen=std::collections::BTreeSet::new();
 if let Some(f)=&mut evidence{writeln!(f,"content_id,focus_epoch,tick,action,input,response").map_err(|e|e.to_string())?;}
 let mut captured=0;
 let mut state=Runtime::load(book,first)?;
 let title=label(&state.project.scene);
 let mut win=if exact_1080p{
  #[cfg(windows)]{Window::exact_1080p(&title)?}
  #[cfg(target_os="linux")]{Window::new(&title,1920,1080,true)?}
 }else{Window::new(&title,1440,810,true)?};
 if exact_1080p&&win.size()!=(1920,1080){return Err("窗口客户区未达到 1920×1080".into())}
 let mut gpu=Gpu::new(&win,false)?;
 let mut triangles=load_run(&state,&win,&mut gpu)?;
 #[cfg(windows)] let device=&gpu.desc;
 #[cfg(target_os="linux")] let device=match &gpu{Gpu::Direct(g)=>&g.desc,Gpu::Readback{studio,..}=>studio.device_desc()};
 let mut meter=csv.map(|path|window_meter::Meter::open(path,book.content_id,device)).transpose().map_err(|e|e.to_string())?;
 let mut sound=Audio::open();let save_file=dir.join(format!("Progress-{:08x}-{:08x}.sfs",book.fingerprint,book.content_id));
 let legacy=dir.join(format!("Progress-{:08x}.sfs",book.fingerprint));
 if auto{state.play()}else if save_file.is_file()||legacy.is_file(){state.run.sim.say("L   读取存档",220);}
 let mut last=Instant::now();let mut focused=false;let session_start=Instant::now();
 while win.pump(){
  let active=win.active&&!win.minimized;
  if !active||win.lost_focus{
   if focused{
    state.advance(0.,Input::default(),BLUR);
    if let Some(f)=&mut evidence{
     writeln!(f,"{:08x},{epoch},{},blur,0,0",book.content_id,state.run.sim.tick).map_err(|e|e.to_string())?;
     epoch+=1;seen.clear();
    }
   }
   if let Some(m)=&mut meter{m.reset()}
   focused=false;std::thread::sleep(Duration::from_millis(40));last=Instant::now();continue
  }
  let now=Instant::now();let dt=(now-last).as_secs_f64();last=now;focused=true;
  let (input,cmd)=controls(&win);
  if cmd&CONTINUE!=0{
   let restored=read(if save_file.exists(){&save_file}else{&legacy},progress::MAX_SAVE).and_then(|d|progress::decode(book,&d).map_err(str::to_owned));
   match restored{Ok(mut r)=>{r.mixer.muted=state.mixer.muted;state=r;triangles=load_run(&state,&win,&mut gpu)?;if let Some(m)=&mut meter{m.reset()}last=Instant::now();},Err(_)=>state.run.sim.say("没有可读取的存档",140)}
  }else if let Some(f)=&mut evidence{
   let mut result=Ok(());
   state.advance_observed(dt,input,cmd,|tick,kind,raw,delta|{
    if !auto&&result.is_ok()&&seen.insert(kind.to_owned()){
     result=writeln!(f,"{:08x},{epoch},{tick},{kind},{raw},{delta:.8}",book.content_id);
    }
   });
   result.map_err(|e|e.to_string())?;
  }else{state.advance(dt,input,cmd);}
  if let Some(i)=state.switch.take(){state=state.switch_to(book,i)?;triangles=load_run(&state,&win,&mut gpu)?;if let Some(m)=&mut meter{m.reset()}last=Instant::now();}
  if state.save_pending{state.save_pending=false;if !save(&state,&save_file,book){state.run.sim.say("无法写入本地进度",130);}}
  if let Some(sound)=sound.as_mut(){sound.fill(&mut state)}
  // Capture the application's back buffer only, before swap. Exclude readback
  // and PNG I/O from swap intervals. The second image requires simulation input.
  let tick=state.run.sim.tick;
  let shot=shots.filter(|_|captured==0||captured==1&&tick>=60)
    .map(|dir|dir.join(format!("window-{:08x}-{captured}-tick{tick}.png",book.content_id)));
  #[cfg(windows)]{
   let(w,h)=win.size();let(w,h)=(w.min(8192),h.min(8192));state.present(w,h,None)?;
   gpu.render(&state.data,&state.dynamic,&state.hud.verts,w as i32,h as i32)?;
   if let Some(path)=&shot{snapshot(path,w,h,&gpu.pixels()?)?;}
   win.swap();
  }
  #[cfg(target_os="linux")]gpu.draw(&mut state,&win,false,shot.as_deref())?;
  if shot.is_some(){captured+=1;if let Some(m)=&mut meter{m.reset()}}
  if let Some(m)=&mut meter{
   if state.paused||state.run.sim.phase!=Phase::Playing{m.reset()}
   else if let Some(stats)=m.swap(Instant::now(),win.size(),triangles,state.dynamic.idx.len()/3,state.run.sim.tick).map_err(|e|e.to_string())?{
    win.title(&format!("{}  |  {:08x}  |  {stats}",label(&state.project.scene),book.content_id));
   }
  }
  if state.paused||state.run.sim.phase!=Phase::Playing{std::thread::sleep(Duration::from_millis(20))}
  else if let Some(delay)=Duration::from_micros(6944).checked_sub(now.elapsed()){std::thread::sleep(delay)}
  if auto_exit.is_some_and(|limit|session_start.elapsed()>=limit){break}
 }
 Ok(())
}
fn run(args:&[String])->R<()>{
 #[cfg(target_os="linux")]{
  engine::driver_linux::configure();
  if args.iter().any(|s|s=="--smoke"){
   env::set_var("SDL_VIDEODRIVER","dummy");env::set_var("SDL_AUDIODRIVER","dummy");
  }
 }
 if args==["--version"]{println!("Voyager 0.3.0 | specforge_abi_3_8");return Ok(())}
 let exe=env::current_exe().map_err(|_|"无法定位播放器")?;let dir=exe.parent().ok_or("无法定位游戏目录")?;
 let path=args.windows(2).find(|a|a[0]=="--game").map(|a|PathBuf::from(&a[1])).unwrap_or_else(||dir.join("game.sfp"));
 let book=Book::open(read(&path,MAX_BOOK)?)?;
 if let Some(a)=args.windows(2).find(|a|a[0]=="--verify"){let report=verify(&book)?;return result_file(Path::new(&a[1]),&report)}
 let i=args.windows(2).find(|a|a[0]=="--chapter").map(|a|a[1].parse::<usize>().unwrap_or(0)).unwrap_or(1);
 if i==0||i>book.len(){return Err("章节不存在".into())}
 #[cfg(target_os="linux")]if args.iter().any(|s|s=="--smoke"){
  let report=window::smoke(Runtime::load(&book,i-1)?)?;println!("{report}");return Ok(())
 }
 let csv=args.iter().position(|v|v=="--window-csv").map(|j|args.get(j+1).map(Path::new).ok_or("缺少窗口 CSV 路径")).transpose()?;
 let shots=args.iter().position(|v|v=="--window-shots").map(|j|args.get(j+1).map(Path::new).filter(|p|p.is_dir()).ok_or("需要已有窗口截图目录")).transpose()?;
 let actions=args.iter().position(|v|v=="--input-evidence").map(|j|args.get(j+1).map(Path::new).ok_or("缺少操作 CSV 路径")).transpose()?;
 let auto_exit=args.iter().position(|v|v=="--auto-exit-ms").and_then(|j|args.get(j+1)).and_then(|v|v.parse::<u64>().ok()).map(Duration::from_millis);
 play(&book,dir,i-1,args.iter().any(|v|v=="--autoplay"),csv,shots,args.iter().any(|v|v=="--window-1080p"),actions,auto_exit)
}
fn main()->ExitCode{let args=env::args().skip(1).collect::<Vec<_>>();match run(&args){
 Ok(())=>ExitCode::SUCCESS,Err(e)=>{if let Some(a)=args.windows(2).find(|a|a[0]=="--verify"){let _=result_file(Path::new(&a[1]),r#"{"ok":false,"code":"E_PLAYER_VERIFY"}"#);}else{window::error(&e)}ExitCode::from(2)}
}}
