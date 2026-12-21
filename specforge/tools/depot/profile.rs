// CPU-only probe of dynamic mesh construction. Excludes the renderer, GPU and window.
#![allow(dead_code)]
#[path="../../src/geometry.rs"] mod geometry;
#[path="../../src/engine/mod.rs"] mod engine;
use engine::{architecture,book::Book,geo::Geo,sim::Run};
use std::{fs,hint::black_box,time::Instant,hash::{Hash,Hasher,DefaultHasher}};
fn main(){
    let book=Book::open(fs::read(std::env::args_os().nth(1).unwrap()).unwrap()).unwrap();
    let p=book.project(0).unwrap();
    let run=Run::new(&p.scene);
    if std::env::args().any(|s|s=="--compare"){
        use engine::math::V;
        let tracks=p.scene.tracks.iter().collect::<Vec<_>>();
        let (&k,skin)=p.assets.skins.first_key_value().unwrap();
        let mesh=&p.assets.meshes[k];
        let (mut dp,mut dn)=(0f32,0f32);
        for tick in 0..=120 {
            let time=tick as f32/60.;
            let reference=skin.deform(mesh,&tracks,time);
            let pose=skin.pose(&tracks,time);
            for (i,&j) in mesh.index.iter().enumerate(){
                let j=j as usize;
                let (point,normal)=pose.vertex(j,V::from(mesh.points[j]),V::from(mesh.normals[i]));
                assert!(point.finite() && normal.finite());
                dp=dp.max(point.dist(V::from(reference.points[j])));
                dn=dn.max(normal.dist(V::from(reference.normals[i])));
            }
        }
        assert!(dp<0.001 && dn<0.00001);
        println!(r#"{{"poses":121,"vertex_instances_per_pose":{},"max_position_error_cm":{dp},"max_normal_error":{dn}}}"#,mesh.index.len());
        return
    }
    let mut geo=Geo::default();
    let mut sig=DefaultHasher::new();
    println!("iteration,build_ms,triangles");
    for tick in 0..144{
        let start=Instant::now();
        geo.clear();
        architecture::parts(&mut geo,&p.scene,&p.assets,Some(&run.sim),tick as f32/60.);
        let ms=start.elapsed().as_secs_f64()*1000.;
        black_box(&geo);
        assert_eq!(geo.idx.len()/3,59492);
        if tick>=24{println!("{tick},{ms:.6},{}",geo.idx.len()/3);}
        if tick%12==0{
            geo.idx.hash(&mut sig);
            for v in &geo.verts{
                v.p.arr().map(f32::to_bits).hash(&mut sig);v.n.arr().map(f32::to_bits).hash(&mut sig);
                v.uv.map(f32::to_bits).hash(&mut sig);v.color.hash(&mut sig);v.params.hash(&mut sig);
            }
        }
    }
    eprintln!("{:08x} {:016x}",book.content_id,sig.finish());
}
