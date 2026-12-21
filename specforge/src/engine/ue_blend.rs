// Copyright Epic Games, Inc. All Rights Reserved.
// Use of this file is governed by the Unreal Engine End User License Agreement in LICENSE.txt (https://www.unrealengine.com/eula), unless a custom license from Epic governs your use.
//! Scalar FAlphaBlend::AlphaToBlendOption on normalized playback times.
//! UE 5.9.0, Runtime/Engine/Private/AlphaBlend.cpp and
//! Runtime/Core/Public/Math/UnrealMathUtility.h. No UCurveFloat object lookup.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Blend {
    Linear, Sinusoidal, Cubic, HermiteCubic,
    QuadraticInOut, CubicInOut, QuarticInOut, QuinticInOut,
    CircularIn, CircularOut, CircularInOut, ExpIn, ExpOut, ExpInOut,
}
pub const BLENDS: &[(&str,Blend)] = &[
    ("linear",Blend::Linear), ("sinusoidal",Blend::Sinusoidal),
    ("cubic",Blend::Cubic), ("hermite",Blend::HermiteCubic),
    ("quad_io",Blend::QuadraticInOut), ("cubic_io",Blend::CubicInOut),
    ("quart_io",Blend::QuarticInOut), ("quint_io",Blend::QuinticInOut),
    ("circular_in",Blend::CircularIn), ("circular_out",Blend::CircularOut),
    ("circular_io",Blend::CircularInOut), ("exp_in",Blend::ExpIn),
    ("exp_out",Blend::ExpOut), ("exp_io",Blend::ExpInOut),
];
impl Blend {
    pub fn parse(name:&str)->Option<Self>{
        BLENDS.iter().find(|(k,_)|*k==name).map(|(_,b)|*b)
    }
    pub fn at(self,alpha:f32)->f32{
        let t=alpha.clamp(0.,1.);
        fn split(t:f32,enter:impl Fn(f32)->f32,leave:impl Fn(f32)->f32)->f32{
            if t<0.5 {enter(t*2.)*0.5} else {leave(t*2.-1.)*0.5+0.5}
        }
        fn circular_in(t:f32)->f32{1.-(1.-t*t).sqrt()}
        fn circular_out(t:f32)->f32{(1.-(t-1.)*(t-1.)).sqrt()}
        fn exp_in(t:f32)->f32{if t==0.{0.}else{(10.*(t-1.)).exp2()}}
        fn exp_out(t:f32)->f32{if t==1.{1.}else{1.-(-10.*t).exp2()}}
        let power=|n|split(t,|u|u.powi(n),|u|1.-(1.-u).powi(n));
        use std::f32::consts::{PI,FRAC_PI_2};
        match self{
            Self::Linear=>t,
            Self::Sinusoidal=>((t*PI-FRAC_PI_2).sin()+1.)*0.5,
            Self::Cubic=>-2.*t*t*t+3.*t*t,
            Self::HermiteCubic=>t*t*(3.-2.*t),
            Self::QuadraticInOut=>power(2),
            Self::CubicInOut=>power(3),
            Self::QuarticInOut=>power(4),
            Self::QuinticInOut=>power(5),
            Self::CircularIn=>circular_in(t),
            Self::CircularOut=>circular_out(t),
            Self::CircularInOut=>split(t,circular_in,circular_out),
            Self::ExpIn=>exp_in(t),
            Self::ExpOut=>exp_out(t),
            Self::ExpInOut=>split(t,exp_in,exp_out),
        }.clamp(0.,1.)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn every_non_custom_mode_is_bounded_and_monotone(){
        for &(name,mode)in BLENDS{
            assert_eq!(Blend::parse(name),Some(mode));
            assert_eq!(mode.at(-1.),0.);assert_eq!(mode.at(2.),1.);
            let mut previous=0.;
            for k in 0..=1000{
                let v=mode.at(k as f32*0.001);
                assert!((previous..=1.).contains(&v),"{name}: {previous} to {v}");
                previous=v;
            }
        }
        assert_eq!(Blend::parse("custom"),None);
    }
    #[test]
    fn alpha_blend_reference_values(){
        for (mode,want) in [(Blend::Cubic,0.15625),(Blend::HermiteCubic,0.15625),
            (Blend::QuadraticInOut,0.125),(Blend::CubicInOut,0.0625),
            (Blend::QuarticInOut,0.03125),(Blend::QuinticInOut,0.015625),
            (Blend::Sinusoidal,0.14644661),(Blend::CircularInOut,0.06698730),
            (Blend::ExpInOut,0.015625)]{
            assert!((mode.at(0.25)-want).abs()<0.000001);
            assert!((mode.at(0.75)-1.+want).abs()<0.000001);
        }
        assert_eq!(Blend::ExpIn.at(0.5),0.03125);
        assert_eq!(Blend::ExpOut.at(0.5),0.96875);
    }
}
