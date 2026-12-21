//! Material sections must survive vertex splitting, deformation and archive loading.
use super::{architecture, archive::*, book::Book, geo::Geo, rig::*, sim::Sim, spec::Scene, ue_anim::Pose};
use crate::geometry::Mesh;

const LEVEL: &str = "spec 2
title 两面
spawn 0 0 0
asset sheet assets/sheet.obj
material gold FFB030 0.25 0.9 1
part first sheet 112233 -2 3 0 2 2 2 0 none
slot first 2 gold
part second sheet 445566 2 3 0 2 2 2 0 none
slot second 2 00C0D0
node finish exit 0 3 1
on finish win";

fn mesh() -> Mesh {
    let mut m = Mesh {
        points: vec![[0.,0.,0.], [1.,0.,0.], [1.,1.,0.], [0.,1.,0.]],
        triangles: vec![[0,1,2], [0,2,3]],
        index: vec![0,1,2,3],
        uv: vec![[0.,0.], [1.,0.], [1.,1.], [0.,1.]],
        normals: vec![[0.,0.,1.];4],
        slots: vec![],
    };
    m.assign_groups(&[0,2]).unwrap();
    m
}

fn assets() -> Assets {
    Assets { meshes: vec![mesh()], ..Assets::default() }
}

#[test]
fn section_splits_preserve_attributes_and_indices() {
    let mut m = mesh();
    m.check().unwrap();
    assert_eq!(m.used_slots(), [0,2]);
    assert_eq!(m.points.len(), 4);
    assert_eq!(m.index, [0,1,2,3,0,2]);
    assert_eq!(m.triangles, [[0,1,2],[4,5,3]]);
    for (a,b) in [(0,4),(2,5)] {
        assert_eq!(m.normals[a],m.normals[b]);
        assert_eq!(m.uv[a],m.uv[b]);
    }
    assert!(m.assign_groups(&[0]).is_err());
    assert!(m.assign_groups(&[0,256]).is_err());
    m.slots[4] = 1;
    assert!(m.check().is_err());
}

#[test]
fn section_colors_are_per_instance_and_survive_readback() {
    let a = assets();
    let data = encode(LEVEL,&a,&[]).unwrap();
    assert_eq!(&data[..8], b"SFR3\x03\0\0\0");
    let p = Book::open(data).unwrap().project(0).unwrap();
    assert_eq!(p.assets.meshes[0].slots, a.meshes[0].slots);
    let mut g = Geo::default();
    architecture::parts(&mut g,&p.scene,&p.assets,None,0.);
    g.validate().unwrap();
    assert_eq!(g.idx.len(),12);
    let colors = [[17,34,51],[255,176,48],[68,85,102],[0,192,208]];
    for (tri,rgb) in g.idx.chunks_exact(3).zip(colors) {
        for &idx in tri { assert_eq!(g.verts[idx as usize].color[..3],rgb); }
    }
    assert_eq!(g.verts[4].params,[64,230,32,0]);
    assert_eq!(p.assets.meshes[0].slots,[0,0,0,2,2,2]);
}

#[test]
fn section_skin_is_shared_by_position() {
    let mut a = assets();
    a.skins.insert(0,Skin {
        bones: vec![Bone {name:"Root".into(),parent:None,local:Pose::ID}],
        weights: vec![vec![(0,1.)];4],
    });
    let src = format!("{LEVEL}\ntrack first.Root z once linear 0:0 2:2");
    let p = Project::read(&encode(&src,&a,&[]).unwrap()).unwrap();
    let mut g = Geo::default();
    let sim = Sim::new(&p.scene);
    architecture::parts(&mut g,&p.scene,&p.assets,Some(&sim),1.);
    g.validate().unwrap();
    assert_eq!(g.verts.len(),6);
    assert_eq!(g.verts[0].p,g.verts[4].p);
    assert_eq!(g.verts[0].uv,g.verts[4].uv);
    assert_ne!(g.verts[0].color,g.verts[4].color);
    assert!((g.verts[0].p.z-p.scene.pieces[0].p.z-1.).abs()<1e-5);
}

#[test]
fn section_references_are_checked_against_actual_faces() {
    let src = LEVEL.replace("first 2 gold","first 1 gold");
    let scene = Scene::parse(&src).unwrap();
    let error = validate(&scene,&assets()).unwrap_err();
    assert_eq!((error.code,error.line),("E_SLOT",7));
    assert!(Project::read(&encode(&src,&assets(),&[]).unwrap()).is_err());
    for suffix in ["slot first 2 000000","slot first 256 gold","slot absent 0 gold",
                   "part block box 000000 1 2 0 1 1 1 0 none\nslot block 1 gold"] {
        assert!(Scene::parse(&format!("{LEVEL}\n{suffix}")).is_err());
    }
}

#[test]
fn corrupted_section_rejected_even_with_valid_checksum() {
    let mut data = encode(LEVEL,&assets(),&[]).unwrap();
    // Slot bytes are followed by skin, texture, tape counts and the CRC.
    let end = data.len()-4;
    data[end-12-6] = 2;
    let check = crc32(&data[..end]);
    data[end..].copy_from_slice(&check.to_le_bytes());
    assert!(matches!(Project::read(&data),Err("单个三角形跨越了不同材质槽")));
}

fn kinetic_level()->String{
    format!("{LEVEL}
track first z once linear 0:0 2:4
timer ring 0.5
timer turn 1.5
on ring play first
on ring paint first 2 46CCFE
on ring checkpoint
on turn play first
on turn paint first 2 gold
route ring turn finish")
}

#[test]
fn painted_tracks_are_reproducible_after_checkpoint_and_seek(){
    use super::{pilot::*,progress,runtime::Runtime,sim::Input};
    let src=kinetic_level();
    let s=Scene::parse(&src).unwrap();
    let a=assets();
    let (_,tape)=verify(&s).unwrap();
    let book=Book::open(encode(&src,&a,&tape).unwrap()).unwrap();
    let mut r=Runtime::load(&book,0).unwrap();
    let capture=|sim:&Sim|{
        let mut g=Geo::default();
        architecture::parts(&mut g,&s,&a,Some(sim),98.);
        g.validate().unwrap();
        assert_eq!(g.verts.len(),6);
        (g.verts[4].p.z,g.verts[4].color,g.verts[4].params)
    };
    let (rest,gold,params)=capture(&r.run.sim);
    assert_eq!(gold,[255,176,48,255]);
    r.seek(29).unwrap();assert_eq!(capture(&r.run.sim).0,rest);
    r.seek(30).unwrap();
    assert_eq!(r.run.sim.play_tick[&0],30);
    assert_eq!(capture(&r.run.sim),(rest,[70,204,254,255],[209,0,0,0]));
    let after_trigger=digest(&r.run.sim);
    let mut changed=r.run.sim.clone();changed.painted.clear();
    assert_ne!(after_trigger,digest(&changed));
    r.seek(60).unwrap();let (height,color,_)=capture(&r.run.sim);
    assert!((height-rest-1.).abs()<1e-5);
    assert_eq!(color,[70,204,254,255]);
    r.seek(90).unwrap();
    assert_eq!(r.run.sim.play_tick[&0],90);
    assert_eq!(capture(&r.run.sim),(rest,gold,params));
    assert_eq!(r.run.sim.log.iter().filter(|e|e.name=="paint").count(),2);
    r.run.retry(&s);
    assert_eq!(r.run.sim.tick,30);
    assert_eq!(capture(&r.run.sim).1,color);
    r.restart();
    // Start the real player clock without moving the character.
    for n in 0..60{
        r.advance(1./60.,Input::new(if n==0{super::sim::TURN_R}else{0}),0);
    }
    let save=progress::encode(&r,&book);
    let restored=progress::decode(&book,&save).unwrap();
    assert_eq!(restored.run.sim.play_tick[&0],30);
    assert_eq!(capture(&restored.run.sim).1,color);
    let mut static_geometry=Geo::default();
    architecture::parts(&mut static_geometry,&s,&a,None,0.);
    assert_eq!(static_geometry.verts.len(),6);
    assert_eq!(static_geometry.verts[4].color,[0,192,208,255]);
}

#[test]
fn visual_rules_require_real_parts_tracks_and_material_sections(){
    for suffix in ["on finish play first", "on finish play ghost", "on finish paint missing 2 gold",
                   "on finish paint first 256 gold","on finish paint first 1", "on finish paint first 1 ???",
                   "part rock1 rock AABBCC 2 0 0 1 1 1 0 none\non finish paint rock1 0 gold"]{
        assert!(Scene::parse(&format!("{LEVEL}\n{suffix}")).is_err(),"{suffix}");
    }
    let src=format!("{LEVEL}\non start paint first 1 gold");
    let s=Scene::parse(&src).unwrap();
    let e=validate(&s,&assets()).unwrap_err();
    assert_eq!(e.code,"E_SLOT");assert_eq!(e.line,src.lines().count());
    assert!(Project::read(&encode(&src,&assets(),&[]).unwrap()).is_err());
}

#[test]
fn paint_only_is_dynamic_and_uses_existing_uvs(){
    let src=format!("{LEVEL}\non start paint second 0 FF3377");
    let s=Scene::parse(&src).unwrap();
    let sim=Sim::new(&s);
    let mut g=Geo::default();
    architecture::parts(&mut g,&s,&assets(),Some(&sim),0.);
    assert_eq!(g.verts.len(),6);
    assert_eq!(g.verts[0].color,[255,51,119,255]);
    assert_eq!(g.verts[4].color,[0,192,208,255]);
    assert_eq!(g.verts[0].uv,g.verts[4].uv);
    assert_eq!(g.verts[0].p,g.verts[4].p);
}

#[test]
fn native_skinning_keeps_split_normals_signed_placement_and_paint_overrides() {
    use super::{math::*, spec::Material, ue_anim::Quat};
    let mut a=assets();
    a.meshes[0].normals[4]=[0.,1.,0.];
    a.skins.insert(0,Skin {
        bones:vec![
            Bone{name:"Root".into(),parent:None,local:Pose::ID},
            Bone{name:"Turn".into(),parent:Some(0),local:Pose{
                q:Quat::axis(X,0.25),p:v(1.5,0.25,-0.3),scale:v(1.5,0.7,2.)}},
        ],
        weights:vec![vec![(0,0.3),(1,0.7)];4],
    });
    let scene=Scene::parse("spec 2
title Native
spawn 0 0 0
asset sheet assets/Sheet.uasset
uepart first sheet 112233 20 30 50 0 30 0 2 -1 0.4
slot first 2 FF0000
track first.Turn yaw once linear 0:0 2:75
node finish exit 0 3 1
on finish win").unwrap();
    let mut sim=Sim::new(&scene);
    sim.painted.entry(0).or_default().insert(2,Material::flat(0x00ffff));
    let mut g=Geo::default();
    architecture::parts(&mut g,&scene,&a,Some(&sim),1.);
    let posed=a.skins[&0].deform(&a.meshes[0],&[&scene.tracks[0]],1.);
    let mut reference=Geo::default();
    let piece=&scene.pieces[0];
    reference.placed(&posed,piece.frame().compose(piece.source.unwrap()),piece.mat);
    assert_eq!(g.idx,reference.idx);
    assert_eq!(g.verts.len(),6);
    for (vertex,expected) in g.verts.iter().zip(reference.verts){
        assert!(vertex.p.dist(expected.p)<1e-6 && vertex.n.dist(expected.n)<1e-5);
        assert_eq!(vertex.uv,expected.uv);
    }
    assert_eq!(g.verts[0].p,g.verts[4].p);
    assert_ne!(g.verts[0].n,g.verts[4].n);
    assert_eq!(g.verts[0].color,[17,34,51,255]);
    assert_eq!(g.verts[4].color,[0,255,255,255]);
}
