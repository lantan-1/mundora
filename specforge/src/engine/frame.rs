//! Camera, lighting and render pass uniforms. All targets use the same binary layout.
use super::{math::*,sim::*,spec::*};
#[derive(Copy,Clone,Debug)]
pub struct Camera{pub eye:V,pub dir:V,pub side:V,pub up:V,pub mat:Mat,pub tan:f32,pub aspect:f32}
impl Camera{
 pub fn look(eye:V,at:V,fov:f32,aspect:f32)->Self{
  let dir=(at-eye).norm();let side=dir.cross(Z).norm();let up=side.cross(dir);
  let mat=mul(&perspective(fov,aspect,0.09,640.),&view(eye,dir,Z));
  Self{eye,dir,side,up,mat,tan:(fov*0.5).tan(),aspect}
 }
 pub fn active_shot(b:&Sim)->Option<(usize,u32)>{
  if b.phase==Phase::Playing{b.shot}else{None}
 }
 pub fn follow(s:&Scene,b:&Sim,aspect:f32)->Self{
   if let Some((i,start))=Self::active_shot(b){
    let point=s.shots[i].sample(b.tick-start);
    return Self::look(point.eye,point.at,point.fov,aspect)
   }
  let (sp,cp)=b.pitch.sin_cos();let side=right(b.yaw);
  let center=b.pos+Z*(1.46-b.landing*0.37);
  let target=center+side*(s.arm*0.078);
  let dir=forward(b.yaw)*cp-Z*sp;
  let free=b.space(s);let turn=free.follow_camera(center,super::ue_math::arm(center,dir,s.arm,target-center));
  let eye=turn+Z*(b.hurt as f32*0.002*(b.tick as f32*3.1).sin());
  let fov=s.fov+(b.burst as f32/39.*std::f32::consts::PI).sin()*0.14+(b.dash as f32/13.)*0.11+((b.vel.flat().len()/s.speed)-1.).clamp(0.,0.5)*0.065;
  Self::look(eye,eye+dir,fov,aspect)
 }
 pub fn screen(&self,p:V)->Option<[f32;2]>{
  let q=clip(&self.mat,p);if q[3]<0.04{return None}Some([800.+q[0]/q[3]*800.,450.-q[1]/q[3]*450.])
 }
}
pub fn uniforms(s:&Scene,b:&Sim,cam:&Camera,w:usize,h:usize,t:f32)->[f32;128]{
 let mut data=[0.;128];data[..16].copy_from_slice(&cam.mat);
 let axis=s.sun;let r=36.;let target=cam.eye+cam.dir.flat().norm()*15.;
 let rot=view(O,-axis,Z);let p=clip(&rot,target);let step=r*2./2048.;
 let x=v(rot[0],rot[4],rot[8]);let y=v(rot[1],rot[5],rot[9]);
 let target=target+x*((p[0]/step).round()*step-p[0])+y*((p[1]/step).round()*step-p[1]);
 let sun=mul(&ortho(r,1.,355.),&view(target+axis*177.,-axis,Z));
 data[16..32].copy_from_slice(&sun);
 let mut set=|i:usize,c:V,p:f32|{data[32+i*4..36+i*4].copy_from_slice(&[c.x,c.y,c.z,p])};
 let (sky,base,light,power,ambient,mist,water)=match s.sky{
  Sky::Day=>(v(0.037,0.255,0.65),v(0.56,0.81,0.98),v(1.,0.89,0.72),1.80,v(0.32,0.435,0.61),v(0.43,0.64,0.88),v(0.024,0.225,0.30)),
  Sky::Dusk=>(v(0.07,0.091,0.305),v(1.0,0.51,0.26),v(1.,0.545,0.209),2.38,v(0.387,0.32,0.49),v(0.81,0.427,0.323),v(0.043,0.113,0.23)),
  Sky::Night=>(v(0.004,0.012,0.061),v(0.107,0.215,0.43),v(0.46,0.68,1.),0.97,v(0.12,0.21,0.407),v(0.065,0.17,0.325),v(0.003,0.075,0.122)),
  Sky::Dawn=>(v(0.042,0.217,0.44),v(1.,0.751,0.56),v(1.,0.756,0.465),2.27,v(0.36,0.389,0.537),v(0.596,0.59,0.68),v(0.013,0.215,0.263))
 };
 let n=(s.sky==Sky::Night)as u8 as f32;let cloud=1.-0.46*s.weather;
 set(0,cam.eye,t);set(1,s.sun,s.fog);set(2,cam.dir,s.exposure);
 set(3,cam.side,cam.aspect*cam.tan);set(4,cam.up,cam.tan);
 set(5,sky*cloud,s.weather);set(6,base*cloud,n);set(7,light,power*cloud);
 set(8,ambient,s.sea);set(9,water,0.);set(10,b.pos,b.hurt as f32/21.);
 set(11,v(w as f32,h as f32,1./w as f32),1./h as f32);
 set(12,mist*cloud,if matches!(s.biome,Biome::Meadow|Biome::Isles){1.}else{0.});
 // Native CSM. The near tile shares the far light's depth range and axes.
 // Map far NDC to a 24 m square centred six metres ahead, snapped to texels.
 let center=clip(&sun,cam.eye+cam.dir*6.);
 let snap=|x:f32| (x*3.*1024.).round()/1024.;
 set(13,v(snap(center[0]),snap(center[1]),3.),0.);
 // Native post pass: 0 legacy, 1 contact occlusion, 2 contact + diffuse bounce.
 set(14,v(2.,0.,0.),0.);
 // Local diagnostic only. 1/2 override roughness, 3/4 override metallic.
 set(15,v(0.,0.,0.),0.);
 let mut lamps=vec![];
 for(i,q)in b.entities.iter().enumerate(){if !q.active||q.done{continue}
  let m=match s.items[i].kind{Kind::Exit|Kind::Relay|Kind::Pad|Kind::Camp=>(s.accent,5.,4.3),Kind::Fire=>(0xff4015,4.,5.),Kind::Relic=>(0xffb63e,4.,3.1),Kind::Warden|Kind::Drone|Kind::Boss=>(0xff3812,3.,2.8),_=>continue};
  lamps.push((q.p+Z*1.26,m.1,m.0,m.2));
 }
 for p in &s.pieces{if p.shape=="lantern"||p.shape=="brazier"{lamps.push((p.p+Z*p.size.z*0.72,4.2,p.mat.color,3.8))}}
 if b.attack>8{lamps.push((b.pos+Z*1.2+forward(b.face),4.,s.accent,6.));}
 lamps.sort_by(|a,b|(a.0-cam.eye).len2().total_cmp(&(b.0-cam.eye).len2()));
 for(i,(p,r,c,e))in lamps.into_iter().take(4).enumerate(){set(16+i,p,r);set(20+i,rgb(c),e);}
 data
}

#[cfg(test)]
mod camera_tests{
    use super::*;
    use crate::engine::pilot;
    const SCENE:&str="spec 2
title 回声
brief 等待钟声
world meadow 36 0 -3
spawn 0 0 0
shot rise 2 cubic -2 -10 1 0 5 1 60 2 -10 5 0 5 5 40
timer beat 0.5
timer finish 3
on beat shot rise
on beat task 守住海门
on beat checkpoint
on finish win
route beat finish";

    #[test]
    fn near_shadow_cascade_tracks_camera_on_texel_grid(){
        let s=Scene::parse(SCENE).unwrap();
        let (run,_)=pilot::verify(&s).unwrap();
        for eye in [v(2.,-6.,3.),v(-31.,25.,7.)]{
            let cam=Camera::look(eye,O,0.8,1.8);
            let frame=uniforms(&s,&run.sim,&cam,1280,720,0.);
            let light:Mat=frame[16..32].try_into().unwrap();
            let p=clip(&light,eye+cam.dir*6.);
            assert_eq!(frame[86],3.);
            for i in 0..2 {
                assert_eq!((frame[84+i]*1024.).fract(),0.);
                assert!((p[i]*frame[86]-frame[84+i]).abs()<=0.00049);
            }
        }
    }

    #[test]
    fn camera_and_objective_follow_the_tape_and_control_returns_immediately(){
        let s=Scene::parse(SCENE).unwrap();
        let (won,tape)=pilot::verify(&s).unwrap();
        assert_eq!(won.sim.phase,Phase::Won);
        assert_eq!(won.sim.task(&s),"守住海门");
        assert_eq!(won.sim.log.iter().find(|e|e.name=="shot_end").unwrap().tick,150);
        assert_eq!(pilot::replay(&s,&tape[..29]).sim.task(&s),"等待钟声");
        let mut run=pilot::replay(&s,&tape[..30]);
        assert_eq!(run.sim.shot,Some((0,30)));
        let sample=|sim:&Sim|Camera::follow(&s,sim,16./9.);
        assert_eq!(sample(&run.sim).eye,v(-2.,-10.,1.));
        for _ in 0..119{run.step(&s,Input::default());}
        assert!((sample(&run.sim).eye-v(2.,-10.,5.)).len()<1e-5);
        run.step(&s,Input::default());
        assert!(run.sim.shot.is_none());
        run.retry(&s);
        assert_eq!(run.sim.shot,Some((0,30)));
        run.step(&s,Input::new(USE));assert!(run.sim.shot.is_some());
        run.step(&s,Input::new(UP));assert!(run.sim.shot.is_none());
        assert!(run.sim.pos.y>0.);
        assert_eq!(run.sim.log.iter().filter(|e|e.name=="shot_skip").count(),1);
    }
    #[test]
    fn reject_vertical_path_unknown_shots_and_ill_formed_cameras(){
        for body in [
            "shot rise 2 cubic 0 0 1 0 0 10 60",
            "shot rise 2 linear 0 0 1 0 2 1 60 0 0 1 0 -2 4 40",
            "shot rise 2 quadratic 0 0 1 0 3 10 60",
            "shot rise 0 linear 0 0 1 0 3 10 60",
            "shot rise 2 linear 0 0 1 0 3 10 0",
            "shot rise 2 linear 0 0 1 0 3 10 60 1 2 3",
            "shot other 2 linear 0 0 1 0 3 10 60",
            "shot beat 2 linear 0 0 1 0 3 10 60",
        ]{
            assert!(Scene::parse(&SCENE.replace(SCENE.lines().nth(5).unwrap(),body)).is_err(),"{body}");
        }
    }
}

