//! Compare native and WebAssembly simulations without allocating scene geometry.
#![allow(dead_code)]
#[path="../../src/engine/mod.rs"] mod engine;
#[path="../../src/geometry.rs"] mod geometry;

use engine::{book::Book,pilot,sim::Run};
use std::cell::RefCell;
thread_local! { static TRACE: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) }; }

fn record() -> Vec<u32> {
    let book = Book::open(include_bytes!(env!("SF_TRACE_BOOK")).to_vec()).unwrap();
    let mut out = vec![];
    for chapter in 0..book.len() {
        let p = book.project(chapter).unwrap();
        let mut run = Run::new(&p.scene);
        for input in p.tape {
            run.step(&p.scene,input);
            let s = &mut run.sim;
            s.sounds.clear();
            out.extend([chapter as u32+1,s.tick,pilot::digest(s),s.entities.len() as u32]);
            out.extend([s.pos.x,s.pos.y,s.pos.z,s.vel.x,s.vel.y,s.vel.z,s.yaw,s.hp,s.energy,s.stamina].map(f32::to_bits));
            for q in &s.entities { out.extend([q.p.x.to_bits(),q.p.y.to_bits(),q.hp.to_bits()]); }
        }
    }
    out
}

#[no_mangle] pub extern "C" fn trace() -> usize {
    TRACE.with_borrow_mut(|trace| { *trace=record(); trace.as_ptr() as usize })
}
#[no_mangle] pub extern "C" fn words() -> usize { TRACE.with_borrow(|t| t.len()) }

#[cfg(not(target_arch="wasm32"))]
fn main() {
    let bytes:Vec<_> = record().into_iter().flat_map(u32::to_le_bytes).collect();
    std::fs::write(std::env::args_os().nth(1).unwrap(),bytes).unwrap();
}
