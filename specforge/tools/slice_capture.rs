// Local M64 / M65 / M66 acceptance runner. No networking, remote control or desktop capture.
// Build after the two executables and the selected SFR3 archives have been hashed.
#![allow(dead_code)]
#[path="../src/json.rs"] mod json;
use json::Value;
use std::{env,fs,path::{Path,PathBuf},process::{Child,Command,ExitStatus,Stdio},time::{Duration,Instant,SystemTime,UNIX_EPOCH}};
type Result<T> = std::result::Result<T,Box<dyn std::error::Error>>;
// Select the matching immutable scene manifest when compiling a capture kit.
const STUDY:bool=option_env!("M72_HASHES").is_some()||option_env!("M71_HASHES").is_some()||option_env!("M70_HASHES").is_some()||option_env!("M69_HASHES").is_some()||option_env!("M68_HASHES").is_some()||option_env!("M67_HASHES").is_some()||option_env!("M66_HASHES").is_some();
const DEPOT:bool=STUDY||option_env!("M65_HASHES").is_some();
const VERSION:&str=if option_env!("M72_HASHES").is_some(){"M72"}else if option_env!("M71_HASHES").is_some(){"M71"}else if option_env!("M70_HASHES").is_some(){"M70"}else if option_env!("M69_HASHES").is_some(){"M69"}else if option_env!("M68_HASHES").is_some(){"M68"}else if option_env!("M67_HASHES").is_some(){"M67"}else if option_env!("M66_HASHES").is_some(){"M66"}else if DEPOT{"M65"}else{"M64"};
const ID:&str=if DEPOT{"02047afd"}else{"8569a465"};
const WORLD:usize=if DEPOT{1_060_118}else{1_022_732};
const WARM:usize=300;
const COUNT:usize=3000;

fn device(name:&str)->bool{
    let s=name.to_ascii_lowercase();
    s.contains("nvidia") && s.split("rtx 3060").nth(1).is_some_and(|tail|
        !tail.starts_with(|c:char|c.is_ascii_digit()) && !tail.trim_start().starts_with("ti"))
        && !["swiftshader","llvmpipe","software","softpipe","microsoft basic"].iter().any(|v|s.contains(v))
}
fn ms(text:&str)->Result<f64>{
    let n=text.parse::<f64>()?;
    if n.is_finite() && n>0. {Ok(n)}else{Err("missing or invalid frame time".into())}
}
fn stats(values:&mut [f64])->(f64,f64){
    values.sort_by(f64::total_cmp);
    let avg=values.iter().sum::<f64>()/values.len() as f64;
    (avg,values[(values.len()*95).div_ceil(100)-1])
}
fn offscreen(csv:&str,w:usize,h:usize)->Result<(String,bool)>{
    offscreen_with_count(csv,w,h,COUNT)
}
fn offscreen_with_count(csv:&str,w:usize,h:usize,count:usize)->Result<(String,bool)>{
    let mut cpu=vec![];let mut gpu=vec![];
    let mut dynamic=std::collections::BTreeSet::new();
    let mut lines=csv.lines();
    if lines.next()!=Some("frame,cpu_frame_ms,gpu_frame_ms,width,height,static_triangles,dynamic_triangles,software_rendering"){
        return Err("unexpected timing CSV".into())
    }
    for (i,line) in lines.enumerate(){
        let r=line.split(',').collect::<Vec<_>>();
        if r.len()!=8 || r[0].parse::<usize>()?!=i || r[3].parse::<usize>()?!=w || r[4].parse::<usize>()?!=h
            || r[5].parse::<usize>()?!=WORLD || r[6].parse::<usize>()?<59492 || r[7]!="false" {
            return Err(format!("invalid dimensions, scene, device or frame number at {i}").into())
        }
        dynamic.insert(r[6].parse::<usize>()?);
        let (c,g)=(ms(r[1])?,ms(r[2])?);
        if i>=WARM {cpu.push(c);gpu.push(g);}
    }
    if cpu.len()!=count{return Err(format!("expected 300 warmup + {count} measured frames").into())}
    if dynamic.len()!=1{return Err("dynamic triangle count drifted during capture".into())}
    let (c,cp)=stats(&mut cpu);let(g,gp)=stats(&mut gpu);
    let fps=1000./c;
    let pass=fps>=60. && cp<=20. && gp<=20. && 1000./g>=60.;
    Ok((format!(r#"{{"width":{w},"height":{h},"warmup":{WARM},"frames":{count},"dynamic_triangle_values":{},"cpu_mean_ms":{c:.6},"cpu_p95_ms":{cp:.6},"gpu_mean_ms":{g:.6},"gpu_p95_ms":{gp:.6},"offscreen_fps":{fps:.3},"meets_1080p_targets":{pass}}}"#,dynamic.len()),pass))
}
fn window(csv:&str,exact:bool)->Result<String>{
    let mut samples=vec![];let mut last_tick=0;let mut sizes=std::collections::BTreeSet::new();
    let mut lines=csv.lines();
    if lines.next()!=Some("frame,swap_interval_ms,width,height,static_triangles,dynamic_triangles,tick,content_id,renderer"){
        return Err("unexpected window CSV".into())
    }
    for (i,line) in lines.enumerate(){
        let r=line.splitn(9,',').collect::<Vec<_>>();
        if r.len()!=9 || r[0].parse::<usize>()?!=i+1 || r[7]!=ID || !device(r[8]) ||
            r[4].parse::<usize>()?!=WORLD || r[5].parse::<usize>()?<59492 {
            return Err(format!("invalid window frame, content ID or renderer at {i}").into())
        }
        if exact && (r[2]!="1920" || r[3]!="1080"){return Err("expected an exact 1920x1080 drawable throughout".into())}
        let tick=r[6].parse::<usize>()?;
        if tick>0 {
            let (w,h)=(r[2].parse::<usize>()?,r[3].parse::<usize>()?);
            sizes.insert(format!(r#""{w}x{h}""#));
            samples.push(ms(r[1])?);last_tick=last_tick.max(tick);
        }
    }
    if samples.len()<2 || last_tick<60{return Err("insufficient simulation time, need at least 60 ticks".into())}
    let n=samples.len();let (avg,p95)=stats(&mut samples);let fps=1000./avg;
    let sizes=sizes.into_iter().collect::<Vec<_>>().join(",");
    Ok(format!(r#"{{"content_id":"{ID}","window_sizes":[{sizes}],"active_intervals":{n},"max_tick":{last_tick},"swap_mean_ms":{avg:.6},"swap_p95_ms":{p95:.6},"window_fps":{fps:.3}}}"#))
}
// Input and swap evidence are independent. Empty or incomplete observations
// must never gain credit from an advancing replay or a high frame count.
fn actions(csv:&str)->Result<String>{
    let mut lines=csv.lines();
    if lines.next()!=Some("content_id,focus_epoch,tick,action,input,response"){return Err("bad actions header".into())}
    let mut epoch=0u32;
    let mut found=[false;3];
    for line in lines {
        let r=line.split(',').collect::<Vec<_>>();
        if r.len()!=6||r[0]!=ID||r[1].parse::<u32>()?!=epoch{return Err("wrong action session".into())}
        let tick=r[2].parse::<u32>()?;
        let input=r[4].parse::<i16>()?;
        let change=r[5].parse::<f64>()?;
        if !change.is_finite(){return Err("invalid response".into())}
        match r[3] {
            "blur" if input==0 && change==0. => epoch+=1,
            "forward_m" if tick>0 && input>0 && (input as u32)&1!=0 &&
                (input as u32)&(2|32)==0 && change>0.0001 => found[0]=true,
            "jump_m" if tick>0 && input>0 && (input as u32)&16!=0 && change>0. => found[1]=true,
            "drag_rad" if tick>0 && input!=0 && change.abs()>0.0001 &&
                (change-input as f64/8192.).sin().abs()<0.00002 &&
                (change-input as f64/8192.).cos()>0.99999 => found[2]=true,
            _=>return Err("unmatched action and response".into())
        }
    }
    let [w,j,d]=found.map(|ok|if ok{"observed"}else{"unverified"});
    let drag_quality=if found[2] {
        let mut response=0.0;
        for line in csv.lines().skip(1) {
            let r=line.split(',').collect::<Vec<_>>();
            if r.len()==6 && r[3]=="drag_rad" {response=r[5].parse::<f64>()?.abs();break}
        }
        if response>=0.02 {"meaningful_response"} else {"small_response"}
    } else {"unverified"};
    Ok(format!(r#"{{"content_id":"{ID}","focus_losses":{epoch},"w_forward":"{w}","space_jump":"{j}","right_drag_yaw":"{d}","right_drag_quality":"{drag_quality}","human_feel":"unverified"}}"#))
}
fn wait_child(child:&mut Child,timeout:Duration)->Result<ExitStatus>{
    let deadline=Instant::now()+timeout;
    loop{
        if let Some(status)=child.try_wait()?{return Ok(status)}
        if Instant::now()>=deadline{
            let _=child.kill();let _=child.wait();
            return Err(format!("child process timeout after {}s",timeout.as_secs()).into())
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}
fn render_timeout(args:&[&str])->Duration{
    let frames=args.windows(2).find(|v|v[0]=="--frames").and_then(|v|v[1].parse::<usize>().ok()).unwrap_or(1);
    if frames>=36_000{Duration::from_secs(900)}
    else if frames>=6_000{Duration::from_secs(600)}
    else{Duration::from_secs(300)}
}
fn terminate_child(child:&mut Child){
    #[cfg(windows)]
    {
        // Voyager/specforge can leave helper processes behind on a graphics
        // driver hang. Kill the whole Windows process tree before waiting on
        // the direct child so a timeout cannot strand descendants holding the
        // capture directory open.
        let pid=child.id().to_string();
        let _=Command::new("taskkill").args(["/PID",&pid,"/T","/F"]).status();
    }
    let _=child.kill();
    let _=child.wait();
}
fn status_command(mut command:Command,dir:&Path,tag:&str,timeout:Duration)->Result<ExitStatus>{
    let stdout=fs::File::create(dir.join(format!("{tag}.stdout")))?;
    let stderr=fs::File::create(dir.join(format!("{tag}.stderr")))?;
    command.stdout(Stdio::from(stdout)).stderr(Stdio::from(stderr));
    let mut child=command.spawn()?;
    match wait_child(&mut child,timeout){
        Ok(status)=>{fs::write(dir.join(format!("{tag}.exit.txt")),format!("{}\n",status))?;Ok(status)},
        Err(e)=>{terminate_child(&mut child);fs::write(dir.join(format!("{tag}.timeout.txt")),e.to_string())?;Err(e)}
    }
}
fn output_command(dir:&Path,tag:&str,args:&[&str],timeout:Duration)->Result<(ExitStatus,Vec<u8>,Vec<u8>)>{
    let stdout_path=dir.join(format!("{tag}.stdout"));let stderr_path=dir.join(format!("{tag}.stderr"));
    let stdout=fs::File::create(&stdout_path)?;let stderr=fs::File::create(&stderr_path)?;
    let mut child=Command::new(env::current_dir()?.join("specforge.exe"))
        .args(args).stdout(Stdio::from(stdout)).stderr(Stdio::from(stderr)).spawn()?;
    let status=match wait_child(&mut child,timeout){
        Ok(status)=>status,
        Err(e)=>{terminate_child(&mut child);fs::write(dir.join(format!("{tag}.timeout.txt")),e.to_string())?;return Err(e)}
    };
    fs::write(dir.join(format!("{tag}.exit.txt")),format!("{}\n",status))?;
    Ok((status,fs::read(stdout_path)?,fs::read(stderr_path)?))
}
fn run(dir:&Path,tag:&str,args:&[&str])->Result<Value>{
    let(timeout_status,stdout,stderr)=output_command(dir,tag,args,render_timeout(args))?;
    fs::write(dir.join(format!("{tag}.json")),&stdout)?;
    if !timeout_status.success(){fs::write(dir.join(format!("{tag}.failure.stderr")),stderr)?;return Err(format!("failed: {tag}").into())}
    let v=json::parse(&stdout)?;
    if v.field("ok")?!=&Value::Bool(true){return Err("command did not succeed".into())}
    if args[0]=="render" && (!device(v.field("render_device")?.text()?) ||
        v.field("software_rendering")?!=&Value::Bool(false) || v.field("timing_supported")?!=&Value::Bool(true) ||
        v.number("static_triangles")?!=WORLD){return Err("requires hardware RTX 3060 with GPU timestamps and the matching scene".into())}
    Ok(v)
}
fn check_files(dir:&Path)->Result<()>{
    let expected=option_env!("M72_HASHES").or(option_env!("M71_HASHES")).or(option_env!("M70_HASHES")).or(option_env!("M69_HASHES")).or(option_env!("M68_HASHES")).or(option_env!("M67_HASHES")).or(option_env!("M66_HASHES")).or(option_env!("M65_HASHES")).or(option_env!("M64_HASHES")).ok_or("missing build-time hashes")?;
    let files=if DEPOT{"'Voyager.exe','specforge.exe','game.sfp'"}
        else{"'Voyager.exe','specforge.exe','game.sfp','source.sfp','rough.sfp','metal.sfp'"};
    let code=format!("$ErrorActionPreference='Stop'; {files} | ForEach-Object {{ (Get-FileHash -LiteralPath $_ -Algorithm SHA256).Hash.ToLowerInvariant() + '  ' + $_ }}");
    let output=Command::new("powershell.exe").args(["-NoProfile","-NonInteractive","-Command",&code]).output()?;
    let hashes=String::from_utf8(output.stdout)?.replace("\r\n","\n");
    fs::write(dir.join("SHA256SUMS.txt"),&hashes)?;
    if !output.status.success() || hashes.trim()!=expected.trim(){return Err("capture kit file hash mismatch or PowerShell hash check failed".into())}
    let verify=run(dir,"verify",&["verify","game.sfp","--strict"])?;
    if verify.field("content_id")?.text()?!=ID || verify.field("verified_win")?!=&Value::Bool(true) ||
        verify.field("chapters")?.at(0)?.number("static_triangles")?!=WORLD {return Err("unexpected scene or replay".into())}
    Ok(())
}
fn main()->Result<()>{
    let mode=env::args().nth(1).unwrap_or_default();
    if !matches!(&*mode,"window"|"window1080"|"offscreen"|"soak"|"longsoak"){return Err("choose window, window1080, offscreen, soak or longsoak explicitly".into())}
    env::set_current_dir(env::current_exe()?.parent().unwrap())?;
    let dir=PathBuf::from(format!("{VERSION}-{mode}-{}",SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis()));
    fs::create_dir(&dir)?;
    println!("{VERSION} {ID} - results in {}",dir.display());
    check_files(&dir)?;
    if mode!="offscreen" && mode!="soak"{
        let exact=mode=="window1080";
        let csv=dir.join("window.csv");
        let mut player=Command::new(env::current_dir()?.join("Voyager.exe"));
        if exact {player.arg("--window-1080p");}
        // The unattended validation window must terminate on its own. Human
        // play remains available through Voyager without this flag.
        player.args(["--auto-exit-ms","30000"]);
        let events=dir.join("actions.csv");
        if STUDY{player.arg("--input-evidence").arg(&events);}
        player.args(["--game","game.sfp","--window-csv"]).arg(&csv).arg("--window-shots").arg(&dir);
        let result=status_command(player,&dir,"window-player",Duration::from_secs(300))?;
        if !result.success(){return Err("player failed".into())}
        let input=if STUDY{
            let report=fs::read_to_string(events).map_err(Into::into).and_then(|s|actions(&s));
            if let Ok(summary)=&report{fs::write(dir.join("input-summary.json"),summary)?;println!("{summary}");}
            report
        }else{Ok(String::new())};
        let summary=window(&fs::read_to_string(csv)?,exact)?;
        if fs::read_dir(&dir)?.flatten().filter(|f|f.file_name().to_string_lossy().starts_with(&format!("window-{ID}-"))).count()!=2{
            return Err("missing window images".into())
        }
        fs::write(dir.join("window-summary.json"),&summary)?;println!("{summary}");
        input?;
    }else if mode=="soak" || mode=="longsoak"{
        // Long-stability gate. It intentionally stays separate from the 3000-frame
        // performance gate so a future real-machine run can expose resource drift
        // without changing the locked performance acceptance rule.
        let w=1920usize;let h=1080usize;
        let count=if mode=="longsoak"{36_000}else{6_000};let total=WARM+count;
        let csv=dir.join(format!("1080p-{}-all.csv",mode));let png=dir.join(format!("1080p-{}.png",mode));
        let run_tag=if mode=="longsoak"{"1080p-longsoak"}else{"1080p-soak"};
        let v=run(&dir,run_tag,&["render","game.sfp",png.to_str().unwrap(),"--size","1920x1080","--frames",&total.to_string(),"--overlay","--csv",csv.to_str().unwrap()])?;
        if v.number("frames")?!=total{return Err("soak frame count mismatch".into())}
        let all=fs::read_to_string(&csv)?;
        let (summary,_)=offscreen_with_count(&all,w,h,count)?;
        let measured=all.lines().take(1).chain(all.lines().skip(WARM+1)).collect::<Vec<_>>().join("\n")+"\n";
        fs::write(dir.join(format!("1080p-{}-{}.csv",mode,count)),measured)?;
        fs::write(dir.join(format!("1080p-{}-summary.json",mode)),&summary)?;println!("{summary}");
    }else{
        let shots:&[(&str,&str,&str)]=if DEPOT{
            &[("overview","game","0"),("formed","game","0"),("steered","game","60"),
              ("wide","game","0"),("bay","game","210")]
        }else{&[("source","source","0"),("formed","game","0"),("steered","game","60"),("finish-game","game","0"),("finish-rough","rough","0"),("finish-metal","metal","0")]};
        for &(tag,package,tick) in shots{
            let png=dir.join(format!("{tag}.png"));
            let csv=dir.join(format!("{tag}.csv"));
            let camera=if tag=="overview"{
                ["-3.7","-8.3","2.65","1.6","2.4","1.72","45"]
            }else if tag=="wide"{
                ["-6","-10","10","0","0","0","58"]
            }else if tag.starts_with("finish-"){
                ["6.45","-2.35","5.67","1.6","0.16","1.2","32"]
            }else{["2.55","-5.65","2.35","1.45","0.3","0.94","40"]};
            let file=format!("{package}.sfp");
            let mut args=vec!["render",&file,png.to_str().unwrap(),"1",tick];
            if tag!="bay"{args.extend(camera);args.push("--clean");}
            args.extend(["--size","1280x720","--csv",csv.to_str().unwrap()]);
            run(&dir,tag,&args)?;
        }
        if STUDY {
            for (pose,camera) in [
                ("car",["2.55","-5.65","2.35","1.45","0.3","0.94","40"]),
                ("bay",["2.35","1.45","1.6","0.25","5.5","1.32","54"]),
                ("yard",["-3.7","-8.3","2.65","1.6","2.4","1.72","45"])] {
                for mode in ["legacy","contact","full"] {
                    for lamps in [true,false] {
                        if !lamps && (pose!="bay" || mode=="legacy"){continue}
                        let tag=format!("{pose}-{mode}{}",if lamps{""}else{"-unlit"});
                        let csv=dir.join(format!("{tag}.csv"));
                        let png=dir.join(format!("{tag}.png"));
                        let mut args=vec!["render","game.sfp",png.to_str().unwrap(),"1","0"];
                        args.extend(camera);
                        args.extend(["--size","1280x720","--clean","--light-study",mode,"--csv",csv.to_str().unwrap()]);
                        if !lamps{args.push("--no-local-lights");}
                        let v=run(&dir,&tag,&args)?;
                        if v.number("dynamic_triangles")?!=68946{return Err("unexpected lighting study geometry".into())}
                    }
                }
            }
        }
        for (w,h) in [(1280,720),(1920,1080)]{
            let csv=dir.join(format!("{h}-all.csv"));let png=dir.join(format!("{h}.png"));
            let v=run(&dir,&h.to_string(),&["render","game.sfp",png.to_str().unwrap(),"--size",&format!("{w}x{h}"),"--frames","3300","--overlay","--csv",csv.to_str().unwrap()])?;
            let all=fs::read_to_string(csv)?;
            let (summary,pass)=offscreen(&all,w,h)?;
            if v.number("frames")?!=COUNT+WARM{return Err("frame count mismatch".into())}
            let measured=all.lines().take(1).chain(all.lines().skip(WARM+1)).collect::<Vec<_>>().join("\n")+"\n";
            fs::write(dir.join(format!("{h}-3000.csv")),measured)?;
            fs::write(dir.join(format!("{h}-summary.json")),&summary)?;println!("{summary}");
            if h==1080 && !pass{return Err("1080p performance target missed".into())}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]fn action_evidence_is_independent_and_requires_matching_response(){
        let header="content_id,focus_epoch,tick,action,input,response\n";
        assert_eq!(actions(header).unwrap().matches("unverified").count(),5);
        let first=format!("{header}{ID},0,2,forward_m,17,0.03\n{ID},0,3,blur,0,0\n");
        assert_eq!(actions(&first).unwrap().matches("observed").count(),1);
        let all=format!("{first}{ID},1,4,jump_m,17,0.1\n{ID},1,5,drag_rad,-380,-0.04638672\n");
        assert_eq!(actions(&all).unwrap().matches("observed").count(),3);
        assert!(actions(&all.replace("forward_m,17","forward_m,3")).is_err());
        assert!(actions(&all.replace("jump_m,17","jump_m,1")).is_err());
        for bad in [all.replace("-380","380"),all.replace("-0.04638672","NaN"),all.replace("1,4,jump","0,4,jump"),all.replace(ID,"old")]{
            assert!(actions(&bad).is_err())
        }
    }
    #[test]fn rejects_wrong_devices_and_idle_window(){
        assert!(device("NVIDIA GeForce RTX 3060 Laptop GPU/PCIe/SSE2"));
        for d in ["llvmpipe","NVIDIA RTX 3060 Ti","SwiftShader NVIDIA RTX 3060","NVIDIA RTX 4060"]{assert!(!device(d))}
        let mut s="frame,swap_interval_ms,width,height,static_triangles,dynamic_triangles,tick,content_id,renderer\n".to_string();
        let line=|n,t|format!("{n},10,1440,810,{WORLD},68946,{t},{ID},\"NVIDIA RTX 3060, driver\"\n");
        s+=&line(1,0);assert!(window(&s,false).is_err());
        s+=&line(2,1);s+=&line(3,65);assert!(window(&s,false).unwrap().contains("100.000"));
        assert!(window(&s.replace(ID,"old"),false).is_err());
        assert!(window(&s,true).is_err());
        assert!(window(&s.replace("1440,810","1920,1080"),true).is_ok());
        assert!(window(&s.replacen("1440,810","1920,1080",1),true).is_err());
    }
    #[test]fn excludes_warmup_and_rejects_invalid_captures(){
        let mut s="frame,cpu_frame_ms,gpu_frame_ms,width,height,static_triangles,dynamic_triangles,software_rendering\n".to_string();
        for i in 0..3300 {s+=&format!("{i},{},5,1920,1080,{WORLD},68946,false\n",if i<300{1000}else{10});}
        let (report,pass)=offscreen(&s,1920,1080).unwrap();assert!(pass && report.contains("100.000"));
        assert!(!offscreen(&s.replace(",10,5,",",21,5,"),1920,1080).unwrap().1);
        for bad in [s.replacen("false","true",1),s.replacen(",5,1920",",,1920",1),s.replacen(",5,1920",",NaN,1920",1),s.lines().take(3300).collect::<Vec<_>>().join("\n")]{
            assert!(offscreen(&bad,1920,1080).is_err());
        }
        assert_eq!(stats(&mut [1.,2.,3.,4.,5.,6.,7.,8.,9.,10.,11.,12.,13.,14.,15.,16.,17.,18.,19.,200.]).1,19.);
    }
    #[test]fn long_soak_requires_all_frames_and_tracks_geometry_drift(){
        let mut s="frame,cpu_frame_ms,gpu_frame_ms,width,height,static_triangles,dynamic_triangles,software_rendering\n".to_string();
        for i in 0..304 {s+=&format!("{i},10,5,1920,1080,{WORLD},68946,false\n");}
        let (report,pass)=offscreen_with_count(&s,1920,1080,4).unwrap();
        assert!(pass && report.contains("\"frames\":4") && report.contains("\"dynamic_triangle_values\":1"));
        assert!(offscreen_with_count(&s.lines().take(303).collect::<Vec<_>>().join("\n"),1920,1080,4).is_err());
        let drift=s.replacen(",68946,false\n",",70000,false\n",1);
        assert!(offscreen_with_count(&drift,1920,1080,4).is_err());
    }
    #[cfg(unix)]
    #[test]fn child_timeout_kills_stuck_process(){
        let mut child=Command::new("sh").args(["-c","sleep 2"]).spawn().unwrap();
        assert!(wait_child(&mut child,Duration::from_millis(20)).is_err());
        assert!(child.try_wait().unwrap().is_some());
    }
    #[test]fn render_timeout_matches_frame_budget(){
        assert_eq!(render_timeout(&["render","game.sfp","out.png","--frames","6300"]),Duration::from_secs(600));
        assert_eq!(render_timeout(&["render","game.sfp","out.png","--frames","36300"]),Duration::from_secs(900));
    }
}
