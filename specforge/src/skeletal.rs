// Copyright Epic Games, Inc. All Rights Reserved.
// Use of this file is governed by the Unreal Engine End User License Agreement in LICENSE.txt (https://www.unrealengine.com/eula), unless a custom license from Epic governs your use.
//! Version-pinned, uncooked editor data reader. No file offsets depend on a particular sample.
//! See USkeletalMesh::Serialize, FReferenceSkeleton, FSkelMeshSection and FSoftSkinVertex.
use crate::{engine::{archive::Res,math::*,rig::{Bone,Skin},ue_anim::*},geometry::Mesh,linker::{self,Name,Table},package::{Cursor,Guid,Summary},quote};
use std::{collections::BTreeMap,path::Path};
impl Cursor<'_>{
 fn len_cap(&mut self,max:usize)->Res<usize>{let n=self.num()?as usize;if n>max{Err("数组数量超出支持范围")}else{Ok(n)}}
 fn small(&mut self)->Res<u16>{Ok(u16::from_le_bytes(self.bytes(2)?.try_into().unwrap()))}
 fn single(&mut self)->Res<f32>{Ok(f32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))}
 fn triple(&mut self)->Res<[f32;3]>{Ok([self.single()?,self.single()?,self.single()?])}
 fn long(&mut self)->Res<u64>{Ok(u64::from_le_bytes(self.bytes(8)?.try_into().unwrap()))}
 fn real(&mut self)->Res<f32>{let n=f64::from_bits(self.long()?);if !n.is_finite()||n.abs()>1e7{return Err("骨架变换越界")}Ok(n as f32)}
 fn xyz64(&mut self)->Res<V>{Ok(v(self.real()?,self.real()?,self.real()?))}
 fn expect(&mut self,want:i32)->Res<()>{if self.num()?!=want{return Err("不符合支持的骨骼网格布局")}Ok(())}
 fn boolean(&mut self)->Res<bool>{match self.num()?{0=>Ok(false),1=>Ok(true),_=>Err("无效的布尔字段")}}
 fn strip(&mut self)->Res<()>{if self.small()?!=0{Err("不支持裁剪过的编辑器数据")}else{Ok(())}}
}
fn skeleton(c:&mut Cursor,table:&Table)->Res<Vec<Bone>>{
 let n=c.len_cap(512)?;let mut bones=vec![];
 for i in 0..n{
  let name=name(c,table)?;let parent=c.num()?;
  if (i==0&&parent!= -1)||(i>0&&(parent<0||parent as usize>=i)){return Err("骨骼父索引越界或循环")}
  c.string()?;
  bones.push(Bone{name,parent:(parent>=0).then_some(parent as usize),local:Pose::ID});
 }
 c.expect(n as i32)?;
 for b in &mut bones{b.local=Pose{q:Quat{xyz:c.xyz64()?,w:c.real()?},p:c.xyz64()?,scale:c.xyz64()?};}
 c.expect(n as i32)?;let mut seen=vec![false;n];for _ in 0..n{
  let name=name(c,table)?;let index=c.num()?as usize;
  if index>=n||seen[index]||name!=bones[index].name{return Err("参考骨架名称映射不一致")}seen[index]=true;
 }Ok(bones)
}
fn name(c:&mut Cursor,table:&Table)->Res<String>{
    Ok(table.name(Name::read(c,&table.meta.names)?))
}

// SkeletalMeshLODModel.cpp uses independent custom streams, not the package
// version alone. These upper bounds stop before unverified newer wire layouts.
// Epic's 5.5 API enum Type lists IncreasedSkinWeightPrecision at 90,
// SkeletalMeshLODModelMeshInfo at 58 and AddClothMappingLODBias at 15.
const UE5_MAIN:Guid = [0x697DD581,0xE64F41AB,0xAA4A51EC,0xBEB7B628];
const UE5_RELEASE:Guid = [0xD89B5E42,0x24BD4D46,0x8412ACA8,0xDF641779];
const FORTNITE_MAIN:Guid = [0x601D1886,0xAC644F84,0xAA16D3DE,0x0DEAC7D6];
const WEIGHT_PRECISION_16:i32 = 90;
const CLOTH_LOD_BIAS:i32 = 15;

#[derive(Clone,Copy,Debug)]
struct Layout { ue5:i32, main:i32, release:i32, branch:i32 }
impl Layout {
    // Preserve support for the existing 1004 minimal, version-table-free fixtures.
    const MINIMAL:Self = Self { ue5:1004, main:0, release:0, branch:0 };
    fn read(meta:&Summary)->Res<Self> {
        if meta.legacy != -8 || !matches!(meta.ue5,1004|1010|1011) {
            return Err("目前支持 UE5 文件版本 1004、1010、1011 的传统未烘焙骨骼网格");
        }
        if meta.ue5==1004 && meta.versions.is_empty() { return Ok(Self::MINIMAL); }
        let stream = |key:Guid, min:i32, max:i32| -> Res<i32> {
            let v=*meta.versions.get(&key).ok_or("骨骼网格缺少必要的自定义版本")?;
            if !(min..=max).contains(&v) {return Err("骨骼网格自定义版本超出已支持的序列化布局")}
            Ok(v)
        };
        // Require the editor streams for 12 uint16 influence indices, full
        // float tangents, named sections, user settings and the overlap map.
        stream([0xAF43A65D,0x7FD34947,0x98733E8E,0xD9C1BB05],15,15)?;
        stream([0xD78A4A00,0xE8584697,0xBAA819B5,0x487D46B4],18,18)?;
        stream([0x12F88B9F,0x88754AFC,0xA67CD90C,0x383ABD29],45,48)?;
        stream([0xE4B068ED,0xF49442E9,0xA231DA0B,0x2E46BB41],40,40)?;
        stream([0x5579F886,0x933A4C1F,0x83BA087B,0x6361B92F],2,2)?;
        stream([0x612FBE52,0xDA53400B,0x910D4F91,0x9FB1857C],1,1)?;
        stream([0x9C54D522,0xA8264FBE,0x94210746,0x61B482D0],44,44)?;
        Ok(Self{ue5:meta.ue5,main:stream(UE5_MAIN,58,119)?,
            release:stream(UE5_RELEASE,22,51)?,branch:stream(FORTNITE_MAIN,22,170)?})
    }
    fn bits(self)->usize { if self.main>=WEIGHT_PRECISION_16 {16} else {8} }
    fn vertex_bytes(self)->usize {112 + 12*self.bits()/8}
    fn streams(self)->String {
        if self.main==0 {return "null".into()}
        format!(r#"{{"ue5_main":{},"ue5_release":{},"fortnite_main":{}}}"#,self.main,self.release,self.branch)
    }
}

const MAX_SECTIONS:usize=1024;
const MAX_VERTICES:usize=300_000;
const MAX_TRIANGLES:usize=400_000;

struct MaterialSlot {
    name:String,
    imported:Option<String>,
}
impl MaterialSlot {
    fn read(c:&mut Cursor,table:&Table)->Res<Self>{
        let reference=c.num()?;
        if reference!=0 && table.obj_name(reference).is_none(){return Err("骨骼网格材质引用越界")}
        let slot=name(c,table)?;
        let imported=if c.boolean()?{Some(name(c,table)?)}else{None};
        // FMeshUVChannelInfo, four channel densities.
        c.boolean()?; c.boolean()?; c.bytes(16)?;
        Ok(Self{name:slot,imported})
    }
}

#[derive(Clone,Copy,Debug)]
struct Flags {
    recompute_tangent:bool, mask:u8, cast_shadow:bool, ray_tracing:bool,
}
impl Flags {
    fn read(c:&mut Cursor)->Res<Self>{
        Ok(Self{recompute_tangent:c.boolean()?,mask:c.bytes(1)?[0],
            cast_shadow:c.boolean()?,ray_tracing:c.boolean()?})
    }
}

#[derive(Debug)]
struct Section {
    material:u16, base_index:usize, triangles:usize, base_vertex:usize, vertices:usize,
    flags:Flags, bone_map:Vec<u16>, wide:bool, max_influences:usize,
    cloth_lods:usize, overlaps:usize, generate_to:i32, original:i32, parent:i32, from_user:bool,
}

fn has_clothing(c:&mut Cursor)->Res<bool>{
    // Consume the whole binding even on obsolete UserSectionsData entries.
    let asset=c.small()?;
    let guid=c.bytes(16)?;
    c.num()?; // AssetLodIndex
    Ok(asset!=u16::MAX || guid!=[0;16])
}
fn supported(disabled:bool,cloth:bool)->Res<()>{
    if disabled{return Err("暂不支持禁用的骨骼网格节")}
    if cloth{return Err("暂不支持衣料绑定")}
    Ok(())
}

// The overlap map is editor metadata, in section-local vertex space. Validate
// it in-place without retaining a second adjacency graph in the runtime.
fn overlaps(c:&mut Cursor,n:usize)->Res<usize>{
    let entries=c.len_cap(n)?;
    let mut seen=vec![false;if entries==0{0}else{n}];
    for _ in 0..entries{
        let key=c.num()? as usize;
        if key>=n || seen[key]{return Err("重叠顶点表键越界或重复")}
        seen[key]=true;
        for _ in 0..c.len_cap(n)?{
            if c.num()? as usize>=n{return Err("重叠顶点索引越界")}
        }
    }
    Ok(entries)
}

fn read_weights(c:&mut Cursor,layout:Layout,indices:[u16;12])->Res<Vec<(u16,f32)>> {
    let mut list=vec![];
    for j in indices {
        // FSoftSkinVertex widens historical byte weights by replicating both bytes.
        let w=if layout.bits()==16 {c.small()?} else {u16::from(c.bytes(1)?[0])*257};
        if w>0{list.push((j,f32::from(w)/65535.));}
    }
    Ok(list)
}

fn read_section(c:&mut Cursor,slot_count:usize,mesh:&mut Mesh,skin:&mut Skin,
                remaining_triangles:usize,layout:Layout)->Res<Section>{
    c.strip()?;
    let material=c.small()?;
    if material as usize>=slot_count{return Err("骨骼网格节材质槽越界")}
    let base_index=c.len_cap(3*MAX_TRIANGLES)?;
    let triangles=c.len_cap(remaining_triangles)?;
    if base_index%3!=0 || triangles==0{return Err("骨骼网格节索引未对齐或节为空")}
    let flags=Flags::read(c)?;
    let base_vertex=c.len_cap(MAX_VERTICES)?;
    // FSkeletalMeshLODModel::GetVertices concatenates SoftVertices in section order.
    if base_vertex!=mesh.points.len(){return Err("骨骼网格节顶点起点不连续")}
    let vertices=c.len_cap(MAX_VERTICES-base_vertex)?;
    if vertices<3 || c.buf.len()-c.pos<vertices*layout.vertex_bytes(){return Err("蒙皮顶点过少或被截断")}
    for i in base_vertex..base_vertex+vertices{
        mesh.index.push(i as u32);
        mesh.points.push(c.triple()?);
        c.bytes(24)?; // TangentX, TangentY
        mesh.normals.push(c.triple()?);
        c.bytes(4)?;  // TangentZ.W
        mesh.uv.push([c.single()?,c.single()?]);
        c.bytes(28)?; // UV1..3, Color
        let mut indices=[0u16;12];
        for j in &mut indices{*j=c.small()?;}
        skin.weights.push(read_weights(c,layout,indices)?);
    }
    // This flag is for the built vertex buffer. Editor indices above are always u16.
    let wide=c.boolean()?;
    let mut bone_map=vec![];
    for _ in 0..c.len_cap(512)?{
        let bone=c.small()?;
        if bone as usize>=skin.bones.len(){return Err("节骨骼映射超出参考骨架")}
        bone_map.push(bone);
    }
    c.expect(vertices as i32)?;
    let max_influences=c.len_cap(12)?;
    for list in &mut skin.weights[base_vertex..]{
        if list.len()>max_influences{return Err("节影响数与顶点权重不符")}
        for (j,_) in list{
            if !wide && *j>255{return Err("节内骨骼索引超出 8 位范围")}
            *j=*bone_map.get(*j as usize).ok_or("节内骨骼索引越界")?;
        }
    }
    // Empty per-bias arrays are present on ordinary, unbound meshes too.
    let cloth_lods=if layout.release>=CLOTH_LOD_BIAS {c.len_cap(64)?} else {1};
    for _ in 0..cloth_lods {
        if c.num()?!=0{return Err("暂不支持非空衣料映射")}
    }
    let cloth=has_clothing(c)?;
    let overlaps=overlaps(c,vertices)?;
    supported(c.boolean()?,cloth)?;
    let generate_to=c.num()?;
    let original=c.num()?;
    let parent=c.num()?;
    Ok(Section{material,base_index,triangles,base_vertex,vertices,flags,bone_map,wide,
        max_influences,cloth_lods,overlaps,generate_to,original,parent,from_user:false})
}

// FSkeletalMeshLODModel::SyncronizeUserSectionsDataArray. Several bone
// chunks can share a source section. Reduction may leave unused entries.
fn apply_user_data(c:&mut Cursor,sections:&mut [Section])->Res<()>{
    let mut settings=BTreeMap::new();
    for _ in 0..c.len_cap(MAX_SECTIONS)?{
        let key=c.num()?;
        c.strip()?;
        let flags=Flags::read(c)?;
        let disabled=c.boolean()?;
        let generate_to=c.num()?;
        let cloth=has_clothing(c)?;
        if settings.insert(key,(flags,disabled,generate_to,cloth)).is_some(){
            return Err("重复的源节设置")
        }
    }
    for s in sections{
        if let Some(&(flags,disabled,generate_to,cloth))=settings.get(&s.original){
            supported(disabled,cloth)?;
            s.flags=flags;
            s.generate_to=generate_to;
            s.from_user=true;
        }
    }
    Ok(())
}

// ImportedMeshInfos counts original DCC points. One source point can
// produce multiple render vertices at UV seams or material boundaries.
#[derive(Debug)]
struct SourceMesh { name:Name, vertices:i32, first:i32 }
#[derive(Debug)]
struct Lod {
    mesh:Mesh,skin:Skin,sections:Vec<Section>,
    active:Vec<u16>,sources:Vec<SourceMesh>,
}
fn read_lod(c:&mut Cursor,bones:Vec<Bone>,slot_count:usize,names:&[String],layout:Layout)->Res<Lod>{
    c.strip()?;
    let count=c.len_cap(MAX_SECTIONS)?;
    if count==0{return Err("骨骼网格没有节")}
    let mut mesh=Mesh::default();
    let mut skin=Skin{bones,weights:vec![]};
    let mut sections:Vec<Section>=Vec::with_capacity(count);
    let mut total=0;
    for i in 0..count{
        let s=read_section(c,slot_count,&mut mesh,&mut skin,MAX_TRIANGLES-total,layout)?;
        if s.parent < -1 || s.parent>=i as i32{return Err("骨骼分块的父节越界")}
        if s.parent>=0{
            let parent=&sections[s.parent as usize];
            if parent.parent!= -1 || parent.material!=s.material || parent.original!=s.original{
                return Err("骨骼分块与父节的材质或原始节不一致")
            }
        }
        total+=s.triangles;
        sections.push(s);
    }
    apply_user_data(c,&mut sections)?;
    c.expect((3*total) as i32)?;
    let index_bytes=c.bytes(12*total)?;
    let mut groups=vec![u32::MAX;total];
    mesh.triangles.resize(total,[0;3]);
    // BaseIndex counts individual indices. Sections may be in a different
    // order from the index buffer and several chunks may share one material.
    for s in &sections{
        let start=s.base_index/3;
        let end=start+s.triangles;
        if end>total{return Err("节三角形范围超出索引缓冲区")}
        let mut indices=Cursor{buf:&index_bytes[start*12..end*12],pos:0};
        for (group,tri) in groups[start..end].iter_mut().zip(&mut mesh.triangles[start..end]){
            if *group!=u32::MAX{return Err("节三角形范围重叠")}
            *group=u32::from(s.material);
            for vertex in tri{
                let idx=indices.num()? as usize;
                if !(s.base_vertex..s.base_vertex+s.vertices).contains(&idx){return Err("三角形顶点超出所属节")}
                *vertex=idx as u32;
            }
        }
    }
    // The spans are disjoint, in bounds and sum to the entire index buffer.
    let mut active=vec![];
    let mut seen=vec![false;skin.bones.len()];
    for _ in 0..c.len_cap(skin.bones.len())?{
        let bone=c.small()?;
        let index=bone as usize;
        if index>=seen.len(){return Err("活动骨骼越界")}
        if seen[index]{return Err("活动骨骼重复")}
        seen[index]=true;
        active.push(bone);
    }
    if skin.weights.iter().flatten().any(|&(j,_)|!seen[j as usize]){
        return Err("蒙皮顶点引用了非活动骨骼")
    }
    let mut sources=vec![];
    for _ in 0..c.len_cap(4096)?{
        let name=Name::read(c,names)?;
        let vertices=c.num()?;
        let first=c.num()?;
        if first<0 || vertices<0 || first.checked_add(vertices).is_none(){
            return Err("ImportedMeshInfos 源顶点范围无效")
        }
        sources.push(SourceMesh{name,vertices,first});
    }
    c.num()?; // LegacySize
    c.expect(mesh.points.len() as i32)?;
    mesh.assign_groups(&groups)?;
    skin.check(&mesh)?;
    Ok(Lod{mesh,skin,sections,active,sources})
}

struct Imported {layout:Layout,lod:Lod,materials:Vec<MaterialSlot>,source_names:Vec<String>}
fn parse(data:&[u8])->Res<Imported>{
    let table=Table::open(data)?;
    let layout=Layout::read(&table.meta)?;
    let mut objects=table.exports.iter().filter(|e|table.class(e)=="SkeletalMesh");
    let object=objects.next().ok_or("未找到 SkeletalMesh 导出对象")?;
    if objects.next().is_some(){return Err("不支持一个包中多个 SkeletalMesh")}
    let mut c=Cursor{buf:&data[object.serial.clone()],pos:0};
    if layout.ue5>=1010 {
        if object.script.start!=object.serial.start || object.script.is_empty() {
            return Err("不支持该骨骼网格的属性段起点或长度")
        }
        table.tags(object)?; // Reject any mismatch with the declared script boundary.
        c.pos=object.script.len();
    }else{
        linker::read_tags(&mut c,&table.meta.names,table.meta.ue5,true)?;
    }
    if c.boolean()?{c.bytes(16)?;}
    c.strip()?;
    for _ in 0..7{c.real()?;}
    let mut materials=vec![];
    for _ in 0..c.len_cap(256)?{materials.push(MaterialSlot::read(&mut c,&table)?);}
    let bones=skeleton(&mut c,&table)?;
    c.strip()?;
    if c.num()?!=1{return Err("目前只支持包含一个 LOD 的骨骼网格")}
    let lod=read_lod(&mut c,bones,materials.len(),&table.meta.names,layout)?;
    let source_names=lod.sources.iter().map(|part|table.name(part.name)).collect();
    Ok(Imported{layout,lod,materials,source_names})
}
pub fn load(path:&Path)->Res<(Mesh,Skin)>{
    let asset=parse(&linker::read(path)?)?;
    Ok((asset.lod.mesh,asset.lod.skin))
}
impl Section {
    fn report(&self,i:usize)->String{
        let f=&self.flags;
        format!(concat!(r#"{{"section":{},"material_index":{},"base_index":{},"triangles":{},"base_vertex_index":{},"vertices":{},"bone_map":{:?},"#,
            r#""use_16bit_bone_index":{},"max_influences":{},"cloth_mapping_lods":{},"overlap_entries":{},"original_section":{},"chunk_parent":{},"generate_up_to_lod":{},"source_settings_applied":{},"#,
            r#""recompute_tangent":{},"tangent_mask_channel":{},"cast_shadow":{},"visible_in_ray_tracing":{}}}"#),
            i,self.material,self.base_index,self.triangles,self.base_vertex,self.vertices,self.bone_map,
            self.wide,self.max_influences,self.cloth_lods,self.overlaps,self.original,self.parent,self.generate_to,self.from_user,
            f.recompute_tangent,f.mask,f.cast_shadow,f.ray_tracing)
    }
}
pub fn describe(path:&Path)->Res<String>{
    let Imported{layout,lod,materials,source_names}=parse(&linker::read(path)?)?;
    let Lod{mesh,skin,sections,active,sources}=lod;
    let source_meshes=sources.iter().zip(source_names).map(|(s,name)|format!(
        r#"{{"name":{},"vertices":{},"start_imported_vertex":{}}}"#,
        quote(&name),s.vertices,s.first)).collect::<Vec<_>>().join(",");
    let bones=skin.bones.iter().map(|b|format!(r#"{{"name":{},"parent":{},"translation_cm":{:?}}}"#,quote(&b.name),b.parent.map(|n|n.to_string()).unwrap_or("null".into()),b.local.p.arr())).collect::<Vec<_>>().join(",");
    let count=skin.weights.len();
    let max=skin.weights.iter().map(Vec::len).max().unwrap_or_default();
    let slots=materials.iter().enumerate().map(|(i,m)| format!(r#"{{"index":{i},"name":{},"imported_name":{}}}"#,
        quote(&m.name),m.imported.as_deref().map(quote).unwrap_or("null".into()))).collect::<Vec<_>>().join(",");
    let sections_json=sections.iter().enumerate().map(|(i,s)|s.report(i)).collect::<Vec<_>>().join(",");
    let (version,bits,stride,streams)=(layout.ue5,layout.bits(),layout.vertex_bytes(),layout.streams());
    let section_summary=sections.iter().enumerate().map(|(i,s)|format!(
        r#"{{"section":{i},"material_index":{},"triangles":{},"vertices":{},"bone_map_count":{},"skin_weight_bits":{},"original_section":{},"source_settings_applied":{}}}"#,
        s.material,s.triangles,s.vertices,s.bone_map.len(),bits,s.original,s.from_user
    )).collect::<Vec<_>>().join(",");
    Ok(format!(r#"{{"ok":true,"scope":"uncooked_{version}_single_lod","ue5":{version},"streams":{streams},"skin_weight_bits":{bits},"limits":{{"sections":{MAX_SECTIONS},"material_slots":256,"cloth":false,"disabled_sections":false,"soft_vertex_bytes":{stride},"render_flags":"metadata_only"}},"material_slots":[{slots}],"sections":[{sections_json}],"section_summary":[{section_summary}],"active_bones":{active:?},"source_meshes":[{source_meshes}],"bones":[{bones}],"skinned_vertices":{count},"max_influences":{max},"mesh":{}}}"#,crate::mesh::stats(&mesh)))
}
#[cfg(test)]
#[path="skeletal_tests.rs"]
mod tests;
