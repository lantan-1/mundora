//! Headless gameplay recording. Replay the packaged inputs at the original
//! fixed tick rate and sample an independent video clock. Never simulate by FPS.
use super::*;
use crate::engine::music::RATE;
use std::process::{Child,Command,Stdio};
#[path="record_cache.rs"] mod cache;
use cache::Checkpoint;

struct Settings {
    first:usize, last:usize, fps:usize, hold:usize,
    width:usize, height:usize, clean:bool, mp4:bool, resume:bool,
}
impl Settings {
    fn parse(options:&[String],length:usize)->Result<Self>{
        let mut cfg=Self{first:0,last:length,fps:24,hold:0,width:960,height:540,clean:false,mp4:false,resume:false};
        if length==0{return Err(diagnostic("E_ROUTE_REQUIRED",0,"没有可录制的输入","用含有 route 的规格重新构建"))}
        let mut it=options.iter();
        let mut seen=std::collections::BTreeSet::new();
        while let Some(key)=it.next(){
            if !seen.insert(key){return Err(invalid("录制参数重复"))}
            let number=|v:Option<&String>|v.and_then(|n|n.parse::<usize>().ok()).ok_or_else(||invalid("录制参数需要非负整数"));
            match key.as_str(){
                "--from"=>cfg.first=number(it.next())?,
                "--to"=>cfg.last=number(it.next())?,
                "--hold"=>cfg.hold=number(it.next())?,
                "--fps"=>cfg.fps=number(it.next())?,
                "--size"=>(cfg.width,cfg.height)=dimensions(it.next())?,
                "--clean"=>cfg.clean=true,
                "--mp4"=>cfg.mp4=true,
                "--resume"=>cfg.resume=true,
                _=>return Err(invalid("未知的录制参数，请查看 record 的帮助")),
            }
        }
        if cfg.last>length||cfg.first>cfg.last||cfg.hold>600||!(1..=60).contains(&cfg.fps){
            return Err(invalid("起始帧和结束帧必须在验收回放内，帧率 1 到 60，停留 0 到 600 个模拟帧"))
        }
        if cfg.mp4&&(cfg.width%2!=0||cfg.height%2!=0){return Err(invalid("H.264 的画面宽度和高度都应为偶数"))}
        let unique=((cfg.last-cfg.first)*cfg.fps).div_ceil(60)+1;
        if cfg.resume && unique as u64*(cfg.width as u64*cfg.height as u64*4+12)>4_000_000_000{
            return Err(diagnostic("E_CAPTURE_SIZE",0,"录制断点超过 4 GB","缩短区间或降低尺寸、帧率，也可移除 --resume 直接流式编码"))
        }
        if !cfg.mp4&&cfg.count() as u64*cfg.width as u64*cfg.height as u64*3>4_000_000_000{
            return Err(diagnostic("E_CAPTURE_SIZE",0,"无压缩 PNG 帧序列超过 4 GB","缩短区间、降低分辨率或帧率，或用 --mp4 流式编码"))
        }
        Ok(cfg)
    }
    fn count(&self)->usize{((self.last-self.first+self.hold)*self.fps).div_ceil(60)+1}
    fn tick(&self,i:usize)->usize{self.last.min(self.first+i*60/self.fps)}
    fn samples(&self)->usize{(self.count()*RATE as usize).div_ceil(self.fps)}
}

fn advance(r:&mut Runtime)->Result<()>{
    let tick=r.run.sim.tick as usize;
    let input=*r.project.tape.get(tick).ok_or_else(||asset_error("回放超出输入范围"))?;
    r.started=true;
    r.advance(1./60.,input,0);
    if r.run.sim.tick as usize!=tick+1{return Err(asset_error("运行时未按输入推进，回放提前结束"))}
    Ok(())
}

fn audio(r:&mut Runtime,cfg:&Settings)->Result<(Vec<u8>,u16)>{
    let frames=cfg.samples();
    let mut wav=Vec::with_capacity(44+frames*2);
    wav.extend(b"RIFF");wav.extend(((frames*2+36) as u32).to_le_bytes());
    wav.extend(b"WAVEfmt ");wav.extend(16u32.to_le_bytes());
    wav.extend([1,0,1,0]);wav.extend(RATE.to_le_bytes());wav.extend((RATE*2).to_le_bytes());
    wav.extend([2,0,16,0]);wav.extend(b"data");wav.extend(((frames*2)as u32).to_le_bytes());
    const PER_TICK:usize=RATE as usize/60;
    let mut pcm=[0i16;PER_TICK];
    let mut remaining=frames;
    let mut peak=0;
    // Run the prefix, including the synthesizer, so trimming at a nonzero
    // tick preserves note phase, pending impacts and ambient music.
    for tick in 0..cfg.first+frames.div_ceil(PER_TICK){
        if tick!=0&&tick<=cfg.last{advance(r)?;}
        r.audio(&mut pcm);
        if tick<cfg.first{continue}
        let n=remaining.min(PER_TICK);
        for &v in &pcm[..n]{peak=peak.max(v.unsigned_abs());wav.extend(v.to_le_bytes());}
        remaining-=n;
    }
    Ok((wav,peak))
}

fn encoder_error(reason:&str)->String{
    diagnostic("E_ENCODER",0,reason,"MP4 需要 PATH 中有带 libx264 和 AAC 的 ffmpeg。移除 --mp4 可直接导出 PNG 和 WAV")
}
// Keep child lifetime inside the staging directory, even on a GPU error.
struct Encoder{child:Child,log:PathBuf,finished:bool}
impl Encoder{
    fn start(dir:&Path,cfg:&Settings)->Result<Self>{
        let log=dir.join("ffmpeg.log");
        let err=fs::File::create(&log).map_err(io)?;
        let child=Command::new("ffmpeg")
            .args(["-nostdin","-hide_banner","-loglevel","error","-n","-f","rawvideo",
                   "-pixel_format","rgba","-video_size",&format!("{}x{}",cfg.width,cfg.height),
                   "-framerate",&cfg.fps.to_string(),"-i","pipe:0","-i"])
            .arg(dir.join("audio.wav"))
            .args(["-map","0:v:0","-map","1:a:0","-vf","vflip","-c:v","libx264",
                   "-threads","2","-preset","veryfast","-crf","17","-pix_fmt","yuv420p",
                   "-c:a","aac","-b:a","96k","-movflags","+faststart"])
            .arg(dir.join("playthrough.mp4"))
            .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(err)
            .spawn().map_err(|e|encoder_error(&e.to_string()))?;
        Ok(Self{child,log,finished:false})
    }
    fn failure(&self)->String{
        let message=fs::read_to_string(&self.log).unwrap_or_default();
        let m=message.trim();
        encoder_error(if m.is_empty(){"ffmpeg 编码失败"}else{m.lines().next().unwrap_or_default()})
    }
    fn send(&mut self,bytes:&[u8])->Result<()>{
        if self.child.stdin.as_mut().unwrap().write_all(bytes).is_err(){return Err(self.failure())}
        Ok(())
    }
    fn finish(mut self)->Result<()>{
        drop(self.child.stdin.take());
        let status=self.child.wait().map_err(io)?;
        self.finished=true;
        if !status.success(){return Err(self.failure())}
        fs::remove_file(&self.log).map_err(io)
    }
}
impl Drop for Encoder{
    fn drop(&mut self){
        if !self.finished{drop(self.child.stdin.take());let _=self.child.kill();let _=self.child.wait();}
    }
}


pub fn record(args:&[String])->Result<String>{
    let begin=std::time::Instant::now();
    let file=Path::new(&args[2]);fresh(file)?;
    let book=book_file(&args[1])?;
    let chapter_arg=args.get(3).filter(|v|!v.starts_with('-'));
    let level=chapter(chapter_arg,&book)?;
    let mut r=Runtime::load(&book,level).map_err(asset_error)?;
    let cfg=Settings::parse(&args[3+usize::from(chapter_arg.is_some())..],r.project.tape.len())?;
    let stage=Stage::new(file)?;
    let folder=&stage.path;
    let (wave,peak)=audio(&mut r,&cfg)?;
    let expected=pilot::digest(&r.run.sim);
    write(&folder.join("audio.wav"),&wave)?;drop(wave);
    r.restart();
    r.hidden=cfg.clean;
    let mut studio=Studio::new().map_err(graphics)?;
    let mut cache=cfg.resume.then(||Checkpoint::open(file,&book,level,&cfg,studio.device_desc())).transpose()?;
    studio.upload(&r).map_err(graphics)?;
    let mut encoder=if cfg.mp4{Some(Encoder::start(folder,&cfg)?)}else{None};
    let mut index=String::new();
    let mut last=None;
    let mut draws=0;
    let mut recovered=0;
    let mut rendered=None;
    let first_file="first.png";let last_file="last.png";
    for i in 0..cfg.count(){
        let tick=cfg.tick(i);
        while (r.run.sim.tick as usize)<tick{advance(&mut r)?;}
        if last!=Some(tick){
            let digest=pilot::digest(&r.run.sim);
            let cached=match &mut cache{Some(c)=>c.read(draws,tick,digest)?,None=>None};
            let image=if let Some(image)=cached{
                recovered+=1;
                image
            }else{
                studio.draw(&mut r,cfg.width,cfg.height,None).map_err(graphics)?;
                let image=studio.take(cfg.width,cfg.height).map_err(graphics)?;
                if let Some(c)=&mut cache{c.store(draws,tick,digest,&image)?;}
                image
            };
            rendered=Some(image);
            draws+=1;last=Some(tick);
        }
        let image=rendered.as_ref().unwrap();
        let shot=r.run.sim.shot.map_or("null".into(),|(id,_)|quote(&r.project.scene.shots[id].id));
        index.push_str(&format!(r#"{{"frame":{i},"tick":{tick},"digest":"{:08x}","shot":{shot},"mean_luma":{:.2}}}"#,pilot::digest(&r.run.sim),image.mean));
        index.push('\n');
        if let Some(enc)=&mut encoder{
            enc.send(&image.pixels)?;
            if i==0{write(&folder.join(first_file),&image.png())?;}
            if i+1==cfg.count(){write(&folder.join(last_file),&image.png())?;}
        }else{
            write(&folder.join(format!("frame-{i:05}.png")),&image.png())?;
        }
    }
    if let Some(enc)=encoder{enc.finish()?}
    if pilot::digest(&r.run.sim)!=expected{return Err(asset_error("录制画面和音轨的重放终态不一致"))}
    write(&folder.join("frames.jsonl"),index.as_bytes())?;
    let video=if cfg.mp4{r#""playthrough.mp4""#}else{"null"};
    let software=studio.software().map_or("null".to_owned(),|b|b.to_string());
    let report=format!(concat!(
        r#"{{"ok":true,"stage":"record","chapter":{},"content_id":"{:08x}","from_tick":{},"to_tick":{},"hold_ticks":{},"#,
        r#""fps":{},"frames":{},"unique_draws":{draws},"recovered_draws":{recovered},"resume":{resume},"width":{},"height":{},"clean":{},"video":{video},"audio":"audio.wav","#,
        r#""samples":{},"sample_rate":{RATE},"peak":{peak},"duration_seconds":{:.6},"end_digest":"{expected:08x}","#,
        r#""render_device":{},"software_rendering":{software},"wall_seconds":{:.3}}}"#),
        level+1,book.content_id,cfg.first,cfg.last,cfg.hold,cfg.fps,cfg.count(),
        cfg.width,cfg.height,cfg.clean,cfg.samples(),cfg.count()as f64/cfg.fps as f64,
        quote(studio.device_desc()),begin.elapsed().as_secs_f64(),draws=draws,video=video,
        RATE=RATE,peak=peak,expected=expected,software=software,recovered=recovered,resume=cfg.resume);
    write(&folder.join("report.json"),report.as_bytes())?;
    stage.publish(file)?;
    if let Some(cache)=cache{cache.finish();}
    Ok(report)
}

#[cfg(test)]
mod tests{
    use super::*;
    fn settings(args:&str,len:usize)->Result<Settings>{
        Settings::parse(&args.split_ascii_whitespace().map(String::from).collect::<Vec<_>>(),len)
    }
    #[test]fn inclusive_video_clock_has_no_simulation_drift(){
        for fps in [1,12,15,23,24,25,30,48,59,60]{
            let s=settings(&format!("--from 997 --to 1751 --fps {fps} --mp4"),5000).unwrap();
            assert_eq!(s.tick(0),997);assert_eq!(s.tick(s.count()-1),1751);
            assert_eq!(s.samples(),(s.count()*24000).div_ceil(fps));
            for i in 1..s.count(){
                assert!(s.tick(i)>s.tick(i-1));
                assert!(s.tick(i)-s.tick(i-1)<=60usize.div_ceil(fps));
            }
        }
        let h=settings("--hold 120 --fps 30",600).unwrap();
        assert_eq!(h.count(),361);assert_eq!(h.tick(300),600);assert_eq!(h.tick(360),600);
    }
    #[test]fn invalid_requests_are_refused_before_rendering(){
        for input in ["--fps 0","--fps 61","--from 3 --to 2","--size 321x181 --mp4","--to 601",
                      "--to","--hold 601","--mp4 --mp4","--size 4096x4096","--bad",
                      "--resume --resume","--mp4 --resume --size 4096x4096"]{
            assert!(settings(input,600).is_err(),"{input}");
        }
        assert!(settings("",0).is_err());
    }
    #[test]fn trimmed_audio_keeps_earlier_notes_and_game_events(){
        let src="spec 2\ntitle 回声\nspawn 0 0 0\ntimer ring 0.25\ntimer end 2\non ring sound 8\non end win\nroute ring end";
        let s=Scene::parse(src).unwrap();
        let tape=pilot::verify(&s).unwrap().1;
        let book=Book::open(archive::encode(src,&Assets::default(),&tape).unwrap()).unwrap();
        let capture=|args|audio(&mut Runtime::load(&book,0).unwrap(),&settings(args,120).unwrap()).unwrap().0;
        let a=capture("--fps 30");
        let b=capture("--fps 30 --from 60");
        assert_eq!(&b[..4],b"RIFF");assert_eq!(&b[44..],&a[44+60*800..]);
        assert!(b[44..].iter().any(|v|*v!=0));
    }
}

