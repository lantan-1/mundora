//! Text-facing spline declarations, prop motion and camera rails.
use super::*;
use crate::engine::{rig::Mode,ue_blend::Blend,ue_spline::{Rail,Spline,Travel}};
use std::sync::Arc;

fn blend(name:&str,line:usize)->R<Blend>{
    Blend::parse(name).ok_or_else(||err("E_SPLINE_BLEND",line,"未知的样条缓动","使用 linear 或 schema 2 的 camera_blends"))
}

impl Scene {
    fn spline_ref(&self,id:&str,line:usize)->R<Arc<Spline>>{
        self.splines.get(id).cloned().ok_or_else(||err("E_REFERENCE",line,format!("样条 {id} 未声明"),"先声明 spline，再引用其名称"))
    }

    pub(super) fn add_spline(&mut self,r:&Row)->R<()>{
        let f=&r.t;
        let bad=||r.invalid("spline 名称 open|closed linear|cubic X1 Y1 Z1 X2 Y2 Z2 ...");
        if !(10..=196).contains(&f.len())||(f.len()-4)%3!=0{return Err(bad())}
        if self.splines.len()>=64{return Err(err("E_BUDGET",r.l,"样条数量超过限制","每章最多 64 条样条"))}
        let closed=match f[2]{"open"=>false,"closed"=>true,_=>return Err(bad())};
        let linear=match f[3]{"linear"=>true,"cubic"=>false,_=>return Err(bad())};
        let mut points=vec![];
        for i in (4..f.len()).step_by(3){points.push(r.xy(i)?+Z*r.f(i+2,-2048.,2048.)?);}
        let path=Spline::new(f[1].to_owned(),&points,closed,linear)
            .map_err(|e|err("E_SPLINE",r.l,e,"调整控制点间距，开放路径至少两点，闭合路径至少三点"))?;
        self.splines.insert(path.id.clone(),Arc::new(path));
        Ok(())
    }

    pub(super) fn add_travel(&mut self,r:&Row)->R<()>{
        let syntax="travel 部件 样条 秒数 once|loop|pingpong 缓动 fixed|face";
        r.count(7,syntax)?;
        let f=&r.t;
        let i=self.pieces.iter().position(|p|p.id==f[1]).ok_or_else(||err("E_REFERENCE",r.l,"样条移动目标不存在","先声明目标部件"))?;
        if self.pieces[i].solid!=Solid::None{
            return Err(err("E_TRACK_SOLID",r.l,"样条移动不能驱动静态碰撞体","把装饰部件设为 none，碰撞体单独建模"))
        }
        if self.travel.contains_key(&i){return Err(err("E_TRAVEL",r.l,"同一部件的移动路径重复","每个部件只能有一条 travel"))}
        if self.travel.len()>=256{return Err(err("E_BUDGET",r.l,"移动路径数量超限","每章最多 256 个 travel 实例"))}
        let spline=self.spline_ref(f[2],r.l)?;
        let duration=r.f(3,1./60.,3600.)?;
        let mode=match f[4]{"once"=>Mode::Once,"loop"=>Mode::Loop,"pingpong"=>Mode::PingPong,_=>return Err(r.invalid(syntax))};
        let blend=blend(f[5],r.l)?;
        let face=match f[6]{"fixed"=>false,"face"=>true,_=>return Err(r.invalid(syntax))};
        self.travel.insert(i,Travel{spline,duration,mode,blend,face});
        Ok(())
    }

    pub(super) fn add_railshot(&mut self,r:&Row)->R<()>{
        let f=&r.t;
        if !(7..=10).contains(&f.len()){
            return Err(r.invalid("railshot 名称 秒数 缓动 机位样条 [目标样条 或 目标X 目标Y 目标Z] 视场角 [结束视场角]"))
        }
        if self.shots.len()>=64{return Err(err("E_BUDGET",r.l,"分镜数量过多","每章最多 64 个镜头"))}
        let ticks=(r.f(2,0.1,30.)?*60.).round() as u32;
        let blend=blend(f[3],r.l)?;
        let eye=self.spline_ref(f[4],r.l)?;
        let (aim,target,j)=if f.len()<=8{(Some(self.spline_ref(f[5],r.l)?),O,6)}
            else{(None,r.xy(5)?+Z*r.f(7,-2048.,2048.)?,8)};
        let rail=Rail{eye,aim};
        let start_fov=r.f(j,10.,125.)?.to_radians();
        let end_fov=if f.len()>j+1{r.f(j+1,10.,125.)?.to_radians()}else{start_fov};
        if !rail.clear(target){return Err(err("E_SHOT",r.l,"轨道镜头可能穿过目标或进入垂直视角","拉开机位与目标的水平间距，检查整个样条路径"))}
        let frame=|t,fov|{let(eye,at)=rail.at(t,target);Viewpoint{eye,at,fov}};
        let from=frame(0.,start_fov);
        let to=frame(1.,end_fov);
        self.shots.push(Shot{id:f[1].into(),ticks,blend,from,to,rail:Some(rail)});
        Ok(())
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::engine::{architecture,archive::Assets,frame::Camera,geo::Geo,pilot,sim::{Input,UP}};

    const SCENE:&str="spec 2
title 航线
world meadow 40 0 -3
spawn 0 -9 0
part ship box A928E2 -4 1 =2 2 2 2 0 none
spline water open linear -4 1 2 -3 1 2 4 1 2
spline fly open cubic -5 -9 3 0 -6 6 6 -5 3
travel ship water 2 once linear fixed
railshot reveal 2 linear fly water 62 44
timer bell 0.5
timer end 3
on bell play ship
on bell shot reveal
on bell checkpoint
on end win
route bell end";

    #[test]
    fn only_travel_makes_a_part_dynamic_and_restart_restores_camera(){
        let s=Scene::parse(SCENE).unwrap();
        let (_,tape)=pilot::verify(&s).unwrap();
        let mut run=pilot::replay(&s,&tape[..30]);
        let camera=|state:&crate::engine::sim::Sim|Camera::follow(&s,state,16./9.);
        let mut geo=Geo::default();
        architecture::parts(&mut geo,&s,&Assets::default(),None,0.);
        assert!(geo.verts.is_empty());
        assert_eq!(camera(&run.sim).eye,v(-5.,-9.,3.));
        assert_eq!(run.sim.play_tick.get(&0),Some(&30));
        for _ in 0..60{run.step(&s,Input::default());}
        architecture::parts(&mut geo,&s,&Assets::default(),Some(&run.sim),run.sim.time());
        assert_eq!(geo.verts.len(),24);
        assert!(geo.verts.iter().all(|v|(v.p.x.abs()-1.).abs()<1e-5));
        assert!(camera(&run.sim).eye.z>5.);
        run.step(&s,Input::new(UP));
        assert!(run.sim.shot.is_none());
        assert_eq!(run.sim.play_tick.get(&0),Some(&30));
        run.retry(&s);
        assert_eq!(camera(&run.sim).eye,v(-5.,-9.,3.));
        assert_eq!(run.sim.tick,30);
        assert_eq!(s.shots[0].sample(119).eye,v(6.,-5.,3.));
    }
    #[test]
    fn fixed_target_is_constant_and_fov_tracks_distance(){
        let s=Scene::parse(&SCENE.replace("fly water 62 44","fly 1 4 3 62 44")).unwrap();
        let clip=&s.shots[0];
        for n in 0..120{
            let camera=clip.sample(n);
            assert_eq!(camera.at,v(1.,4.,3.));
            assert!((camera.fov.to_degrees()-(62.-18.*n as f32/119.)).abs()<1e-4);
        }
    }
    #[test]
    fn invalid_movement_is_rejected_before_cooking(){
        for (old,new,code) in [
            ("fly water 62","fly fly 62","E_SHOT"),("fly water 62","fly missing 62","E_REFERENCE"),
            ("spline fly","spline water","E_ID"),("2 2 2 0 none","2 2 2 0 box","E_TRACK_SOLID"),
            ("once linear fixed","once linear fixed\ntravel ship water 1 loop cubic face","E_TRAVEL"),
            ("open linear -4","open other -4","E_SYNTAX"),("once linear fixed","once imaginary face","E_SPLINE_BLEND"),
            ("travel ship water 2","travel ship water 0","E_RANGE"),("fly water 62","fly water 7","E_RANGE"),
        ]{
            let err=Scene::parse(&SCENE.replace(old,new)).unwrap_err();
            assert_eq!(err.code,code,"{old} => {new}");
            assert!(err.line>0);
        }
        for cmd in ["spline","travel","railshot","railshot view 2 cubic fly","spline p open cubic 1 2"]{
            assert!(Scene::parse(&format!("{SCENE}\n{cmd}")).is_err());
        }
    }
}
