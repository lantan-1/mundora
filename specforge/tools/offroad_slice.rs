// Local licensed acceptance only. Build with rustc --edition 2021 tools/offroad_slice.rs.
// Inputs: M61 SFR3, scene text, output SFR3. Assembled_M64 is a virtual asset key.
// All additions are original geometry in the source rig's bind space (centimetres).
#![allow(dead_code)]
#[path="../src/geometry.rs"] mod geometry;
#[path="../src/engine/mod.rs"] mod engine;
use engine::{archive::{self,Project},book::Book,geo::Geo,math::*,pilot,rig::Skin,spec::{Material as M,Scene}};
use std::{f32::consts::TAU,fs,ops::Range};

// A 4 m square of original concrete plates with chamfers, fasteners and aggregate.
fn paving()->Vec<u8>{
    let mut tex=Vec::with_capacity(archive::PIXELS);
    for y in 0..512u32 {for x in 0..512u32 {
        let dx=(x%256).min(255-x%256);
        let dy=(y%256).min(255-y%256);
        let seam=dx.min(dy);
        let r2=dx.abs_diff(14).pow(2)+dy.abs_diff(14).pow(2);
        let noise=|step:u32| (hash(x/step+512*(y/step))%31)as i32-15;
        let grain=noise(1)+noise(4)/2+noise(16)/3+noise(256);
        let tone=match (seam,r2){
            (0..=1,_)=>83,(2..=3,_)=>155,(4,_)=>242,
            (_,0..=9)=>105,(_,10..=21)=>232,(_,22..=30)=>82,_=>201,
        };
        let c=(tone+grain).clamp(0,255) as u8;
        tex.extend_from_slice(&[c,c,c,255]);
    }}
    tex
}

// The offline builder uses the low colour byte to carry the destination slot.
fn body() -> Geo {
    let [steel,paint,dark,glass,rim,head,tail,ivory,chrome]=[0,3,4,5,6,7,8,9,10].map(M::flat);
    let mut g=Geo::default();
    // Original curved shell. The source skeletal mesh remains preserved in the
    // package, while this replacement is a self-authored presentation body.
    g.ellipsoid(Transform::at(v(8.,0.,92.),0.),v(190.,88.,39.),48,paint);
    g.ellipsoid(Transform::at(v(8.,0.,71.),0.),v(183.,80.,18.),36,dark);
    g.ellipsoid(Transform::at(v(116.,0.,119.),0.),v(98.,82.,25.),40,paint);
    g.ellipsoid(Transform::at(v(-42.,0.,158.),0.),v(104.,66.,49.),40,paint);
    // Wheel arches are rounded fenders, with a dark inner lip and chrome edge.
    for x in [138.,-136.] {for side in [-1.,1.] {
        let p=v(x,side*84.,89.);
        g.torus(Transform::axis(p,Y),47.,8.,40,10,paint);
        g.torus(Transform::axis(p+Y*side*5.,Y),46.,3.2,40,8,dark);
        g.torus(Transform::axis(p+Y*side*8.,Y),31.,1.6,32,6,chrome);
    }}
    // Panoramic side glazing and windshield. Pillars stay separate so the
    // glass silhouette remains readable at the acceptance camera.
    for side in [-1.,1.] {
        let y=side*64.;
        g.face(v(43.,y,145.),v(43.,y,185.),v(-69.,y,187.),v(-95.,y,147.),glass);
        g.beam(v(43.,side*67.,143.),v(43.,side*67.,190.),5.,4.,dark);
        g.beam(v(-8.,side*67.,146.),v(-8.,side*67.,188.),4.,4.,dark);
        g.beam(v(-69.,side*67.,145.),v(-69.,side*67.,187.),5.,4.,dark);
        g.block(v(-22.,side*70.,139.),v(86.,5.,4.),0.,paint);
        g.block(v(-22.,side*73.,137.),v(86.,3.,3.),0.,ivory);
        g.block(v(-22.,side*76.,142.),v(18.,4.,5.),0.,dark);
        g.beam(v(4.,side*75.,117.),v(4.,side*75.,151.),4.,4.,dark);
    }
    g.face(v(75.,-61.,145.),v(75.,61.,145.),v(43.,59.,188.),v(43.,-59.,188.),glass);
    g.face(v(-91.,61.,146.),v(-91.,-61.,146.),v(-67.,-59.,188.),v(-67.,59.,188.),glass);
    // Hood ridge, rally stripes and roof beacon.
    g.block(v(112.,0.,143.),v(118.,166.,5.),0.,paint);
    for y in [-25.,25.] {g.block(v(113.,y,146.),v(122.,12.,2.4),0.,ivory);}
    g.block(v(-28.,0.,210.),v(115.,22.,5.),0.,dark);
    for x in [-72.,-36.,0.,36.,72.] {g.block(v(x,0.,214.),v(22.,20.,4.),0.,ivory);}
    // Front grille, bumper and lamps.
    g.block(v(202.,0.,84.),v(8.,116.,29.),0.,dark);
    for y in (-50..=50).step_by(10) {g.block(v(207.,y as f32,94.),v(5.,4.,28.),0.,steel);}
    g.block(v(211.,0.,58.),v(11.,150.,13.),0.,chrome);
    for side in [-1.,1.] {
        g.orb(v(207.,side*61.,111.),v(12.,9.,12.),24,head);
        g.orb(v(-193.,side*63.,105.),v(8.,7.,9.),20,tail);
        g.block(v(198.,side*84.,85.),v(21.,10.,23.),0.,paint);
        g.block(v(-187.,side*82.,79.),v(18.,8.,18.),0.,paint);
        g.beam(v(86.,side*91.,73.),v(-110.,side*91.,73.),5.,4.,steel);
    }
    // Rock sliders, door handles and mirrors add a readable lower silhouette.
    for side in [-1.,1.] {
        g.beam(v(70.,side*90.,59.),v(-120.,side*90.,59.),7.,7.,steel);
        g.block(v(-8.,side*70.,145.),v(18.,5.,4.),0.,chrome);
        g.orb(v(48.,side*73.,171.),v(8.,5.,5.),16,dark);
    }
    g.block(v(-184.,0.,65.),v(26.,145.,14.),0.,dark);
    g.block(v(201.,0.,65.),v(26.,145.,14.),0.,dark);
    g.validate().unwrap();
    g
}

fn wheel(p:V) -> Geo {
    let mut g=Geo::default();
    let [rubber,rim,steel,paint]=[4,6,0,3].map(M::flat);
    let side=Y*p.y.signum();
    let r=p.z-3.;
    g.pole(p-Y*19.,p+Y*19.,r,r,40,rubber);
    for i in 0..32 {
        let (s,c)=(i as f32*TAU/32.).sin_cos();
        let n=v(c,0.,s);
        let center=p+n*(r+1.);
        g.cube(Transform{p:center,x:Y,y:n.cross(Y),z:n},v(41.,6.,4.),rubber);
    }
    let face=p+side*19.;
    g.pole(face,face+side*2.,29.,29.,32,steel);
    g.torus(Transform::axis(face+side*2.,side),28.,2.4,32,6,rim);
    for i in 0..8 {
        let (s,c)=(i as f32*TAU/8.).sin_cos();
        let n=v(c,0.,s);
        let center=face+side*3.;
        g.beam(center+n*6.,center+n*27.,5.,4.,rim);
        g.pole(center+n*10.,center+n*10.+side*3.,1.7,1.7,6,rubber);
    }
    g.pole(face,face+side*7.,8.,7.,12,paint);
    g
}

fn attach(m:&mut geometry::Mesh,skin:&mut Skin,bone:usize,g:Geo)->Range<usize>{
    g.validate().unwrap();
    let base=m.index.len() as u32;
    let start=m.points.len();
    for v in g.verts {
        m.index.push(m.points.len() as u32);
        m.points.push(v.p.arr());
        m.normals.push(v.n.arr());
        m.uv.push(v.uv);
        m.slots.push(v.color[2] as u16);
        skin.weights.push(vec![(bone as u16,1.)]);
    }
    for t in g.idx.chunks_exact(3){m.triangles.push([base+t[0],base+t[1],base+t[2]]);}
    start..m.points.len()
}

fn main(){
    let args:Vec<_>=std::env::args_os().collect();
    assert_eq!(args.len(),4,"offroad_slice M61.sfp fourcubes.game game.sfp");
    let Project{scene:old,mut assets,..}=Project::read(&fs::read(&args[1]).unwrap()).unwrap();
    let src=fs::read_to_string(&args[2]).unwrap();
    let scene=Scene::parse(&src).unwrap();
    assert_eq!((scene.assets.len(),old.assets.len()),(4,4));
    for i in [0,1,3]{assert_eq!(scene.assets[i].path,old.assets[i].path)}
    assert_eq!(old.assets[2].path,"project/OffroadCar/SKM_Offroad.uasset");
    let baseline=scene.assets[2].path==old.assets[2].path;
    if !baseline {assert_eq!(scene.assets[2].path,"project/OffroadCar/Assembled_M64.uasset");}
    assert_eq!(scene.textures.len(),1);
    assert_eq!(scene.textures[0].path,"project/M64/Apron.rgba");
    assets.textures=vec![paving()];
    let m=&mut assets.meshes[2];
    let skin=assets.skins.get_mut(&2).unwrap();
    let bind=skin.component_pose(&[],0.);
    let source=m.points.len();
    assert_eq!((source,m.triangles.len(),skin.bones.len(),m.slots_count()),(35788,52620,46,3));
    let mut parts=vec![("source",0..source,true)];
    for name in ["OffroadCar","VisWheel_FR","VisWheel_FL","VisWheel_BR","VisWheel_BL"]{
        if baseline {break}
        let j=skin.bones.iter().position(|b|b.name==name).expect(name);
        let p=bind[j].p;
        let g=if name=="OffroadCar"{body()}else{wheel(p)};
        parts.push((name,attach(m,skin,j,g),name.starts_with("VisWheel_F")));
    }
    skin.check(m).unwrap();
    let (_,tape)=pilot::verify(&scene).unwrap();
    let bytes=archive::encode(&src,&assets,&tape).unwrap();
    let book=Book::open(bytes.clone()).unwrap();
    let project=book.project(0).unwrap();
    let m=&project.assets.meshes[2];
    let skin=&project.assets.skins[&2];
    let tracks=project.scene.tracks.iter().collect::<Vec<_>>();
    let a=skin.deform(m,&tracks,0.);
    let b=skin.deform(m,&tracks,1.);
    let mut stats=vec![];
    for (name,range,moves) in parts {
        let delta=range.clone().map(|i|V::from(a.points[i]).dist(V::from(b.points[i]))).fold(0f32,f32::max);
        let low=range.flat_map(|i|[a.points[i][2],b.points[i][2]]).fold(f32::INFINITY,f32::min);
        eprintln!("{name}: max travel {delta} cm, low {low} cm");
        assert!(if moves{delta>1.}else{delta<0.001});
        if name.starts_with("VisWheel_"){assert!(low.abs()<1.0)}
        stats.push(format!(r#""{name}":{{"max_travel_cm":{delta},"min_z_cm":{low}}}"#));
    }
    fs::write(&args[3],bytes).unwrap();
    println!(r#"{{"content_id":"{:08x}","replay_ticks":{},"source_triangles":52620,"assembled_triangles":{},"bones":{},"slots":{},"pose_0_to_1s":{{{}}}}}"#,book.content_id,tape.len(),m.triangles.len(),skin.bones.len(),m.slots_count(),stats.join(","));
}
