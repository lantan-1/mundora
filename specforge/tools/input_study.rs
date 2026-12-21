//! Host-side fixed-step input study for the visual slice.
//! This records Runtime-consumed input masks and pointer deltas. It is
//! deterministic evidence for the scripted path and never claims human feel.
#![allow(dead_code)]
#[path="../src/geometry.rs"] mod geometry;
#[path="../src/engine/mod.rs"] mod engine;
use engine::{book::{Book,MAX_BOOK},runtime::Runtime,sim::{Input,UP,JUMP,TURN_R}};
use std::{env,fs,path::PathBuf};

fn main()->Result<(),Box<dyn std::error::Error>>{
    let args:Vec<_>=env::args_os().collect();
    if args.len()!=3{eprintln!("input_study game.sfp output_dir");std::process::exit(2)}
    let book=Book::open(fs::read(&args[1])?.into_iter().take(MAX_BOOK+1).collect())?;
    let mut run=Runtime::load(&book,0)?;
    let out=PathBuf::from(&args[2]);fs::create_dir_all(&out)?;
    let mut csv=String::from("content_id,focus_epoch,tick,action,input_bits,drag_dx,response\n");
    let mut events=0usize;let mut yaw=0f32;let mut max_yaw=0f32;
    for frame in 0..96usize{
        let input=if frame<12{Input{bits:UP|JUMP,dx:0,dy:0}}
            else if frame<36{Input::new(UP)}
            else if frame<48{Input::new(UP|TURN_R)}
            else if frame<72{Input{bits:UP|JUMP,dx:960,dy:0}}
            else{Input{bits:UP,dx:-720,dy:0}};
        run.advance_observed(1./60.,input,0,|tick,kind,_raw,response|{
            let _=std::fmt::Write::write_fmt(&mut csv,format_args!("{:08x},0,{tick},{kind},{},{},{response:.8}\n",book.content_id,input.bits,input.dx));
            events+=1;
            if kind=="drag_rad"{yaw+=response;max_yaw=max_yaw.max(response.abs());}
        });
    }
    fs::write(out.join("actions.csv"),&csv)?;
    let has=|name:&str|csv.lines().any(|l|l.split(',').nth(3)==Some(name));
    let summary=format!(r#"{{"content_id":"{:08x}","script":"UP+JUMP,UP+TURN_R,UP+JUMP+right_drag,UP+left_drag","frames":96,"events":{},"w_forward":"{}","space_jump":"{}","turn_key":"{}","right_drag":"{}","max_abs_drag_rad":{:.8},"meaningful_response":{},"human_feel":"unverified","software_rendering_function_only":true}}"#,
        book.content_id,events,has("forward_m"),has("jump_m"),has("drag_rad"),has("drag_rad"),max_yaw,max_yaw>=0.02);
    fs::write(out.join("input-study-summary.json"),summary)?;
    println!("{}",fs::read_to_string(out.join("input-study-summary.json"))?);
    Ok(())
}
