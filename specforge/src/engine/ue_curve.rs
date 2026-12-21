// Copyright Epic Games, Inc. All Rights Reserved.
// Use of this file is governed by the Unreal Engine End User License Agreement in LICENSE.txt (https://www.unrealengine.com/eula), unless a custom license from Epic governs your use.
//! Weighted FRichCurve segments for the shared CPU / WASM animation path.
//! Reference: Runtime/Engine/Private/Curves/CurveEvaluation.cpp,
//! WeightedEvalForTwoKeys, BezierToPower and SolveCubic.
use super::ue_anim::Key;

fn control(slope:f32, weight:Option<f32>, span:f32)->(f32,f32){
    let (sin,cos)=slope.atan().sin_cos();
    let length=weight.unwrap_or_else(||{
        let y=slope*span;
        (span*span+y*y).sqrt()*(1./3.)
    });
    (cos*length,sin*length)
}

// Solve in normalized time. Multiple Bézier parameters can hit the same
// time when the handles cross. UE selects the greatest valid parameter.
fn time_parameter(x1:f64,x2:f64,alpha:f64)->f64{
    let a=1.+3.*(x1-x2);
    let b=3.*(x2-2.*x1);
    let c=3.*x1;
    let value=|u:f64|((a*u+b)*u+c)*u-alpha;
    if a.abs()>1e-7*(1.+b.abs()+c.abs()){
        let quadratic=b/a;
        let linear=c/a;
        let constant=-alpha/a;
        let shift=quadratic/3.;
        let p=linear/3.-shift*shift;
        let q=shift*shift*shift-0.5*shift*linear+0.5*constant;
        let d=q*q+p*p*p;
        let candidate=if d>0.{
            let root=d.sqrt();
            (root-q).cbrt()-(root+q).cbrt()-shift
        }else if p<0.{
            let phi=(-q/(-p*p*p).sqrt()).clamp(-1.,1.).acos()/3.;
            let radius=2.*(-p).sqrt();
            let third=std::f64::consts::PI/3.;
            let mut best=-1f64;
            for u in [radius*phi.cos()-shift,-radius*(phi+third).cos()-shift,-radius*(phi-third).cos()-shift]{
                if (-1e-8..=1.00000001).contains(&u){best=best.max(u)}
            }
            best
        }else{-shift};
        if (-1e-8..=1.00000001).contains(&candidate) && value(candidate).abs()<1e-9{
            return candidate.clamp(0.,1.)
        }
    }
    // A time polynomial can be exactly linear or quadratic. Split at the
    // derivative roots and bracket from the right in ill-conditioned cases.
    let mut cuts=[0.,0.,0.,1.];
    let disc=b*b-3.*a*c;
    if disc>=0.{
        let q=-b-disc.sqrt().copysign(b);
        if a!=0.{cuts[1]=(q/(3.*a)).clamp(0.,1.)}
        if q!=0.{cuts[2]=(c/q).clamp(0.,1.)}
        if cuts[1]>cuts[2]{cuts.swap(1,2)}
    }
    for pair in cuts.windows(2).rev(){
        let (mut lo,mut hi)=(pair[0],pair[1]);
        let (left,right)=(value(lo),value(hi));
        if right.abs()<1e-12{return hi}
        if left.abs()<1e-12{return lo}
        if (left<0.)==(right<0.){continue}
        for _ in 0..48{
            let mid=(lo+hi)*0.5;
            if (value(mid)<0.)==(left<0.){lo=mid}else{hi=mid}
        }
        return (lo+hi)*0.5
    }
    // For extreme ratios, avoid cancellation of a+b+c at u=1.
    alpha
}

pub fn weighted(a:Key,b:Key,t:f32)->f32{
    if t<=a.time{return a.value}
    if t>=b.time{return b.value}
    let span=b.time-a.time;
    let alpha=(t-a.time)/span;
    let (dx,dy)=control(a.leave,a.leave_weight,span);
    let (ex,ey)=control(b.arrive,b.arrive_weight,span);
    let normalized=|time:f32|{
        let x=(time-a.time)/span;
        if x.is_finite(){x as f64}else{(time as f64-a.time as f64)/span as f64}
    };
    let u=time_parameter(normalized(a.time+dx),normalized(b.time-ex),alpha as f64);
    let v=1.-u;
    (v*v*v*a.value as f64 + 3.*v*v*u*(a.value+dy) as f64 +
        3.*v*u*u*(b.value-ey) as f64 + u*u*u*b.value as f64) as f32
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn normalized_time_handles_linear_quadratic_and_repeated_roots(){
        for i in 0..=100{
            let u=i as f64/100.;
            for (x1,x2,alpha) in [(1./3.,2./3.,u),(0.,1./3.,u*u),(0.,0.,u*u*u)]{
                assert!((time_parameter(x1,x2,alpha)-u).abs()<1e-6,"{x1} {x2} {u}");
            }
        }
        assert!((time_parameter(1.,0.,0.5)-0.5).abs()<1e-6);
    }

    #[test]
    fn crossed_handles_choose_the_rightmost_solution(){
        // x(u) = 10u³ - 15u² + 6u, with roots at 0.5 and 0.5 ± sqrt(0.15).
        let result=time_parameter(2.,-1.,0.5);
        assert!((result-(0.5+0.15f64.sqrt())).abs()<1e-9);
    }

    #[test]
    fn weighted_sides_are_independent_and_endpoints_stay_exact(){
        let a=Key{time:3.,value:1.,leave:2.,leave_weight:Some(0.5),..Key::default()};
        let b=Key{time:5.,value:8.,arrive:-1.,arrive_weight:Some(0.25),..Key::default()};
        assert_eq!(weighted(a,b,3.),1.);
        assert_eq!(weighted(a,b,5.),8.);
        let at=weighted(a,b,3.75);
        assert!((weighted(Key{arrive_weight:Some(0.),..a},Key{leave_weight:Some(99.),..b},3.75)-at).abs()<1e-6);
        assert!((weighted(Key{leave_weight:None,..a},b,3.75)-at).abs()>0.01);
        assert!((weighted(a,Key{arrive_weight:None,..b},3.75)-at).abs()>0.01);
    }
}
