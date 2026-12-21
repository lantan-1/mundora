//! Synthetic editor LOD. No editor installation or sample files required.
use super::*;
use crate::engine::{architecture,archive::{self,Assets,Project},geo::Geo,sim::Sim};

fn ints(out:&mut Vec<u8>,values:&[i32]){
    for &value in values {out.extend(value.to_le_bytes());}
}
fn flags(out:&mut Vec<u8>){
    ints(out,&[0]); out.push(3); ints(out,&[1,1]);
}
fn clothing(out:&mut Vec<u8>){
    out.extend(u16::MAX.to_le_bytes());
    out.extend([0;16]);
    ints(out,&[-1]);
}

// The first section owns the second index span. Both sections use local
// bone zero, but those two zeros refer to different bones in the skeleton.
fn fixture()->Vec<u8>{
    let mut out=vec![0,0];
    ints(&mut out,&[2]);
    for section in 0..2i32 {
        out.extend([0,0]);
        out.extend((1+2*section as u16).to_le_bytes());
        ints(&mut out,&[3-3*section,1]);
        flags(&mut out);
        ints(&mut out,&[3*section,3]);
        for (x,y) in [(0f32,0f32),(1.,0.),(0.,1.)] {
            let start=out.len();
            for f in [x+2.*section as f32,y,0.] {out.extend(f.to_le_bytes());}
            out.extend([0;24]);
            for f in [0f32,0.,1.,1.,x,y] {out.extend(f.to_le_bytes());}
            out.extend([0;28]);
            out.extend([0;24]);
            out.push(255);
            out.extend([0;11]);
            assert_eq!(out.len()-start,124);
        }
        ints(&mut out,&[0,1]);
        out.extend((section as u16).to_le_bytes());
        ints(&mut out,&[3,1,0]);
        clothing(&mut out);
        ints(&mut out,&[1,0,1,1]); // overlap 0 -> [1]
        ints(&mut out,&[0,-1,section+7,-1]);
    }
    ints(&mut out,&[2]);
    for original in [7,8] {
        ints(&mut out,&[original]);
        out.extend([0,0]);
        flags(&mut out);
        ints(&mut out,&[0,-1]);
        clothing(&mut out);
    }
    ints(&mut out,&[6,3,4,5,0,1,2,2]);
    out.extend([0,0,1,0]);
    ints(&mut out,&[0,0,6]);
    out
}

fn decode(bytes:&[u8])->Res<Lod>{
    let bones=vec![
        Bone{name:"Root".into(),parent:None,local:Pose::ID},
        Bone{name:"Tip".into(),parent:Some(0),local:Pose::ID},
    ];
    let mut c=Cursor{buf:bytes,pos:0};
    let lod=read_lod(&mut c,bones,4,&["Source".into()],Layout::MINIMAL)?;
    assert_eq!(c.pos,bytes.len());
    Ok(lod)
}

#[test]
fn rejects_unknown_header(){
    for n in [0,4,32,4096]{assert!(parse(&vec![0;n]).is_err());}
}

#[test]
fn section_ranges_and_local_bones_survive_import(){
    let Lod{mesh:m,skin,sections,..}=decode(&fixture()).unwrap();
    assert_eq!(m.used_slots(),[1,3]);
    assert_eq!(m.slots,[1,1,1,3,3,3]);
    assert_eq!(m.triangles,[[3,4,5],[0,1,2]]);
    for (i,s) in sections.iter().enumerate(){
        assert_eq!(s.base_index,3*(1-i));
        assert_eq!(s.base_vertex,3*i);
        assert_eq!(s.original,i as i32+7);
        assert_eq!(s.overlaps,1);
        assert_eq!(s.bone_map,[i as u16]);
        assert!(s.flags.cast_shadow && s.flags.ray_tracing);
        for list in &skin.weights[i*3..i*3+3]{assert_eq!(list,&[(i as u16,1.)]);}
    }
}

const SCENE:&str="spec 2
title 双面风标
spawn 0 -5 0
asset sailRig ue/Fixture.uasset
part leftRig sailRig 101010 -2 0 =1 3 1 1 0 none
slot leftRig 1 11AAFF
slot leftRig 3 EA5511
track leftRig.Tip z once linear 0:0 1:2
part rightRig sailRig 121212 2 0 =1 3 1 1 0 none
slot rightRig 1 778899
slot rightRig 3 3311EE
node end exit 0 4 1
on end win";

#[test]
fn cooked_sections_preserve_per_instance_color_and_deformation(){
    let Lod{mesh,skin,..}=decode(&fixture()).unwrap();
    let a=Assets{meshes:vec![mesh],skins:[(0,skin)].into(),..Assets::default()};
    let bytes=archive::encode(SCENE,&a,&[]).unwrap();
    assert_eq!(&bytes[..8],b"SFR3\x03\0\0\0");
    let p=Project::read(&bytes).unwrap();
    assert_eq!(p.assets.meshes[0].slots,a.meshes[0].slots);
    assert_eq!(p.assets.skins[&0].weights,a.skins[&0].weights);
    let sim=Sim::new(&p.scene);
    let draw=|state:Option<&Sim>,time|{
        let mut g=Geo::default();
        architecture::parts(&mut g,&p.scene,&p.assets,state,time);
        g.validate().unwrap();
        assert_eq!(g.idx,[3,4,5,0,1,2]);
        g
    };
    let rest=draw(Some(&sim),0.);
    let animated=draw(Some(&sim),1.);
    let other=draw(None,1.);
    for i in 0..6 {
        let a=&rest.verts[i];
        let b=&animated.verts[i];
        let delta=if i<3{0.}else{2.};
        assert!((b.p.z-a.p.z-delta).abs()<1e-5);
        assert_eq!(a.uv,b.uv);
        assert_eq!(a.uv,other.verts[i].uv);
        assert_eq!(b.color,if i<3{[17,170,255,255]}else{[234,85,17,255]});
        assert_eq!(other.verts[i].color,if i<3{[119,136,153,255]}else{[51,17,238,255]});
    }
    let invalid=SCENE.replace("slot rightRig 1","slot rightRig 2");
    assert!(Project::read(&archive::encode(&invalid,&a,&[]).unwrap()).is_err());
}

#[test]
fn every_truncated_lod_is_rejected(){
    let data=fixture();
    for end in 0..data.len(){assert!(decode(&data[..end]).is_err(),"prefix length {end}");}
}

#[test]
fn reject_invalid_local_and_global_bone_indices(){
    let mut bad=fixture();
    let vertex=6+2+2+8+13+8;
    bad[vertex+88]=1;
    assert_eq!(decode(&bad).unwrap_err(),"节内骨骼索引越界");
    bad[vertex+88]=0;
    bad[vertex+3*124+8]=2;
    assert_eq!(decode(&bad).unwrap_err(),"节骨骼映射超出参考骨架");
}

#[test]
fn reject_cross_section_references_and_over_budget_tables(){
    let original=fixture();
    let mut bad=original.clone();
    let i=bad.len()-(24+8+12);
    bad[i]=2;
    assert_eq!(decode(&bad).unwrap_err(),"三角形顶点超出所属节");
    for (offset,value) in [(2,1025i32),(10,1),(10,6),(14,400001),(31,1),(35,300001)]{
        let mut bad=original.clone();
        bad[offset..offset+4].copy_from_slice(&value.to_le_bytes());
        assert!(decode(&bad).is_err(),"offset {offset}, value {value}");
    }
}

#[test]
fn user_data_is_keyed_by_source_id_and_shared_by_its_chunks(){
    let mut sections=decode(&fixture()).unwrap().sections;
    assert!(sections.iter().all(|s|s.from_user));
    sections[1].original=sections[0].original;
    sections[1].material=sections[0].material;
    sections[1].parent=0;
    let mut bytes=vec![];
    ints(&mut bytes,&[2]);
    // Stale settings are retained by UE even when the LOD no longer uses them.
    for (key,disabled) in [(8,1),(7,0)]{
        ints(&mut bytes,&[key]);
        bytes.extend([0,0]);
        ints(&mut bytes,&[1]);
        bytes.push(2);
        ints(&mut bytes,&[0,0,disabled,3]);
        clothing(&mut bytes);
    }
    apply_user_data(&mut Cursor{buf:&bytes,pos:0},&mut sections).unwrap();
    for s in sections {
        assert!(!s.flags.cast_shadow && !s.flags.ray_tracing);
        assert!(s.flags.recompute_tangent);
        assert_eq!((s.flags.mask,s.generate_to),(2,3));
    }
}

#[test]
fn imported_source_points_are_distinct_from_render_vertices(){
    let mut data=fixture();
    let count=data.len()-12;
    data.truncate(count);
    ints(&mut data,&[1,0,0,4,11,0,6]);
    let lod=decode(&data).unwrap();
    assert_eq!(lod.active,[0,1]);
    assert_eq!(lod.sources.len(),1);
    assert_eq!((lod.sources[0].vertices,lod.sources[0].first),(4,11));
    assert_eq!(lod.mesh.points.len(),6);
    data[count+16..count+20].copy_from_slice(&i32::MAX.to_le_bytes());
    assert!(decode(&data).is_err());
}

#[test]
fn custom_stream_weights_keep_low_bits_and_exact_byte_conversion() {
    let mut indices=[0;12];
    indices[0]=13;indices[11]=2;
    let mut full=[0u8;24];
    full[0..2].copy_from_slice(&1u16.to_le_bytes());
    full[22..24].copy_from_slice(&65534u16.to_le_bytes());
    let modern=Layout{ue5:1010,main:90,release:47,branch:124};
    let list=read_weights(&mut Cursor{buf:&full,pos:0},modern,indices).unwrap();
    assert_eq!(list,[(13,1./65535.),(2,65534./65535.)]);
    assert_eq!(list[0].1+list[1].1,1.);
    for n in 0..24 {
        assert!(read_weights(&mut Cursor{buf:&full[..n],pos:0},modern,indices).is_err());
    }
    let legacy=Layout{main:89,..modern};
    for byte in 1..=255u8 {
        let mut buf=[0;12];buf[0]=byte;
        let list=read_weights(&mut Cursor{buf:&buf,pos:0},legacy,indices).unwrap();
        assert_eq!(list,[(13,byte as f32/255.)]);
    }
}

