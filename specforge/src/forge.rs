//! Spec 2 non-interactive compiler and reproducible GPU rendering commands.
use crate::{build3d::base64,bundle_import,diagnostic,engine::{archive::{self,Assets},book::{self,Book},capture::Studio,frame::Camera,math::*,pilot,runtime::{self,Runtime},shaders,sim::*,spec::{self,Scene}},io,quote,Result};
use std::{env,fs,io::{Read,Write},path::{Path,PathBuf}};
#[path="record.rs"] mod recording;
pub use recording::record;
#[path="occlusion.rs"] mod cinematic;
pub use cinematic::command as occlusion;
pub const HELP:&str=r#"Headless 3D workflow
  specforge doctor [--render] [--ue UE_ROOT]
  specforge prompt
  specforge schema [1|2]
  specforge init NEW.game [minimal|windward|ember|frost|tidefall]
  specforge check SPEC [--assets [ROOTS] [--strict]]
  specforge cook SPEC NEW.sfp [ROOTS] [--strict]
  specforge build SPEC NEW_DIRECTORY [ROOTS] [--strict] [--native] [--size WIDTHxHEIGHT] [--occlusion TARGET_PART [--shot SHOT_ID]]
  specforge verify GAME.sfp [--strict]
  specforge render GAME.sfp NEW.png [CHAPTER [TICK [EYE_X EYE_Y EYE_Z TARGET_X TARGET_Y TARGET_Z FOV]]] [--clean] [--overlay] [--light-study legacy|contact|full] [--material-study rough-low|rough-high|metal-low|metal-high] [--no-local-lights] [--frames N] [--csv FILE] [--size WIDTHxHEIGHT]
  specforge occlusion GAME.sfp CHAPTER TARGET_PART [FROM TO STEP] [--shot SHOT_ID] [--size WIDTHxHEIGHT]
  specforge record GAME.sfp NEW_DIRECTORY [CHAPTER] [--from TICK] [--to TICK] [--hold TICKS] [--fps 1..60] [--size WIDTHxHEIGHT] [--clean] [--mp4] [--resume]
  specforge agent GAME.sfp [CHAPTER]

SPEC is a spec 2 .game, journey 1 manifest, or - for UTF-8 stdin.
ROOTS is [UE_ROOT] [--project PROJECT_ROOT] [--reuse SINGLE_CHAPTER.sfp].
Reuse explicitly selects matching editor assets from a previous archive.
--strict requires a winning input replay in every chapter. check --assets writes no files.
Chapters start at 1 and ticks at 0. Sizes range from 320x180 to 4096x4096.
Linux build --native adds the SDL2 player alongside play.html. Windows includes it by default.
Use record --resume from the first run. Repeat the same command after interruption.
Outputs must be new paths. JSON results go to stdout and diagnostics to stderr.

Local assets and UE 5.9 editor packages
  specforge model MODEL.obj|MODEL.glb
  specforge probe PACKAGE
  specforge catalog PACKAGE [--properties]
  specforge mesh MODEL.uasset UE_ROOT
  specforge skeleton MODEL.uasset
  specforge texture IMAGE.uasset UE_ROOT
  specforge material MATERIAL.uasset
  specforge map-info MAP.umap [UE_ROOT] [--project PROJECT_ROOT]
  specforge import-map MAP.umap NEW.game UE_ROOT [--project PROJECT_ROOT] [--reuse SINGLE_CHAPTER.sfp] [--strict]
  import-map --strict rejects skipped objects and unresolved material overrides.

Legacy spec 1
  specforge make FILE.game [NEW_DIRECTORY]
  specforge make3d FILE.game NEW_DIRECTORY UE_ROOT
  specforge ue FILE.game NEW_DIRECTORY [UE_ROOT]"#;
pub fn diag(e:spec::Error)->String{diagnostic(e.code,e.line,&e.message,&e.fix)}
fn asset_error(e:&str)->String{diagnostic("E_ARCHIVE",0,e,"检查资源预算、包版本与完整性，重新执行 build")}
fn graphics(m:impl AsRef<str>)->String{diagnostic("E_GPU",0,m.as_ref(),"Linux 需 Vulkan 及图形版编译器，Windows 需 OpenGL 3.3。用 cook 可只生成数据包")}
pub fn invalid(m:&str)->String{diagnostic("E_USAGE",0,m,"运行 specforge --help 查看命令，章节从 1 开始，模拟帧从 0 开始")}
pub fn fresh(path:&Path)->Result<()>{
 if path.try_exists().map_err(io)?{return Err(diagnostic("E_EXISTS",0,"目标路径已存在，未覆盖","请指定新的文件或目录"))}Ok(())
}
pub fn write(path:&Path,data:&[u8])->Result<()>{
 fresh(path)?;if let Some(parent)=path.parent(){fs::create_dir_all(parent).map_err(io)?;}
 let mut f=fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(io)?;f.write_all(data).map_err(io)
}
pub fn read_text(name:&str)->Result<String>{
 let input:Box<dyn Read>=if name=="-"{Box::new(std::io::stdin())}else{Box::new(fs::File::open(name).map_err(io)?)};
 let mut data=Vec::new();input.take(262145).read_to_end(&mut data).map_err(io)?;
 if data.len()>262144{return Err(diagnostic("E_SIZE",0,"规格超过 256 KiB","将大型项目拆分为多个章节"))}
 String::from_utf8(data).map_err(|_|diagnostic("E_ENCODING",0,"规格编码错误","请保存为 UTF-8"))
}
pub fn header(src:&str)->&str{src.trim_start_matches('\u{feff}').lines().map(str::trim).find(|s|!s.is_empty()&&!s.starts_with('#')).unwrap_or("")}
fn sources(name:&str,src:String)->Result<Vec<(PathBuf,String)>>{
 let dir=Path::new(name).parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or(Path::new("."));
 if header(&src)!="journey 1"{return Ok(vec![(dir.to_owned(),src)])}
 let root=dir.canonicalize().map_err(io)?;let mut levels=vec![];
 for (n,row)in src.trim_start_matches('\u{feff}').lines().enumerate().filter(|(_,s)|!s.trim().is_empty()&&!s.trim().starts_with('#')).skip(1){
  let err=||diagnostic("E_CHAPTER",n+1,"章节路径无效、越界或过多","使用 chapter 相对路径.game，每行一个章节，最多 24 章");
  let Some(p)=row.trim().strip_prefix("chapter ").map(str::trim)else{return Err(err())};
  if !spec::safe_path(p)||levels.len()>=book::MAX_CHAPTERS{return Err(err())}
  let path=root.join(p).canonicalize().map_err(|_|err())?;if !path.starts_with(&root)||!path.is_file(){return Err(err())}
  let text=read_text(path.to_str().ok_or_else(err)?)?;
  levels.push((path.parent().ok_or_else(err)?.to_owned(),text));
 }
 if levels.is_empty(){return Err(diagnostic("E_CHAPTER",0,"旅程没有章节","添加 chapter level.game"))}Ok(levels)
}
fn annotated(mut e:String,i:usize)->String{
 if e.starts_with('{'){e.insert_str(1,&format!(r#""chapter":{},"#,i+1));}e
}
fn verified(scene:&Scene,run:&Run,n:usize)->String{
 let b=&run.sim;
 format!(r#""title":{},"chapter_name":{},"pieces":{},"entities":{},"rules":{},"models":{},"textures":{},"fixed_hz":60,"route_present":{},"verified_win":{},"ticks":{},"seconds":{:.3},"health":{:.1},"score":{},"events":{},"digest":"{:08x}""#,
 quote(&scene.title),quote(&scene.chapter),scene.pieces.len(),scene.items.len(),scene.rules.len(),scene.assets.len(),scene.textures.len(),n>0,n>0&&b.phase==Phase::Won,n,b.time(),b.hp,b.score,b.log.len(),pilot::digest(b))
}
pub fn check(name:&str,src:String)->Result<String>{
 let mut levels=vec![];let mut all=true;
 for(i,(_,text))in sources(name,src)?.into_iter().enumerate(){
  let s=Scene::parse(&text).map_err(|e|annotated(diag(e),i))?;
  let(r,t)=pilot::verify(&s).map_err(|e|annotated(diag(e),i))?;
  all&=!t.is_empty();levels.push(format!("{{{}}}",verified(&s,&r,t.len())));
 }
 Ok(format!(r#"{{"ok":true,"stage":"validate_and_simulate","asset_files_checked":false,"verified_win":{all},"chapters":[{}]}}"#,levels.join(",")))
}
pub fn book_file(name:&str)->Result<Book>{
 let mut bytes=vec![];fs::File::open(name).map_err(io)?.take(book::MAX_BOOK as u64+1).read_to_end(&mut bytes).map_err(io)?;
 Book::open(bytes).map_err(asset_error)
}
pub fn event(e:&Event)->String{format!(r#"{{"tick":{},"event":{},"target":{}}}"#,e.tick,quote(e.name),quote(&e.target))}
fn log(chapter:usize,sim:&Sim,tape:&[Input])->(String,String){
 let mut events=String::new();let mut keys=String::new();
 for e in &sim.log{events.push_str(&format!(r#"{{"chapter":{chapter},"data":{}}}"#,event(e)));events.push('\n');}
 let mut i=0;
 while i<tape.len(){let k=tape[i];let mut j=i+1;while j<tape.len()&&tape[j]==k{j+=1}
  keys.push_str(&format!(r#"{{"chapter":{chapter},"first_tick":{},"frames":{},"buttons":{},"dx":{},"dy":{}}}"#,i+1,j-i,k.bits,k.dx,k.dy));keys.push('\n');i=j;
 }
 (events,keys)
}
fn webpage(bytes:&[u8],wasm:&[u8])->String{
 let shaders=shaders::make(true).iter().map(|(v,f)|format!("[{},{}]",quote(v),quote(f))).collect::<Vec<_>>().join(",");
 include_str!("../art/expedition.html").replace("@@SHADERS@@",&format!("[{shaders}]")).replace("@@GAME@@",&base64(bytes)).replace("@@MODULE@@",&base64(wasm))
}
fn import_report(s:&Scene,a:&Assets,roots:&Roots)->String{
 let origin=|path:&str,texture:bool|{
  match &roots.reuse{
   Some(r) if (if texture{r.texture(path).is_some()}else{r.mesh(path).is_some()})=>
    format!(r#""source":"packed_asset","source_content_id":"{:08x}","source_revision_checked":false"#,r.content_id),
   _=>r#""source":"file""#.to_owned()
  }
 };
 let models=s.assets.iter().zip(&a.meshes).map(|(m,mesh)|format!(r#"{{"id":{},"positions":{},"triangles":{},"used_slots":{:?},{}}}"#,quote(&m.id),mesh.points.len(),mesh.triangles.len(),mesh.used_slots(),origin(&m.path,false))).collect::<Vec<_>>();
 let textures=s.textures.iter().zip(&a.textures).map(|(t,rgba)|format!(r#"{{"id":{},"rgba_crc32":"{:08x}",{}}}"#,quote(&t.id),archive::crc32(rgba),origin(&t.path,true))).collect::<Vec<_>>();
 format!(r#""imported_meshes":[{}],"imported_textures":[{}]"#,models.join(","),textures.join(","))
}
pub struct Roots<'a>{pub engine:Option<&'a Path>,pub project:Option<&'a Path>,pub strict:bool,pub reuse:Option<crate::reuse::Reuse>}
pub fn roots(args:&[String])->Result<Roots<'_>>{
 let mut engine=None;let mut project=None;let mut strict=false;let mut reuse=None;
 let mut it=args.iter();while let Some(s)=it.next(){
  match s.as_str(){
   "--project" if project.is_none()=>project=Some(Path::new(it.next().ok_or_else(||invalid("--project 后需要项目根目录"))?)),
   "--strict" if !strict=>strict=true,
   "--reuse" if reuse.is_none()=>reuse=Some(crate::reuse::Reuse::open(it.next().ok_or_else(||invalid("--reuse 后需要单章 .sfp 文件"))?)?),
   v if !v.starts_with('-')&&engine.is_none()=>engine=Some(Path::new(s)),
   _=>return Err(invalid("输出路径之后仅接受 UE 根目录、--project 项目根目录、--reuse 来源.sfp 与 --strict"))
  }
 }
 Ok(Roots{engine,project,strict,reuse})
}
struct Players{native:Option<Vec<u8>>,wasm:Vec<u8>}
impl Players{
 fn read(native_requested:bool)->Result<Self>{
  let bin=env::current_exe().map_err(io)?;let dir=bin.parent().ok_or_else(||invalid("无法定位编译器"))?;
  let required=|name:&str|fs::read(dir.join(name)).map_err(|_|diagnostic("E_RUNTIME",0,&format!("编译器旁缺少 {name}"),"使用完整工具包，或在 Linux 执行 build.sh，在 Windows 执行 build.ps1"));
  let wasm=required("voyager.wasm")?;
  let tag=b"specforge_abi_3_8";
  if !wasm.starts_with(b"\0asm\x01\0\0\0")||!wasm.windows(tag.len()).any(|x|x==tag){
   return Err(diagnostic("E_RUNTIME",0,"网页运行时版本不匹配","用同一版源码重建编译器和 voyager.wasm"))
  }
  let native=if cfg!(windows)||native_requested{
   let name=if cfg!(windows){"Voyager.exe"}else{"Voyager"};
   let player=required(name)?;
   let header=if cfg!(windows){player.starts_with(b"MZ")}else{player.starts_with(b"\x7fELF\x02\x01")};
   if !header||!player.windows(tag.len()).any(|v|v==tag){
    return Err(diagnostic("E_RUNTIME",0,"原生播放器版本或平台不匹配","用同一版源码重建编译器和原生播放器"))
   }
   Some(player)
  }else{None};
  Ok(Self{native,wasm})
 }
}
struct Stage{path:PathBuf,published:bool}
impl Stage{
 fn new(target:&Path)->Result<Self>{
  let parent=target.parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or(Path::new("."));
  let name=target.file_name().ok_or_else(||invalid("请指定新目录"))?;
  fs::create_dir_all(parent).map_err(io)?;
  // PIDs may be reused after a VM replacement. Leave every older stage intact.
  for attempt in 0..256{
   let path=parent.join(format!(".{}.{}.{attempt}.partial",name.to_string_lossy(),std::process::id()));
   match fs::create_dir(&path){
    Ok(())=>return Ok(Self{path,published:false}),
    Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>continue,
    Err(e)=>return Err(io(e)),
   }
  }
  Err(diagnostic("E_EXISTS",0,"暂存目录已被占用","请使用新的输出路径"))
 }
 fn publish(mut self,target:&Path)->Result<()>{
  fresh(target)?;
  fs::rename(&self.path,target).map_err(io)?;
  self.published=true;Ok(())
 }
}
impl Drop for Stage{
 fn drop(&mut self){
  if !self.published{let _=fs::remove_dir_all(&self.path);}
 }
}
fn take_value(args: &mut Vec<String>, key: &str) -> Result<Option<String>> {
    let Some(i) = args.iter().position(|a| a == key) else { return Ok(None) };
    if args[i+1..].iter().any(|a| a == key) {
        return Err(invalid(&format!("重复参数 {key}")));
    }
    let value = args.get(i+1).filter(|v| !v.is_empty() && !v.starts_with('-'))
        .ok_or_else(||invalid(&format!("{key} 后需要参数值")))?.clone();
    args.drain(i..=i+1);
    Ok(Some(value))
}

fn dimensions(value:Option<&String>)->Result<(usize,usize)>{
 let fail=||invalid("使用 --size WIDTHxHEIGHT，范围 320x180 到 4096x4096");
 let (x,y)=value.and_then(|s|s.split_once('x')).ok_or_else(fail)?;
 let w=x.parse().map_err(|_|fail())?;let h=y.parse().map_err(|_|fail())?;
 if !(320..=4096).contains(&w)||!(180..=4096).contains(&h){return Err(fail())}
 Ok((w,h))
}
pub fn build(args:&[String])->Result<String>{
 let full=args[0]=="build";let checking=args[0]=="check";
 let mut options=args[3..].to_vec();
 let occlusion_target=take_value(&mut options,"--occlusion")?;
 let shot=take_value(&mut options,"--shot")?;
 if shot.is_some()&&occlusion_target.is_none(){return Err(invalid("--shot 需要同时使用 --occlusion"))}
 if occlusion_target.is_some()&&!full{return Err(invalid("--occlusion 只用于 build"))}
 let native_requested=if let Some(i)=options.iter().position(|a|a=="--native"){
  if !full{return Err(invalid("--native 只用于 build"))}
  options.remove(i);true
 }else{false};
 let (w,h)=if full&&options.iter().any(|a|a=="--size"){
  let idx=options.iter().position(|a|a=="--size").unwrap();
  let size=dimensions(options.get(idx+1))?;options.drain(idx..idx+2);size
 }else{(1600,900)};
 let roots=roots(&options)?;
 if occlusion_target.is_some()&&!roots.strict{return Err(invalid("--occlusion 需要同时使用 --strict"))}
 let target=Path::new(&args[2]);if !checking{fresh(target)?;}
 let mut blocks=vec![];let mut claimed=vec![];let mut total=0;
 for(i,(dir,src))in sources(&args[1],read_text(&args[1])?)?.into_iter().enumerate(){
  let s=Scene::parse(&src).map_err(|e|annotated(diag(e),i))?;
  let (r,t)=pilot::verify(&s).map_err(|e|annotated(diag(e),i))?;
  if roots.strict&&t.is_empty(){return Err(annotated(diagnostic("E_ROUTE_REQUIRED",0,"严格构建需要验收路线","加入 route 并验证目标顺序"),i))}
  let a=bundle_import::load(&s,&dir,&roots).map_err(|e|annotated(diag(e),i))?;
  let block=archive::encode(&src,&a,&t).map_err(asset_error)?;total+=block.len();if total>book::MAX_BOOK{return Err(asset_error("游戏总尺寸超过 160 MiB"))}
  claimed.push(pilot::digest(&r.sim));blocks.push(block);
 }
 let bytes=book::pack(&blocks).map_err(asset_error)?;drop(blocks);
 let book=Book::open(bytes.clone()).map_err(asset_error)?;
 let occlusion_scans=if let Some(id)=occlusion_target.as_deref(){
  cinematic::strict(&book,id,shot.as_deref(),(w,h))?
 }else{vec![]};
 let mut summaries=vec![];let mut events=String::new();let mut inputs=String::new();let mut all=true;
 let players=full.then(||Players::read(native_requested)).transpose()?;
 let mut studio=if full{Some(Studio::new().map_err(graphics)?)}else{None};
 let stage=if full{Some(Stage::new(target)?)}else{None};
 let folder=stage.as_ref().map(|s|s.path.as_path()).unwrap_or_else(||Path::new("."));
 for(i,&expected)in claimed.iter().enumerate(){
  let mut r=Runtime::load(&book,i).map_err(asset_error)?;let chapter=i+1;
  let p=&r.project;let n=p.tape.len();let run=pilot::replay(&p.scene,&p.tape);
  if pilot::digest(&run.sim)!=expected||n>0&&run.sim.phase!=Phase::Won{return Err(asset_error("打包后回放与源规格不一致"))}
  all&=n>0;let mut stats=verified(&p.scene,&run,n);stats.push(',');stats.push_str(&import_report(&p.scene,&p.assets,&roots));
  if let Some(studio)=studio.as_mut(){
   let(ev,keys)=log(chapter,&run.sim,&p.tape);events.push_str(&ev);inputs.push_str(&keys);
   let(v,t)=studio.upload(&r).map_err(graphics)?;
   studio.draw(&mut r,w,h,None).map_err(graphics)?;let img=studio.take(w,h).map_err(graphics)?;
   let name=if i==0{"preview.png".to_string()}else{format!("chapter-{chapter:02}.png")};
   write(&folder.join(&name),&img.png())?;
   stats.push_str(&format!(r#","vertices":{v},"static_triangles":{t},"dynamic_triangles":{},"preview":{},"image":{}"#,r.dynamic.idx.len()/3,quote(&name),img.report()));
  }else{runtime::scenery(&r.project).map_err(asset_error)?;r.present(1280,720,None).map_err(asset_error)?;}
  summaries.push(format!("{{{stats}}}"));
 }
 let occlusion_json=if occlusion_scans.is_empty(){String::new()}else{format!(r#","occlusion":[{}]"#,occlusion_scans.join(","))};
 let body=format!(r#""format":"SpecForge 0.3.0","ue_packaged":false,"verified_win":{all},"archive_bytes":{},"content_crc32":"{:08x}","content_id":"{:08x}","chapters":[{}]{}"#,bytes.len(),book.fingerprint,book.content_id,summaries.join(","),occlusion_json);
 if checking{return Ok(format!(r#"{{"ok":true,"stage":"check_assets","asset_files_checked":true,"wrote_files":false,{body}}}"#))}
 if !full{write(target,&bytes)?;return Ok(format!(r#"{{"ok":true,"stage":"cook",{body}}}"#))}
 let Players{native,wasm}=players.unwrap();
 let targets=if let Some(player)=native{
  if cfg!(windows){
   write(&folder.join("Voyager.exe"),&player)?;
   r#""targets":["windows-x64","webgl2-wasm"],"native":"Voyager.exe""#
  }else{
   let launcher=folder.join("Voyager");
   write(&launcher,&player)?;
   #[cfg(unix)]{
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&launcher,fs::Permissions::from_mode(0o755)).map_err(io)?;
   }
   write(&folder.join("THIRD-PARTY.txt"),include_bytes!("../linux/THIRD-PARTY.txt"))?;
   r#""targets":["linux-x64","webgl2-wasm"],"native":"Voyager""#
  }
 }else{r#""targets":["webgl2-wasm"],"native":null"#};
 write(&folder.join("game.sfp"),&bytes)?;
 write(&folder.join("play.html"),webpage(&bytes,&wasm).as_bytes())?;
 write(&folder.join("events.jsonl"),events.as_bytes())?;write(&folder.join("inputs.jsonl"),inputs.as_bytes())?;
 let studio=studio.unwrap();let software=studio.software().map(|b|b.to_string()).unwrap_or("null".into());
 let validation_stage=if occlusion_scans.is_empty(){""}else{r#","occlusion""#};
 let report=format!(r#"{{"ok":true,"software_rendering":{software},"stages":["validate","simulate","cook","readback"{validation_stage},"replay","render","package"],{targets},"render_device":{},"web":"play.html",{body}}}"#,quote(studio.device_desc()));
 write(&folder.join("report.json"),report.as_bytes())?;
 write(&folder.join("LICENSE.txt"),include_bytes!("../UE-LICENSE.txt"))?;
 stage.unwrap().publish(target)?;Ok(report)
}
pub fn chapter(v:Option<&String>,book:&Book)->Result<usize>{
 let n=v.map(|s|s.parse::<usize>().unwrap_or(0)).unwrap_or(1);
 if n==0||n>book.len(){return Err(invalid("指定章节不存在"))}Ok(n-1)
}
pub fn render(args:&[String])->Result<String>{
 let book=book_file(&args[1])?;let dest=Path::new(&args[2]);fresh(dest)?;
 let(mut w,mut h)=(1600usize,900usize);let mut a=vec![];let mut hide=false;let mut overlay=false;let mut lighting=None;let mut material=None;let mut lamps=true;let mut frames=1usize;let mut csv=None;
 let mut it=args[3..].iter();while let Some(s)=it.next(){match s.as_str(){
  "--clean"=>hide=true,
  "--overlay"=>overlay=true,
  "--material-study"=>material=Some(match it.next().map(String::as_str){
   Some("rough-low")=>1.,Some("rough-high")=>2.,Some("metal-low")=>3.,Some("metal-high")=>4.,
   _=>return Err(invalid("需要 rough-low、rough-high、metal-low 或 metal-high"))
  }),
  "--no-local-lights"=>lamps=false,
  "--light-study"=>lighting=Some(match it.next().map(String::as_str){
   Some("legacy")=>0.,Some("contact")=>1.,Some("full")=>2.,_=>return Err(invalid("需要 legacy、contact 或 full"))
  }),
  "--frames"=>{frames=it.next().and_then(|v|v.parse::<usize>().ok()).filter(|v|(*v)>=1&&(*v)<=30000).ok_or_else(||invalid("--frames 范围为 1 到 30000"))?;},
  "--csv"=>{csv=Some(PathBuf::from(it.next().filter(|v|!v.is_empty()).ok_or_else(||invalid("--csv 后需要文件路径"))?));},
  "--size"=>{(w,h)=dimensions(it.next())?;},
  _=>a.push(s)
 }}
 if !matches!(a.len(),0|1|2|9){return Err(invalid("相机参数为眼睛坐标、目标坐标与垂直视场角"))}
 let lev=chapter(a.first().copied(),&book)?;
 let mut r=Runtime::load(&book,lev).map_err(asset_error)?;
 let tick=a.get(1).map(|s|s.parse::<usize>().unwrap_or(usize::MAX)).unwrap_or(0);
 r.seek(tick).map_err(|m|invalid(m))?;r.hidden=hide;
 let cam=if a.len()==9{
  let p=a[2..].iter().map(|s|s.parse::<f32>().ok().filter(|v|v.abs()<=4096.).ok_or_else(||invalid("相机参数越界"))).collect::<Result<Vec<_>>>()?;
  let from=v(p[0],p[1],p[2]);let to=v(p[3],p[4],p[5]);
  if !(10.0..=125.).contains(&p[6])||from.range(to)<0.001{return Err(invalid("相机视场角应在 10 到 125 度内，需有水平方向"))}
  Some(Camera::look(from,to,p[6].to_radians(),w as f32/h as f32))
 }else{None};
 let mut studio=Studio::new().map_err(graphics)?;let (_,static_triangles)=studio.upload(&r).map_err(graphics)?;
 let timed=frames>1||csv.is_some()||overlay;studio.enable_timing(timed);
 let mut rows=String::from("frame,cpu_frame_ms,gpu_frame_ms,width,height,static_triangles,dynamic_triangles,software_rendering\n");
 let mut last_cpu=None;let mut last_gpu=None;let mut dynamic_triangles=0usize;
 for frame in 0..frames{
  let start=std::time::Instant::now();
  studio.draw_timed(&mut r,w,h,cam,last_cpu.filter(|_|overlay),last_gpu.filter(|_|overlay),lighting,material,lamps).map_err(graphics)?;
  let cpu=start.elapsed().as_secs_f64()*1000.;last_gpu=studio.last_gpu_ms();last_cpu=Some(cpu);
  dynamic_triangles=r.dynamic.idx.len()/3;
  let gpu=last_gpu.map_or(String::new(),|v|format!("{v:.6}"));
  rows.push_str(&format!("{frame},{cpu:.6},{gpu},{w},{h},{static_triangles},{dynamic_triangles},{}\n",studio.software().unwrap_or(false)));
  if frame+1<frames{r.advance(1./60.,Default::default(),0);}
 }
 if let Some(path)=csv{write(&path,rows.as_bytes())?;}
 let img=studio.take(w,h).map_err(graphics)?;write(dest,&img.png())?;
 Ok(format!(r#"{{"ok":true,"chapter":{},"tick":{tick},"frames":{frames},"timing_supported":{},"render_device":{},"software_rendering":{},"gpu_frame_ms":{},"cpu_frame_ms":{},"static_triangles":{},"dynamic_triangles":{},"image":{}}}"#,lev+1,studio.timestamp_supported(),quote(studio.device_desc()),studio.software().map(|v|v.to_string()).unwrap_or_else(||"null".into()),last_gpu.map_or("null".into(),|v|format!("{v:.6}")),last_cpu.map_or("null".into(),|v|format!("{v:.6}")),static_triangles,dynamic_triangles,img.report()))
}

pub fn init(args:&[String])->Result<String>{
 let src=match args.get(2).map(String::as_str).unwrap_or("minimal"){
 "minimal"=>"spec 2\ntitle 天光\nbrief 收集日轮，进入传送门\nworld meadow 34 0.6 -3\nsky dawn\nspawn 0 -10 0\npath 2.8 0 -13 0 0 0 12\npart archway arch D9C795 0 6 -0.1 8 1.6 8 0 none\nnode sun relic 0 -2 1.4 日轮\nnode end exit 0 8 1.5 传送门\ndormant end\non sun enable end\non sun message 传送门已开启\non sun+end win\nroute sun end\n",
 "windward"=>include_str!("../examples/windward.game"),
 "ember"=>include_str!("../examples/ember.game"),
 "frost"=>include_str!("../examples/frost.game"),
 "tidefall"=>include_str!("../examples/tidefall.game"),
 _=>return Err(invalid("模板名无效"))};
 write(Path::new(&args[1]),src.as_bytes())?;Ok(r#"{"ok":true,"spec":2}"#.into())
}

/// Verify the shipped bytes, without consulting source levels or the asset tree.
pub fn verify(file:&str,strict:bool)->Result<String>{
 let book=book_file(file)?;
 let mut chapters=Vec::new();let mut all=true;
 for i in 0..book.len(){
  let mut r=Runtime::load(&book,i).map_err(|m|annotated(asset_error(m),i))?;
  let project=&r.project;
  r.run.sim.validate(&project.scene).map_err(|e|annotated(diag(e),i))?;
  let n=project.tape.len();
  if n==0&&strict{return Err(annotated(diagnostic("E_ROUTE_REQUIRED",0,"该章没有验收输入","为原规格添加 route 并重新构建"),i))}
  let world=runtime::scenery(project).map_err(|m|annotated(asset_error(m),i))?;
  let triangles=world.idx.len()/3;drop(world);
  let run=pilot::replay(&project.scene,&project.tape);
  if n>0&&(run.sim.phase!=Phase::Won||run.sim.tick as usize!=n){
   return Err(annotated(diagnostic("E_REPLAY",project.scene.route_line,"验收输入未在末帧达成胜利","检查规则和运行时版本，重新生成游戏包"),i))
  }
  all&=n>0;
  let stats=verified(&project.scene,&run,n);
  r.seek(n).map_err(asset_error)?;
  r.present(640,360,None).map_err(asset_error)?;
  chapters.push(format!(r#"{{{stats},"static_triangles":{triangles},"final_dynamic_triangles":{}}}"#,r.dynamic.idx.len()/3));
 }
 Ok(format!(r#"{{"ok":true,"stage":"verify_archive","verified_win":{all},"content_crc32":"{:08x}","content_id":"{:08x}","chapters":[{}]}}"#,book.fingerprint,book.content_id,chapters.join(",")))
}

pub fn doctor(args:&[String])->Result<String>{
 let mut options=args.to_vec();
 let root=take_value(&mut options,"--ue")?;
 let render=match options.as_slice(){[]=>false,[arg] if arg=="--render"=>true,
    _=>return Err(invalid("doctor [--render] [--ue UE_ROOT]"))};
 let importer=root.as_ref().map(|root|{
    crate::oodle::Codec::open(Path::new(root)).and_then(|c|c.verify())
       .map(|_|r#"{"ok":true,"codec":"Oodle","version":"2.9.10","hash_verified":true,"symbol_loaded":true,"editor_only":true}"#.to_owned())
       .map_err(|e|diagnostic("E_CODEC",0,e,"检查已获授权的 UE 开发组件。无压缩的资产和原创游戏无需该库"))
 });
 let players=Players::read(false);
 let has_native=if cfg!(windows){players.is_ok()}else{Players::read(true).is_ok()};
 let runtime=match &players{
  Ok(p)=>format!(r#"{{"ok":true,"web":true,"native_available":{has_native},"windows":{},"wasm_bytes":{}}}"#,p.native.is_some(),p.wasm.len()),
  Err(e)=>e.clone(),
 };
 let backend=if cfg!(windows){"opengl"}else if cfg!(all(target_os="linux",feature="vulkan")){"vulkan"}else{"none"};
 let graphics_result=(||->Result<String>{
  let mut device=Studio::new().map_err(graphics)?;
  let software=device.software().map(|v|v.to_string()).unwrap_or_else(||"null".into());
  let mut sample=String::new();
  if render{
   let scene=Scene::parse("spec 2\ntitle 图形自检\nstage 0 6C889A\nspawn 0 0 0\npart post obelisk B69657 -2 3 0 1 1 4 0 none\nnode e exit 0 4 1\non e win").map_err(diag)?;
   let mut r=Runtime::new(archive::Project{scene,assets:Assets::default(),tape:vec![]});
   device.upload(&r).map_err(graphics)?;device.draw(&mut r,321,181,None).map_err(graphics)?;
   sample=format!(r#","image":{}"#,device.take(321,181).map_err(graphics)?.report());
  }
  Ok(format!(r#"{{"ok":true,"device":{},"software":{software},"readback":{render}{sample}}}"#,quote(device.device_desc())))
 })();
 let ready=players.is_ok()&&graphics_result.is_ok();
 let status=graphics_result.unwrap_or_else(|e|e);
 let ok=ready&&importer.as_ref().is_none_or(|r|r.is_ok());
 let ue_import=importer.map(|r|r.unwrap_or_else(|e|e)).unwrap_or_else(||"null".into());
 let os=std::env::consts::OS;let arch=std::env::consts::ARCH;
 let result=format!(r#"{{"ok":{ok},"version":"0.3.0","host":"{os}-{arch}","spec":[1,2],"can_check":true,"can_cook":true,"can_build":{ready},"backend":"{backend}","runtime":{runtime},"graphics":{status},"ue_import":{ue_import},"ue_editor_required":false,"full_ue_compatibility":false}}"#);
 if ok{Ok(result)}else{Err(result)}
}

#[cfg(test)]mod tests{
 use super::*;
 #[test]fn failed_publication_cleans_only_its_staging_directory(){
  let parent=env::temp_dir().join(format!("specforge-stage-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
  fs::create_dir(&parent).unwrap();
  let destination=parent.join("game");
  let stage=Stage::new(&destination).unwrap();
  let temporary=stage.path.clone();
  write(&temporary.join("preview.png"),b"unfinished").unwrap();
  fs::create_dir(&destination).unwrap();
  write(&destination.join("keep"),b"existing").unwrap();
  assert!(stage.publish(&destination).unwrap_err().contains("E_EXISTS"));
  assert!(!temporary.exists());
  assert_eq!(fs::read(destination.join("keep")).unwrap(),b"existing");
  fs::remove_dir_all(parent).unwrap();
 }
 #[test]fn output_size_limits(){
  for size in ["0x500","640","-5x600","4097x180","320x175","1x2x3"]{assert!(dimensions(Some(&size.into())).is_err());}
  assert_eq!(dimensions(Some(&"321x181".into())).unwrap(),(321,181));
 }
 #[test]fn machine_readable_documents_match_the_parser(){
  let data=crate::json::parse(include_bytes!("../schema2.json")).unwrap();
  let shapes=data.field("shapes").unwrap().list().unwrap().iter().map(|v|v.text().unwrap()).collect::<Vec<_>>();
  assert_eq!(shapes,spec::SHAPES);
  let sample=data.field("sample").unwrap().list().unwrap().iter().map(|v|v.text().unwrap()).collect::<Vec<_>>().join("\n");
  let s=Scene::parse(&sample).unwrap();
  assert_eq!(pilot::verify(&s).unwrap().0.sim.phase,Phase::Won);
 }
}
