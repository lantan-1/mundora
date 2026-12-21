//! One UTF-8 command in, one newline-delimited JSON observation out. No editor, network or model needed.
use crate::{diagnostic,engine::{capture::Studio,math::*,nav,pilot::{self,Pilot},runtime::Runtime,sim::*},forge,io,quote,Result};
use std::{io::{self as stdio,BufRead,Read,Write},path::Path};
use crate::engine::{book::Book,spec::Kind};
#[path="agent_protocol.rs"] mod protocol;
use protocol::Action;
use crate::{engine::frame::Camera,visibility::{hit_fields,StaticScene,Target}};

/// Rendering and spatial queries are both lazy. Chapter switches drop both
/// caches so that a part index cannot refer to geometry from an older chapter.
#[derive(Default)]
struct Resources {
    studio: Option<Studio>,
    visibility: Option<StaticScene>,
}
fn fail(text:&str)->String{diagnostic("E_ACTION",0,text,"发送 help 查看命令。参数错误不会推进模拟")}
fn num(s:&str,max:usize)->Result<usize>{s.parse::<usize>().ok().filter(|&v|v<=max).ok_or_else(||fail("帧数越界"))}
fn angle(s:&str)->Result<i16>{s.parse::<f32>().ok().filter(|n|n.abs()<=180.).map(|a|(a.to_radians()*8192.).round()as i16).ok_or_else(||fail("视角增量应在正负 180 度内"))}
fn keys(s:&str)->Result<u32>{
 let mut bits=0;for key in s.to_ascii_lowercase().split('+'){
  bits|=match key{"-"|"idle"=>0,"w"=>UP,"s"=>DOWN,"a"=>LEFT,"d"=>RIGHT,"space"=>JUMP,"q"=>DASH,"j"=>FIRE,"k"=>BLADE,"f"=>BURST,"e"=>USE,"shift"=>SPRINT,"left"=>TURN_L,"right"=>TURN_R,"up"=>AIM_UP,"down"=>AIM_DOWN,_=>return Err(fail("未知按键"))}
 }Ok(bits)
}
fn vec3(p:V)->String{format!("[{:.4},{:.4},{:.4}]",p.x,p.y,p.z)}
fn observed_parts(r:&Runtime)->String{
 let s=&r.project.scene;let b=&r.run.sim;
 let mut parts=vec![];
 for (i,p) in s.pieces.iter().enumerate(){
  let tracks=s.tracks.iter().filter(|t|t.part==i).collect::<Vec<_>>();
  if tracks.is_empty()&&p.slots.is_empty()&&!s.paintable.contains(&i)&&!s.travel.contains_key(&i){continue}
  let t=b.track_time(s,i,b.time());
  let driven=s.cued.contains(&i);
  let started=b.play_tick.get(&i).map_or("null".into(),|at|at.to_string());
  let mut materials=p.slots.iter().map(|(&k,&(m,_))|(k,m)).collect::<std::collections::BTreeMap<_,_>>();
  if let Some(slots)=b.painted.get(&i){materials.extend(slots.iter().map(|(&k,&m)|(k,m)))}
  let slots=materials.iter().map(|(k,m)|format!(
   r#""{k}":{{"rgb":"{:06X}","roughness":{},"metalness":{},"emission":{},"texture":{}}}"#,
   m.color,m.rough,m.metal,m.glow,if m.tex>=32{(m.tex-32).to_string()}else{"null".into()}
  )).collect::<Vec<_>>().join(",");
  let samples=tracks.iter().map(|tr|{
   let axis=format!("{:?}",tr.axis).to_ascii_lowercase();
   let bone=tr.joint.as_deref().map(quote).unwrap_or("null".into());
   let curve=format!("{:?}",tr.curve).to_ascii_lowercase();
   format!(r#"{{"bone":{bone},"axis":"{axis}","value":{},"curve":"{curve}","weighted":{}}}"#,tr.value(t),tr.weighted())
  }).collect::<Vec<_>>().join(",");
  let travel=s.travel.get(&i).map_or(String::new(),|m|{
   let pose=m.sample(t);
   format!(r#","travel":{{"spline":{},"progress":{:.7},"length_m":{:.5},"origin":{},"yaw_deg":{:.5}}}"#,
    quote(&m.spline.id),pose.progress,m.spline.length,vec3(p.p+pose.offset),(p.yaw+pose.yaw).to_degrees())
  });
  parts.push(format!(r#"{{"id":{},"shape":{},"cued":{driven},"play_tick":{started},"seconds":{t:.6},"tracks":[{samples}],"slot_overrides":{{{slots}}}{travel}}}"#,quote(&p.id),quote(&p.shape)));
 }
 parts.join(",")
}
fn observation(r:&Runtime,detail:bool,from:usize,extra:&str)->String{
 let b=&r.run.sim;let s=&r.project.scene;
 let item=|i:Option<usize>|i.map(|j|quote(&s.items[j].id)).unwrap_or("null".into());
 let phase=match b.phase{Phase::Playing=>"playing",Phase::Lost=>"lost",Phase::Won=>"won"};
 let mut tail=String::new();if detail{
  let entities=s.items.iter().zip(&b.entities).map(|(a,q)|{
   let los=a.kind!=Kind::Timer&&q.active&&b.space(s).visible(b.pos+Z*1.1,q.p+Z*1.1);
   let bearing=wrap((q.p-b.pos).az()-b.yaw).to_degrees();
   format!(r#"{{"id":{},"kind":{},"position":{},"distance":{:.3},"visible":{los},"yaw_delta_deg":{bearing:.3},"radius":{},"active":{},"done":{},"hp":{:.2},"windup_ticks":{}}}"#,quote(&a.id),quote(a.kind.name()),vec3(q.p),b.pos.range(q.p),a.radius,q.active,q.done,q.hp,q.charge)
  }).collect::<Vec<_>>();
  let gates=s.pieces.iter().enumerate().filter(|(_,p)|p.solid==crate::engine::spec::Solid::Gate).map(|(i,p)|format!("{}:{}",quote(&p.id),b.gates[i])).collect::<Vec<_>>();
  let route=s.route.iter().map(|&j|quote(&s.items[j].id)).collect::<Vec<_>>().join(",");
  tail=format!(r#","title":{},"chapter_name":{},"brief":{},"chapter_count":{},"tape_ticks":{},"route":[{route}],"entities":[{}],"gates":{{{}}}"#,
    quote(&s.title),quote(&s.chapter),quote(&s.brief),r.count,r.project.tape.len(),entities.join(","),gates.join(","));
  let cam=crate::engine::frame::Camera::follow(s,b,16./9.);
  let shot=Camera::active_shot(b).map(|(index,start)|{
   let clip=&s.shots[index];
   let rail=clip.rail.as_ref().map_or(String::new(),|path|{
    let aim=path.aim.as_ref().map_or("null".into(),|a|quote(&a.id));
    format!(r#","eye_spline":{},"aim_spline":{aim},"length_m":{:.5},"target":{}"#,
     quote(&path.eye.id),path.eye.length,vec3(clip.sample(b.tick-start).at))
   });
   format!(r#"{{"id":{},"start_tick":{start},"duration_ticks":{},"elapsed_ticks":{}{rail}}}"#,quote(&clip.id),clip.ticks,b.tick-start)
  }).unwrap_or("null".into());
  tail.push_str(&format!(r#","parts":[{}],"camera":{{"eye":{},"direction":{},"fov_deg":{:.4},"shot":{shot}}}"#,observed_parts(r),vec3(cam.eye),vec3(cam.dir),(cam.tan.atan()*2.).to_degrees()));
 }
 let cursor=b.log.len();
 let events=b.log[from.min(b.log.len())..].iter().map(forge::event).collect::<Vec<_>>().join(",");
 format!(r#"{{"ok":true,"chapter":{},"tick":{},"phase":"{phase}","position":{},"velocity":{},"yaw_deg":{:.3},"pitch_deg":{:.3},"grounded":{},"hp":{:.2},"stamina":{:.3},"energy":{:.3},"score":{},"goal":{},"task":{},"prompt":{},"aim_target":{},"checkpoint_tick":{},"digest":"{:08x}","event_cursor":{cursor},"events":[{events}]{tail}{extra}}}"#,r.level+1,b.tick,vec3(b.pos),vec3(b.vel),b.yaw.to_degrees(),b.pitch.to_degrees(),b.grounded,b.hp,b.stamina,b.energy,b.score,item(b.goal(s)),quote(b.task(s)),item(b.prompt),item(b.aim_target(s,s.reach)),r.run.checkpoint.as_ref().map(|q|q.tick.to_string()).unwrap_or("null".into()),pilot::digest(b))
}
const HELP:&str=r#"{"ok":true,"protocol":2,"formats":["text","jsonl"],"commands":["state","inspect","visibility TARGET_PART [WIDTH HEIGHT]","step FRAMES W+shift [yaw pitch]","wait FRAMES","goto OBJECT [MAX_FRAMES]","run [MAX_FRAMES]","path OBJECT","replay TICK","events [FROM]","chapter INDEX","retry","reset","snapshot NEW.png","quit"],"buttons":["W","A","S","D","shift","space","Q","J","K","F","E","left","right","up","down","-"],"hz":60,"example":{"id":1,"cmd":"step","frames":20,"keys":["W","shift"],"dry_run":true},"schema":"specforge schema 2"}"#;

fn action(book:&Book,r:&mut Runtime,resources:&mut Resources,action:Action,dry:bool)->Result<String>{
    let mut detail=false;
    let mut offset=r.run.sim.log.len();
    let mut info=if dry{r#","dry_run":true"#.to_owned()}else{String::new()};
    let s=&r.project.scene;
    match action{
        Action::Help=>return Ok(HELP.into()),
        Action::State=>{},
        Action::Inspect=>detail=true,
        Action::Events(n)=>{
            if n>offset{return Err(fail("事件游标超出当前日志，请从 0 开始"))}
            offset=n;
        }
        Action::Reset=>{r.restart();offset=0;}
        Action::Retry=>{
            if r.run.checkpoint.is_none()||r.run.sim.phase==Phase::Won{r.restart()}else{r.run.retry(s)}
            offset=r.run.sim.log.len();
        }
        Action::Replay(tick)=>{
            r.seek(tick).map_err(fail)?;offset=0;
        }
        Action::Chapter(index)=>{
            if index==0||index>book.len(){return Err(fail("章节不存在，编号从 1 开始"))}
            let next=Runtime::load(book,index-1).map_err(fail)?;
            *r=next;*resources=Resources::default();detail=true;offset=0;
        }
        Action::Step{frames,mut input,repeat_delta}=>{
            for _ in 0..frames{
                if r.run.sim.phase!=Phase::Playing{break}
                r.run.step(s,input);r.run.sim.sounds.clear();
                if !repeat_delta{input.dx=0;input.dy=0;}
            }
        }
        Action::Path(id)=>{
            let j=s.item(&id).ok_or_else(||fail("对象不存在"))?;
            if s.items[j].kind==Kind::Timer{return Err(fail("计时器没有可寻路的目标位置"))}
            let b=&r.run.sim;
            let path=nav::path(&b.space(s),b.pos,b.entities[j].p,0.55,22000);
            info.push_str(&format!(r#","waypoints":[{}]"#,path.into_iter().map(vec3).collect::<Vec<_>>().join(",")));
        }
        Action::Go(id,limit)=>{
            let j=s.item(&id).ok_or_else(||fail("对象不存在"))?;
            if !r.run.sim.entities[j].active{return Err(fail("对象还未激活"))}
            let mut pilot=Pilot::default();
            for _ in 0..limit{
                if r.run.sim.entities[j].done||r.run.sim.phase!=Phase::Playing{break}
                let input=pilot.toward(s,&r.run.sim,j);r.run.step(s,input);r.run.sim.sounds.clear();
            }
            info.push_str(&format!(r#","reached":{}"#,r.run.sim.entities[j].done));
        }
        Action::Run(limit)=>{
            if s.route.is_empty(){return Err(fail("该章未声明 route"))}
            let mut pilot=Pilot::default();
            for _ in 0..limit{
                if r.run.sim.phase!=Phase::Playing{break}
                let Some(input)=pilot.next(s,&r.run.sim)else{break};
                r.run.step(s,input);r.run.sim.sounds.clear();
            }
            info.push_str(&format!(r#","reached":{}"#,r.run.sim.phase==Phase::Won));
        }
        Action::Visibility{target:id,w,h}=>{
            let target=Target::new(&r.project,&id).map_err(fail)?;
            if resources.visibility.is_none(){
                resources.visibility=Some(StaticScene::new(&r.project).map_err(fail)?);
            }
            let world=resources.visibility.as_ref().unwrap();
            let b=&r.run.sim;
            let camera=Camera::follow(s,b,w as f32/h as f32);
            let sample=target.sample(world,b,camera).map_err(fail)?;
            let shot=Camera::active_shot(b).map(|(i,_)|quote(&s.shots[i].id)).unwrap_or("null".into());
            let hit=sample.hit.map(|h|format!("{{{}}}",hit_fields(s,h))).unwrap_or("null".into());
            let screen=sample.screen.map(|[x,y]|format!("[{:.4},{:.4}]",x*w as f32/1600.,y*h as f32/900.))
                .unwrap_or("null".into());
            let part=&s.pieces[target.index];
            info.push_str(&format!(concat!(
                r#","visibility":{{"mode":"static_center","target":{},"target_line":{},"shot":{},"#,
                r#""eye":{},"position":{},"distance":{:.5},"viewport":[{},{}],"screen_px":{},"#,
                r#""in_frame":{},"occluded":{},"visible":{},"hit":{},"static_triangles":{}}}"#),
                quote(&id),part.line,shot,vec3(camera.eye),vec3(sample.center),sample.distance,w,h,screen,
                sample.in_frame,sample.hit.is_some(),sample.in_frame&&sample.hit.is_none(),hit,world.triangles()));
            return Ok(observation(r,false,offset,&info))
        }
        Action::Snapshot{path,w,h,clean}=>{
            let studio=&mut resources.studio;
            let path=Path::new(&path);
            if !path.extension().is_some_and(|v|v.eq_ignore_ascii_case("png")){return Err(fail("截图扩展名应为 .png"))}
            forge::fresh(path)?;
            if studio.is_none(){
                let mut a=Studio::new().map_err(|e|fail(&e))?;
                a.upload(r).map_err(|e|fail(&e))?;*studio=Some(a);
            }
            let a=studio.as_mut().unwrap();
            let hidden=r.hidden;r.hidden=clean;
            let draw=a.draw(r,w,h,None);r.hidden=hidden;draw.map_err(|e|fail(&e))?;
            let img=a.take(w,h).map_err(|e|fail(&e))?;
            forge::write(path,&img.png())?;
            info.push_str(&format!(r#","image":{},"render_device":{}"#,img.report(),quote(a.device_desc())));
        }
        Action::Quit=>unreachable!(),
    }
    r.started=r.run.sim.tick>0;
    Ok(observation(r,detail,offset,&info))
}

fn request(book:&Book,r:&mut Runtime,resources:&mut Resources,line:&str)->(String,bool){
    let mut id=None;
    let mut close=false;
    let result=protocol::parse(line,&mut id).and_then(|(cmd,dry)|{
        if matches!(cmd,Action::Quit){
            close=true;return Ok(closed(r))
        }
        // Only simulation commands can be speculative, so no resources, files
        // or renderer state are mutated when evaluating a candidate action.
        let old=dry.then(||(r.run.clone(),r.started));
        let result=action(book,r,resources,cmd,dry);
        if let Some((run,started))=old{r.run=run;r.started=started;}
        result
    });
    let mut response=result.unwrap_or_else(|e|e);
    if let Some(id)=id{response.insert_str(1,&format!(r#""id":{id},"#))}
    (response,close)
}
fn closed(r:&Runtime)->String{
    format!(r#"{{"ok":true,"closed":true,"tick":{}}}"#,r.run.sim.tick)
}
fn line(input:&mut impl BufRead)->stdio::Result<Option<Result<String>>>{
    // Bound the allocation even for a client that omits the line terminator.
    let mut bytes=Vec::new();
    let n=input.by_ref().take(4099).read_until(b'\n',&mut bytes)?;
    if n==0{return Ok(None)}
    if !bytes.ends_with(b"\n")&&n==4099{input.skip_until(b'\n')?;}
    if bytes.last()==Some(&b'\n'){bytes.pop();}
    if bytes.last()==Some(&b'\r'){bytes.pop();}
    Ok(Some(if bytes.len()>4096{Err(fail("单条动作超过 4 KiB"))}
        else{String::from_utf8(bytes).map_err(|_|fail("动作必须使用 UTF-8"))}))
}
pub fn run(args:&[String])->Result<String>{
    let book=forge::book_file(&args[1])?;
    let i=forge::chapter(args.get(2),&book)?;
    let mut r=Runtime::load(&book,i).map_err(fail)?;
    let mut resources=Resources::default();
    let mut out=stdio::stdout().lock();
    let mut input=stdio::stdin().lock();
    let ready=format!(r#","ready":true,"protocol":2,"content_id":"{:08x}","hz":60"#,book.content_id);
    writeln!(out,"{}",observation(&r,true,0,&ready)).map_err(io)?;out.flush().map_err(io)?;
    while let Some(cmd)=line(&mut input).map_err(io)?{
        let (response,done)=match cmd{
            Ok(text)=>request(&book,&mut r,&mut resources,&text),Err(e)=>(e,false)
        };
        if done{return Ok(response)}
        writeln!(out,"{response}").map_err(io)?;out.flush().map_err(io)?;
    }
    Ok(closed(&r))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{engine::{archive,book,spec::Scene},json};
    fn campaign()->Book{
        let source="spec 2\ntitle 演练\nspawn 0 -6 0\nnode mark relic 0 0 1.3\nnode end exit 0 8 1\non mark checkpoint\non mark+end win\nroute mark end";
        let scene=Scene::parse(source).unwrap();
        let tape=pilot::verify(&scene).unwrap().1;
        let block=archive::encode(source,&archive::Assets::default(),&tape).unwrap();
        Book::open(book::pack(&[block.clone(),block]).unwrap()).unwrap()
    }
    #[test]fn buttons_are_explicit(){
        assert_eq!(keys("w+shift+J").unwrap(),UP|SPRINT|FIRE);
        assert!(keys("admin").is_err());assert!(angle("nan").is_err())
    }
    #[test]fn preview_restores_every_state_including_checkpoints(){
        let book=campaign();let mut r=Runtime::load(&book,0).unwrap();let mut resources=Resources::default();
        let baseline=pilot::digest(&r.run.sim);
        let (out,close)=request(&book,&mut r,&mut resources,r#"{"id":"试\"走","cmd":"run","dry_run":true}"#);
        let msg=json::parse(out.as_bytes()).unwrap();
        assert!(!close);assert_eq!(msg.field("phase").unwrap().text().unwrap(),"won");
        assert_eq!(msg.field("id").unwrap().text().unwrap(),"试\"走");
        assert_eq!(pilot::digest(&r.run.sim),baseline);assert!(!r.started);assert!(r.run.checkpoint.is_none());
        let (out,_)=request(&book,&mut r,&mut resources,"run");
        assert!(out.contains("\"phase\":\"won\""));assert!(r.run.checkpoint.is_some());
        let (out,_)=request(&book,&mut r,&mut resources,r#"{"cmd":"chapter","chapter":2}"#);
        assert!(out.contains("\"chapter\":2"));assert_eq!(r.run.sim.tick,0);
    }
    #[test]fn errors_have_ids_and_never_tick(){
        let book=campaign();let mut r=Runtime::load(&book,0).unwrap();let mut resources=Resources::default();
        for cmd in [r#"{"id":2,"cmd":"step","frames":4,"keys":["Space"],"pitch":181}"#,
            r#"{"id":2,"cmd":"chapter","chapter":3}"#,r#"{"id":2,"cmd":"replay","tick":36000}"#,
            r#"{"id":2,"cmd":"path","target":"nope"}"#] {
            let (response,quit)=request(&book,&mut r,&mut resources,cmd);
            assert!(!quit);assert!(response.starts_with("{\"id\":2,\"ok\":false"),"{response}");
            assert_eq!(r.run.sim.tick,0);
        }
    }
    #[test]fn overlong_and_bad_utf8_requests_are_consumed_one_line_at_a_time(){
        let mut input=vec![b'x';10000];input.extend(b"\n\xff\nstate\r\n");
        let mut rd=&input[..];assert!(line(&mut rd).unwrap().unwrap().is_err());
        assert!(line(&mut rd).unwrap().unwrap().is_err());
        assert_eq!(line(&mut rd).unwrap().unwrap().unwrap(),"state");
        assert!(line(&mut rd).unwrap().is_none());
    }
}
