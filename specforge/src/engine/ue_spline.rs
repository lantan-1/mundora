// Copyright Epic Games, Inc. All Rights Reserved.
// Use of this file is governed by the Unreal Engine End User License Agreement in LICENSE.txt (https://www.unrealengine.com/eula), unless a custom license from Epic governs your use.
//! World-space linear and cubic paths. Arc length and distance-to-key table
//! follow FSplineCurves::GetSegmentLength and FSplineCurves::UpdateSpline in
//! Runtime/Engine/Private/Components/SplineComponent.cpp (5.9.0).
use super::{math::*,rig::Mode,ue_blend::Blend};
use std::sync::Arc;

const STEPS:usize=10;
const QUADRATURE:[(f32,f32);5]=[
    (0.,0.5688889),(-0.5384693,0.47862867),(0.5384693,0.47862867),
    (-0.90617985,0.23692688),(0.90617985,0.23692688),
];

#[derive(Debug,Clone,Copy)]
struct Segment {a:V,b:V,leave:V,arrive:V,linear:bool}
impl Segment {
    fn at(self,t:f32)->V{
        if t<=0.{return self.a}
        if t>=1.{return self.b}
        if self.linear{return self.a.lerp(self.b,t)}
        let t2=t*t;
        let t3=t*t2;
        self.a+(self.b-self.a)*(3.*t2-2.*t3)+self.leave*(t3-2.*t2+t)+self.arrive*(t3-t2)
    }
    fn derivative(self,t:f32)->V{
        if self.linear{return self.b-self.a}
        let q=((self.a-self.b)*2.+self.leave+self.arrive)*3.;
        let r=(self.b-self.a)*6.-self.leave*4.-self.arrive*2.;
        (q*t+r)*t+self.leave
    }
    fn length(self,t:f32)->f32{
        if self.linear{return (self.b-self.a).len()*t}
        let half=t*0.5;
        let mut length=0.;
        for (x,w) in QUADRATURE{length+=self.derivative(half*(1.+x)).len()*w;}
        length*half
    }
}

#[derive(Debug,Clone)]
pub struct Spline{
    pub id:String, pub closed:bool, pub linear:bool, pub length:f32,
    segments:Vec<Segment>, distances:Vec<f32>,
}
impl Spline{
    pub fn new(id:String,points:&[V],closed:bool,linear:bool)->Result<Self,&'static str>{
        let n=points.len();
        if !(2..=64).contains(&n)||closed&&n<3{return Err("开放样条需要 2 到 64 点，闭合样条至少 3 点")}
        if points.iter().any(|p|!p.finite()||p.arr().iter().any(|v|v.abs()>2048.)){
            return Err("样条坐标超出范围")
        }
        let count=n-usize::from(!closed);
        let tangent=|i:usize|{
            if !closed&&i==0{points[1]-points[0]}
            else if !closed&&i==n-1{points[n-1]-points[n-2]}
            else{(points[(i+1)%n]-points[(i+n-1)%n])*0.5}
        };
        let mut segments=Vec::with_capacity(count);
        let mut distances=Vec::with_capacity(count*STEPS+1);
        distances.push(0.);
        let mut length=0.;
        for i in 0..count{
            let j=(i+1)%n;
            let seg=Segment{a:points[i],b:points[j],leave:tangent(i),arrive:tangent(j),linear};
            if seg.a.dist(seg.b)<0.01{return Err("样条相邻点过近，闭合路径无需重复首点")}
            for step in 1..=STEPS{
                let distance=length+seg.length(step as f32/STEPS as f32);
                if distance<=*distances.last().unwrap(){
                    return Err("样条回折过急或相邻采样距离过小，无法建立递增弧长表")
                }
                distances.push(distance);
            }
            length=*distances.last().unwrap();
            segments.push(seg);
        }
        Ok(Self{id,closed,linear,length,segments,distances})
    }
    fn key(&self,progress:f32)->(usize,f32){
        if progress<=0.{return (0,0.)}
        if progress>=1.{return (self.segments.len()-1,1.)}
        let d=progress*self.length;
        let hi=self.distances.partition_point(|&x|x<d).clamp(1,self.distances.len()-1);
        let lo=hi-1;
        let u=(d-self.distances[lo])/(self.distances[hi]-self.distances[lo]);
        (lo/STEPS,((lo%STEPS) as f32+u)/STEPS as f32)
    }
    pub fn at(&self,progress:f32)->V{
        let (i,t)=self.key(progress);
        self.segments[i].at(t)
    }
    fn direction(&self,progress:f32)->V{
        let (i,t)=self.key(progress);
        let heading=self.segments[i].derivative(t).flat();
        if heading.len2()>1e-8{return heading}
        (self.at(progress+0.001)-self.at(progress-0.001)).flat()
    }
    pub fn point_count(&self)->usize{self.segments.len()+usize::from(!self.closed)}
}

#[derive(Debug,Clone)]
pub struct Travel{
    pub spline:Arc<Spline>, pub duration:f32, pub mode:Mode, pub blend:Blend, pub face:bool,
}
#[derive(Debug,Clone,Copy)]
pub struct TravelSample{pub offset:V,pub yaw:f32,pub progress:f32}
impl Travel {
    pub fn sample(&self,seconds:f32)->TravelSample{
        let phase=seconds.max(0.)/self.duration;
        let (u,reverse)=match self.mode{
            Mode::Once=>(phase.min(1.),false),
            Mode::Loop=>(phase.rem_euclid(1.),false),
            Mode::PingPong=>{
                let k=phase.rem_euclid(2.);
                if k>1.{(2.-k,true)}else{(k,false)}
            }
        };
        let progress=self.blend.at(u);
        let offset=self.spline.at(progress)-self.spline.at(0.);
        let yaw=if self.face{
            let d=self.spline.direction(progress);
            if d.len2()<1e-8{0.}else if reverse{(-d).az()}else{d.az()}
        }else{0.};
        TravelSample{offset,yaw,progress}
    }
}

#[derive(Debug,Clone)]
pub struct Rail{pub eye:Arc<Spline>,pub aim:Option<Arc<Spline>>}
impl Rail{
    pub fn at(&self,t:f32,target:V)->(V,V){
        (self.eye.at(t),self.aim.as_ref().map_or(target,|path|path.at(t)))
    }
    // Each reparameterization table interval maps distance to a linear
    // parameter, hence the difference of the two paths is piecewise cubic.
    // Bound the whole horizontal sight line, including between simulation ticks.
    pub fn clear(&self,target:V)->bool{
        let mut splits=Vec::new();
        for path in std::iter::once(&self.eye).chain(self.aim.iter()){
            splits.extend(path.distances.iter().map(|d|d/path.length));
        }
        splits.sort_by(f32::total_cmp);
        splits.dedup();
        let sight=|u:f32|{let (p,q)=self.at(u,target);(q-p).flat()};
        splits.windows(2).all(|s|{
            let (lo,hi)=(s[0],s[1]);
            let a=sight(lo);
            let d=sight(hi);
            let b=sight(mix(lo,hi,1./3.))*27.-a*8.-d;
            let c=sight(mix(lo,hi,2./3.))*27.-a-d*8.;
            clear_bezier([a,(b*2.-c)/18.,(c*2.-b)/18.,d],0)
        })
    }
}
fn clear_bezier(p:[V;4],depth:u8)->bool{
    let [a,b,c,d]=p;
    let min=a.min(b).min(c).min(d);
    let max=a.max(b).max(c).max(d);
    // Include a small margin for f32 rounding in the inverse length table.
    const EPS:f32=0.012;
    if O.max(min).min(max).len2()>EPS*EPS{return true}
    if a.len2()<=EPS*EPS||d.len2()<=EPS*EPS||depth==12{return false}
    let ab=(a+b)*0.5;let bc=(b+c)*0.5;let cd=(c+d)*0.5;
    let left=(ab+bc)*0.5;let right=(bc+cd)*0.5;let mid=(left+right)*0.5;
    clear_bezier([a,ab,left,mid],depth+1)&&clear_bezier([mid,right,cd,d],depth+1)
}

#[cfg(test)]
mod tests{
    use super::*;
    fn path(points:&[V],closed:bool,linear:bool)->Arc<Spline>{
        Arc::new(Spline::new("rail".into(),points,closed,linear).unwrap())
    }
    #[test]fn linear_motion_is_by_distance_not_point_number(){
        let p=path(&[O,X,X+Y*9.],false,true);
        assert_eq!(p.distances.len(),21);assert_eq!(p.length,10.);
        assert!(p.at(0.5).dist(X+Y*4.)<1e-6);
        assert_eq!(p.at(0.),O);assert_eq!(p.at(1.),X+Y*9.);
        let m=Travel{spline:p,mode:Mode::PingPong,face:true,duration:2.,blend:Blend::Linear};
        assert_eq!(m.sample(1.).offset,m.sample(3.).offset);
        assert!(m.sample(1.).yaw.abs()<1e-5);
        assert!((m.sample(3.).yaw.abs()-std::f32::consts::PI).abs()<1e-5);
    }
    #[test]fn cubic_length_matches_numerical_integration(){
        let s=path(&[O,v(4.,5.,2.),v(8.,3.,1.),v(12.,6.,0.)],false,false);
        let mut length=0f64;
        for seg in &s.segments{
            let mut old=seg.a;
            for i in 1..=4096{
                let p=seg.at(i as f32/4096.);length+=old.dist(p)as f64;old=p;
            }
        }
        assert!((s.length as f64-length).abs()<0.002,"{} {length}",s.length);
        let line=path(&[O,X*5.],false,false);
        assert!((line.length-5.).abs()<1e-5);
    }
    #[test]fn closed_curve_does_not_duplicate_the_seam(){
        let p=path(&[X,Y,-X,-Y],true,false);
        assert_eq!(p.point_count(),4);assert_eq!(p.at(0.),p.at(1.));
        assert_eq!(p.direction(0.),p.direction(1.));
        for (i,point) in [X,Y,-X,-Y].iter().enumerate(){assert!(p.at(i as f32*0.25).dist(*point)<1e-5);}
        assert!(Rail{eye:p,aim:None}.clear(O));
    }
    #[test]fn reject_degenerate_paths_and_hidden_sight_crossings(){
        assert!(Spline::new("p".into(),&[O,X,O],true,false).is_err());
        assert!(Spline::new("p".into(),&[O,X],true,true).is_err());
        assert!(Spline::new("p".into(),&[O,O],false,false).is_err());
        let eye=path(&[-X*100.,X*100.],false,true);
        let rail=Rail{eye:eye.clone(),aim:None};
        assert!(!rail.clear(X*9.123+Z*10.));
        assert!(rail.clear(X*9.123+Y*0.1));
        let aim=path(&[X*10.+Z,-X*8.+Z],false,false);
        assert!(!Rail{eye,aim:Some(aim)}.clear(O));
    }
}
