//! Static center-ray acceptance on the recorded input tape. Replays once per chapter.
use super::{annotated, asset_error, book_file, chapter, dimensions, invalid, take_value};
use crate::{
    diagnostic, quote, Result,
    engine::{book::Book, frame::Camera, sim::Run, spec::Scene},
    visibility::{hit_fields, origin, Hit, StaticScene, Target},
};

struct Request<'a> {
    target: &'a str,
    shot: Option<&'a str>,
    from: usize,
    to: usize,
    step: usize,
    size: (usize, usize),
    strict: bool,
}

#[derive(Clone, Copy)]
struct Blocked {
    tick: usize,
    shot: (usize, u32),
    hit: Hit,
    distance: f32,
}

impl Blocked {
    fn fields(self, scene: &Scene) -> String {
        format!(r#""tick":{},"shot":{},"shot_start":{},"distance":{:.4},{}"#,
            self.tick, quote(&scene.shots[self.shot.0].id), self.shot.1, self.distance, hit_fields(scene,self.hit))
    }
}

fn reference(id: &str, message: &str) -> String {
    diagnostic("E_REFERENCE", 0, &format!("{message} · {id}"), "检查本章 part、shot 或 railshot 的标识符")
}

fn scan(book: &Book, level: usize, request: &Request) -> Result<String> {
    let project = book.project(level).map_err(asset_error)?;
    let scene = &project.scene;
    let target = Target::new(&project, request.target).map_err(|e|reference(request.target,e))?;
    let line = scene.pieces[target.index].line;
    let selected = request.shot.map(|id| {
        scene.shots.iter().position(|s| s.id == id).ok_or_else(||reference(id,"指定分镜不存在"))
    }).transpose()?;
    let from = request.from;
    let end = request.to.min(project.tape.len());
    let step = request.step;
    if step == 0 { return Err(invalid("occlusion STEP 必须大于零")); }
    if from > end { return Err(invalid("FROM 不得大于 TO 或回放末帧")); }
    let (w,h) = request.size;
    let world = StaticScene::new(&project).map_err(asset_error)?;
    let mut blocked = vec![];
    let mut samples = 0;
    let mut outside = 0;
    let mut skipped = 0;
    let mut other = 0;
    let mut run = Run::new(scene);
    let mut cursor = 0;
    for tick in (from..=end).step_by(step) {
        // Keep the same input order and sound draining as pilot::replay.
        for &input in &project.tape[cursor..tick] {
            run.step(scene, input);
            run.sim.sounds.clear();
        }
        cursor = tick;
        let Some(shot) = Camera::active_shot(&run.sim) else { skipped += 1; continue };
        if selected.is_some_and(|n| n != shot.0) { other += 1; continue; }
        let camera = Camera::follow(scene,&run.sim,w as f32/h as f32);
        let sample = target.sample(&world, &run.sim, camera).map_err(|e|diagnostic(
            "E_VISIBILITY",line,&format!("{} 第 {tick} 帧 · {e}",request.target),"检查目标位姿、门状态和镜头坐标"))?;
        samples += 1;
        if !sample.in_frame { outside += 1; }
        if let Some(hit) = sample.hit {
            blocked.push(Blocked { tick, shot, hit, distance: sample.distance });
        }
    }
    let target_id = quote(request.target);
    let filter = request.shot.map(quote).unwrap_or_else(||"null".into());
    if request.strict && samples == 0 {
        let mut e = diagnostic("E_NO_SHOT",line,"未采到任何有效分镜帧，无法验收遮挡",
                               "确认本章回放触发了分镜，检查 --shot 名称和分镜持续时间");
        e.insert_str(1,&format!(r#""target":{target_id},"shot":{filter},"target_line":{line},"#));
        return Err(e);
    }

    let mut ranges = vec![];
    let mut i = 0;
    while i < blocked.len() {
        let first = blocked[i];
        let mut j = i + 1;
        while j < blocked.len() && blocked[j].tick - blocked[j-1].tick == step
              && blocked[j].shot == first.shot && blocked[j].hit.source == first.hit.source { j += 1; }
        let start = first.tick;
        let stop = blocked[j-1].tick;
        let fields = first.fields(scene);
        let range = format!(r#""from":{start},"to":{stop},"samples":{},{}"#,j-i,fields);
        if request.strict {
            let (kind,name,blocker_line) = origin(scene,first.hit.source);
            let mut e = diagnostic("E_OCCLUSION",blocker_line,
                &format!("{} 的中心视线在第 {start} 到 {stop} 帧被 {} 遮挡",request.target,name.unwrap_or(kind)),
                "调整该分镜的机位或静态布景，用 occlusion 命令查看全部阻挡帧");
            e.insert_str(1,&format!(r#""target":{target_id},"target_line":{line},"blocked_samples":{},{range},"#,blocked.len()));
            return Err(e);
        }
        ranges.push(format!("{{{range}}}"));
        i = j;
    }
    let rows = blocked.iter().map(|b|format!("{{{}}}",b.fields(scene))).collect::<Vec<_>>().join(",");
    Ok(format!(concat!(r#"{{"ok":true,"chapter":{},"target":{},"target_line":{},"shot_filter":{},"#,
        r#""from":{},"to":{},"step":{},"viewport":[{},{}],"checked":{},"samples":{},"shot_samples":{},"#,
        r#""skipped_non_shot":{},"skipped_other_shot":{},"offscreen_samples":{},"static_triangles":{},"#,
        r#""blocked_samples":{},"blocked_ranges":[{}],"blocked":[{}]}}"#),
        level+1,target_id,line,filter,from,end,step,w,h,samples>0,samples,samples,
        skipped,other,outside,world.triangles(),blocked.len(),ranges.join(","),rows))
}

pub(super) fn strict(book: &Book, target: &str, shot: Option<&str>, size: (usize,usize)) -> Result<Vec<String>> {
    let request = Request { target, shot, from:0, to:usize::MAX, step:1, size, strict:true };
    (0..book.len()).map(|i|scan(book,i,&request).map_err(|e|annotated(e,i))).collect()
}

pub fn command(args: &[String]) -> Result<String> {
    let mut rest = args[4..].to_vec();
    let shot = take_value(&mut rest,"--shot")?;
    let size = take_value(&mut rest,"--size")?;
    let size = if size.is_some() { dimensions(size.as_ref())? } else { (1600,900) };
    if rest.len()>3 { return Err(invalid("occlusion GAME.sfp CHAPTER TARGET [FROM TO STEP] [--shot ID] [--size WIDTHxHEIGHT]")); }
    let number = |i: usize, name: &str, default: usize| -> Result<usize> {
        rest.get(i).map_or(Ok(default),|v|v.parse::<usize>().map_err(|_|invalid(&format!("{name} 必须是非负整数"))))
    };
    let request = Request { target:&args[3], shot:shot.as_deref(), from:number(0,"FROM",0)?,
        to:number(1,"TO",usize::MAX)?, step:number(2,"STEP",15)?, size, strict:false };
    let book = book_file(&args[1])?;
    let level = chapter(args.get(2),&book)?;
    scan(&book,level,&request).map_err(|e|annotated(e,level))
}
