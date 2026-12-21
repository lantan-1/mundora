// Copyright Epic Games, Inc. All Rights Reserved.
// Use of this file is governed by the Unreal Engine End User License Agreement in LICENSE.txt (https://www.unrealengine.com/eula), unless a custom license from Epic governs your use.
//! Bounded Rust reader for editor-package object tables and tagged properties.
//! Based on UE 5.9 ObjectResource.cpp, PropertyTag.cpp, PropertyTypeName.cpp,
//! Class.cpp and LinkerLoad.cpp. Never loads classes or executes a Blueprint.
use crate::{engine::{archive::Res,math::*},package::{self,Cursor,Summary},quote};
use std::{collections::BTreeSet,fs,path::Path,io::Read};
pub fn read(path:&Path)->Res<Vec<u8>>{
 let mut data=vec![];
 fs::File::open(path).map_err(|_|"找不到资产")?.take(64*1024*1024+1).read_to_end(&mut data).map_err(|_|"资产读取失败")?;
 if data.len()>64*1024*1024{return Err("单个资源超过 64 MiB")}Ok(data)
}
#[derive(Debug,Copy,Clone)]
pub struct Name{ix:usize,suffix:i32}
impl Name{
 pub(crate) fn read(c:&mut Cursor,names:&[String])->Res<Self>{
  let ix=c.num()?as usize;let suffix=c.num()?;
  if ix>=names.len()||suffix<0{return Err("FName 索引或编号越界")}Ok(Self{ix,suffix})
 }
 fn base<'a>(&self,table:&'a[String])->&'a str{&table[self.ix]}
 fn text(&self,table:&[String])->String{
  if self.suffix==0{self.base(table).into()}else{format!("{}_{}",self.base(table),self.suffix-1)}
 }
}
#[derive(Debug)]
pub struct Import{pub class:Name,pub outer:i32,pub name:Name,pub package:Name}
#[derive(Debug)]
pub struct Export{
 pub class:i32,pub outer:i32,pub name:Name,
 pub serial:std::ops::Range<usize>,pub script:std::ops::Range<usize>
}
pub struct Table<'a>{pub meta:Summary,pub imports:Vec<Import>,pub exports:Vec<Export>,pub data:&'a[u8]}
fn long(c:&mut Cursor)->Res<usize>{usize::try_from(i64::from_le_bytes(c.bytes(8)?.try_into().unwrap())).map_err(|_|"无效的负偏移量")}
fn valid_ref(x:i32,m:&Summary)->bool{x>=-(m.imports as i32)&&x<=m.exports as i32}
impl<'a> Table<'a>{
 pub fn open(data:&'a[u8])->Res<Self>{
  let m=package::summary(data)?;
  if m.flags&0x2000!=0{return Err("无版本号属性表需要对应类定义")}
  let mut c=Cursor{buf:&data[..m.header],pos:m.import_offset};
  let names=&m.names;let mut imports=vec![];
  for _ in 0..m.imports{
   Name::read(&mut c,names)?;let class=Name::read(&mut c,names)?;
   let outer=c.num()?;let name=Name::read(&mut c,names)?;let package=Name::read(&mut c,names)?;
   if !valid_ref(outer,&m){return Err("导入对象的外层索引越界")}
   if m.ue5>=1003&&!matches!(c.num()?,0|1){return Err("无效的可选导入标记")}
   imports.push(Import{class,outer,name,package});
  }
  if m.imports>0&&m.exports>0&&c.pos>m.export_offset{return Err("导入表覆盖导出表")}
  c.pos=m.export_offset;
  let mut exports=vec![];
  for _ in 0..m.exports{
   let class=c.num()?;let parent=c.num()?;let template=c.num()?;let outer=c.num()?;
   if ![class,parent,template,outer].iter().all(|&x|valid_ref(x,&m)){return Err("导出对象索引越界")}
   let name=Name::read(&mut c,names)?;c.bytes(4)?;
   let size=long(&mut c)?;let start=long(&mut c)?;
   if (size>0&&start<m.header)||start>data.len()||size>data.len()-start{return Err("导出对象范围无效")}
   c.bytes(12)?;
   if m.ue5<1005{c.bytes(16)?;}
   if m.ue5>=1006{c.bytes(4)?;}
   c.bytes(12)?;
   if m.ue5>=1003{c.bytes(4)?;}
   c.bytes(20)?;
   let script=if m.ue5>=1010{
    let lo=long(&mut c)?;let hi=long(&mut c)?;
    if lo>hi||hi>size{return Err("对象属性段范围无效")}start+lo..start+hi
   }else{start..start+size};
   exports.push(Export{class,outer,name,serial:start..start+size,script});
  }
  if m.exports>0&&m.depends!=0&&c.pos>m.depends{return Err("导出表覆盖依赖表")}
  let mut ranges=exports.iter().filter(|e|!e.serial.is_empty()).map(|x|x.serial.clone()).collect::<Vec<_>>();
  ranges.sort_by_key(|r|r.start);if ranges.windows(2).any(|p|p[0].end>p[1].start){return Err("导出对象范围重叠")}
  Ok(Self{meta:m,imports,exports,data})
 }
 pub fn name(&self,k:Name)->String{k.text(&self.meta.names)}
 pub fn base(&self,k:Name)->&str{k.base(&self.meta.names)}
 fn object(&self,index:i32)->Option<(Name,i32)>{
  if index<0{self.imports.get(index.unsigned_abs()as usize-1).map(|o|(o.name,o.outer))}
  else if index>0{self.exports.get(index as usize-1).map(|o|(o.name,o.outer))}
  else{None}
 }
 pub fn class(&self,e:&Export)->&str{self.object(e.class).map(|q|self.base(q.0)).unwrap_or("Class")}
 pub fn obj_name(&self,index:i32)->Option<String>{self.object(index).map(|q|self.name(q.0))}
 pub fn package_path(&self,mut index:i32)->Res<Option<&str>>{
  for _ in 0..128{
   if index==0{return Ok(None)}
   if index<0{
    let imp=self.imports.get(index.unsigned_abs()as usize-1).ok_or("对象引用越界")?;
    let p=self.base(imp.package);if p.starts_with('/') {return Ok(Some(p))}
    if self.base(imp.class)=="Package"&&self.base(imp.name).starts_with('/'){return Ok(Some(self.base(imp.name)))}
   }
   index=self.object(index).ok_or("对象引用越界")?.1;
  }Err("对象父链成环或超过上限")
 }
 pub fn dependencies(&self)->BTreeSet<&str>{
  let mut set=BTreeSet::new();
  for i in &self.imports{
   if self.base(i.class)=="Package" {set.insert(self.base(i.name));}
   let p=self.base(i.package);if p.starts_with('/'){set.insert(p);}
  }
  set.remove(self.meta.name.as_str());set
 }
}


pub struct Tag<'a>{
 pub key:&'a str,pub ty:&'a str,pub subtype:&'a str,pub value:&'a[u8],pub flag:bool,pub array_index:usize
}
impl Tag<'_>{
 pub fn reference(&self)->Res<i32>{
  if !matches!(self.ty,"ObjectProperty"|"ClassProperty"|"WeakObjectProperty"|"ObjectPtrProperty")||self.value.len()!=4{return Err("不是对象属性")}
  Ok(i32::from_le_bytes(self.value.try_into().unwrap()))
 }
 pub fn number(&self)->Res<f32>{
  let x=match(self.ty,self.value.len()){
   ("FloatProperty",4)=>f32::from_le_bytes(self.value.try_into().unwrap()),
   ("DoubleProperty",8)=>f64::from_le_bytes(self.value.try_into().unwrap())as f32,
   _=>return Err("不是浮点属性")
  };if !x.is_finite(){return Err("非有限属性值")}Ok(x)
 }
 pub fn vector(&self)->Res<V>{
  if self.ty!="StructProperty"||!matches!(self.subtype,"Vector"|"Rotator"|"Vector3d"|"Vector3f"|"Rotator3d"|"Rotator3f"){return Err("需要 FVector 或 FRotator")}
  let get=|i:usize|->Res<f32>{match self.value.len(){
   12=>Ok(f32::from_le_bytes(self.value[i*4..i*4+4].try_into().unwrap())),
   24=>Ok(f64::from_le_bytes(self.value[i*8..i*8+8].try_into().unwrap())as f32),
   _=>Err("向量属性尺寸无效")
  }};
  let p=v(get(0)?,get(1)?,get(2)?);if !p.finite()||p.arr().iter().any(|x|x.abs()>1e10){return Err("向量分量无效")}Ok(p)
 }
}
fn extension(c:&mut Cursor)->Res<()>{
 let flags=c.bytes(1)?[0];if flags&!6!=0{return Err("未知的属性扩展")}
 if flags&2!=0{c.bytes(5)?;}if flags&4!=0{c.bytes(4)?;}Ok(())
}
pub(crate) fn read_tags<'a>(c:&mut Cursor<'a>,names:&'a[String],version:i32,root:bool)->Res<Vec<Tag<'a>>>{
 if version>=1011&&root{
  match c.bytes(1)?[0]{0=>{},2=>{c.bytes(1)?;},_=>return Err("未支持的对象序列化扩展")}
 }
 let mut tags=vec![];
 for _ in 0..4096{
  let key=Name::read(c,names)?.base(names);
  if key=="None"{return Ok(tags)}
  let ty=Name::read(c,names)?.base(names);let mut subtype="";let mut flag=false;
  if !ty.ends_with("Property"){return Err("未知属性类型")}
  let size;let index;
  if version>=1012{
   let mut remaining=c.num()?as usize;let mut count=1;
   while remaining!=0{
    if remaining>128||count>=128{return Err("属性类型层数过多")}
    let name=Name::read(c,names)?.base(names);if count==1{subtype=name}
    let nested=c.num()?as usize;if nested>128{return Err("属性参数数量过多")}
    remaining=remaining-1+nested;count+=1;
   }
   size=c.num()?as usize;let f=c.bytes(1)?[0];if f&!0x3f!=0{return Err("未知的属性标签标志")}
   index=if f&1!=0{c.num()?as usize}else{0};
   if f&2!=0{c.bytes(16)?;}if f&4!=0{extension(c)?;}flag=f&0x10!=0;
  }else{
   size=c.num()?as usize;index=c.num()?as usize;
   match ty{
    "StructProperty"=>{subtype=Name::read(c,names)?.base(names);c.bytes(16)?;}
    "SetProperty"|"ArrayProperty"|"ByteProperty"|"EnumProperty"|"OptionalProperty"=>subtype=Name::read(c,names)?.base(names),
    "MapProperty"=>{subtype=Name::read(c,names)?.base(names);Name::read(c,names)?;}
    "BoolProperty"=>{flag=match c.bytes(1)?[0]{0=>false,1=>true,_=>return Err("无效布尔属性")};}
    _=>{}
   }
   match c.bytes(1)?[0]{0=>{},1=>{c.bytes(16)?;},_=>return Err("未知的属性 GUID 标记")}
   if version>=1011{extension(c)?;}
  }
  if index>1_000_000{return Err("数组属性索引越界")}
  tags.push(Tag{key,ty,subtype,value:c.bytes(size)?,flag,array_index:index});
 }Err("对象包含超过 4096 个属性")
}
pub fn find<'a,'b>(tags:&'b[Tag<'a>],key:&str)->Option<&'b Tag<'a>>{tags.iter().find(|t|t.key==key&&t.array_index==0)}
impl Table<'_>{
 pub fn tags(&self,e:&Export)->Res<Vec<Tag<'_>>>{
  let bytes=&self.data[e.script.clone()];if bytes.is_empty(){return Ok(vec![])}
  let mut c=Cursor{buf:bytes,pos:0};
  // EditorFramework/AssetImportData.cpp writes source metadata before Super::Serialize.
  // Read its length and skip it. Source paths are neither exposed nor used.
  if self.meta.ue5<1010&&self.meta.flags&0x80000000==0&&matches!(self.class(e),"AssetImportData"|"FbxStaticMeshImportData"|"FbxSkeletalMeshImportData"|"FbxTextureImportData"|"FbxAnimSequenceImportData"){
   let n=c.num()?;let width=if n<0{2}else{1};c.bytes(n.unsigned_abs() as usize*width)?;
  }
  let tags=read_tags(&mut c,&self.meta.names,self.meta.ue5,true)?;
  if self.meta.ue5>=1010&&c.pos!=bytes.len(){return Err("未识别的属性段尾部")}
  Ok(tags)
 }
 fn tag_json(&self,t:&Tag)->String{
  let value=if let Ok(refer)=t.reference(){
   let name=self.obj_name(refer).map(|n|quote(&n)).unwrap_or_else(||"null".into());
   let package=self.package_path(refer).ok().flatten().map(quote).unwrap_or_else(||"null".into());
   format!(r#","reference":{refer},"object":{name},"package":{package}"#)
  }else if let Ok(v)=t.vector(){format!(r#","value":{:?}"#,v.arr())}
  else if let Ok(n)=t.number(){format!(r#","value":{n}"#)}
  else if t.ty=="BoolProperty"{format!(r#","value":{}"#,t.flag)}
  else{String::new()};
  format!(r#"{{"name":{},"type":{},"subtype":{},"bytes":{},"index":{}{value}}}"#,quote(t.key),quote(t.ty),quote(t.subtype),t.value.len(),t.array_index)
 }
 pub fn describe(&self,detail:bool)->Res<String>{
  let mut out=Vec::new();let mut count=0;let mut decoded=0;
  let links=self.dependencies().into_iter().map(quote).collect::<Vec<_>>().join(",");
  for (i,e)in self.exports.iter().enumerate(){
   let props=if detail{match self.tags(e){
    Ok(tags)=>{decoded+=1;let mut summary=vec![];
     for p in &tags{
      let text=self.tag_json(p);count+=text.len();if count>12_000_000{return Err("详细属性输出超过限制，请改用简明模式")}
      summary.push(text);
     }format!(r#","properties":[{}]"#,summary.join(","))
    }
    Err(e)=>format!(r#","property_error":{}"#,quote(e))
   }}else{String::new()};
   let text=format!(r#"{{"index":{},"name":{},"class":{},"outer":{},"bytes":{},"script_bytes":{}{props}}}"#,i+1,quote(&self.name(e.name)),quote(self.class(e)),e.outer,e.serial.len(),e.script.len());
   count+=text.len()-props.len();if count>12_000_000{return Err("包目录过大，请改用 probe")}out.push(text);
  }
  Ok(format!(r#"{{"ok":true,"scope":"editor_object_tables","ue5":{},"package":{},"imports":{},"export_count":{},"imported_packages":[{links}],"properties_requested":{detail},"property_tables_read":{decoded},"exports":[{}]}}"#,self.meta.ue5,quote(&self.meta.name),self.imports.len(),out.len(),out.join(",")))
 }
}
pub fn catalog(path:&Path,detail:bool)->Res<String>{let data=read(path)?;Table::open(&data)?.describe(detail)}


pub fn has_class(path:&Path,class:&str)->Res<bool>{
 let b=read(path)?;let t=Table::open(&b)?;Ok(t.exports.iter().any(|e|t.class(e)==class))
}


impl Table<'_>{
 pub fn value_name(&self,field:&Tag)->Res<String>{
  if field.ty!="NameProperty"||field.value.len()!=8{return Err("需要 FName 属性")}
  let mut c=Cursor{buf:field.value,pos:0};Ok(self.name(Name::read(&mut c,&self.meta.names)?))
 }
 pub fn nested<'a>(&'a self,value:&'a[u8])->Res<Vec<Tag<'a>>>{
  let mut c=Cursor{buf:value,pos:0};let tags=read_tags(&mut c,&self.meta.names,self.meta.ue5,false)?;
  if c.pos!=value.len(){return Err("嵌套属性尾部无效")}Ok(tags)
 }
 pub fn struct_array<'a>(&'a self,t:&Tag<'a>)->Res<Vec<Vec<Tag<'a>>>>{
  if t.ty!="ArrayProperty"||t.subtype!="StructProperty"{return Err("需要结构体属性数组")}
  let mut c=Cursor{buf:t.value,pos:0};let n=c.num()?as usize;
  if n>4096{return Err("结构体数组计数超限")}
  let version=self.meta.ue5;let names=&self.meta.names;
  if version<1012{
   Name::read(&mut c,names)?;let kind=Name::read(&mut c,names)?;
   if self.base(kind)!="StructProperty"{return Err("数组元素标签不是结构体")}
   let bytes=c.num()?as usize;c.bytes(4)?;Name::read(&mut c,names)?;c.bytes(16)?;
   match c.bytes(1)?[0]{0=>{},1=>{c.bytes(16)?;},_=>return Err("数组标签标志无效")}
   if version>=1011{extension(&mut c)?;}
   if bytes!=c.buf.len()-c.pos{return Err("结构体数组字节数不符")}
  }
  let mut out=vec![];let mut total=0;
  for _ in 0..n{
   let tags=read_tags(&mut c,names,version,false)?;total+=tags.len();if total>32000{return Err("结构体数组属性过多")}out.push(tags);
  }
  if c.pos!=c.buf.len(){return Err("结构体数组尾部有未解析数据")}Ok(out)
 }
}
#[cfg(test)]mod tests{
 use super::*;
 fn words(dst:&mut Vec<u8>,items:&[i32]){for i in items{dst.extend(i.to_le_bytes())}}
 #[test]fn typed_property_with_nested_parameters(){
  let names=["None","RelativeLocation","StructProperty","Vector","/Script/CoreUObject"].map(str::to_string);
  let mut bytes=vec![0];words(&mut bytes,&[1,0,2,0,1,3,0,1,4,0,0,24]);bytes.push(8);
  for q in [-0.5f64,135.,4.2]{bytes.extend(q.to_le_bytes())}words(&mut bytes,&[0,0]);
  let mut c=Cursor{buf:&bytes,pos:0};let t=read_tags(&mut c,&names,1017,true).unwrap();
  assert_eq!(find(&t,"RelativeLocation").unwrap().vector().unwrap(),v(-0.5,135.,4.2));assert_eq!(c.pos,bytes.len());
  for end in 0..bytes.len(){let mut c=Cursor{buf:&bytes[..end],pos:0};assert!(read_tags(&mut c,&names,1017,true).is_err());}
 }
 #[test]fn legacy_tagged_reference(){
  let names=["None","StaticMesh","ObjectProperty"].map(str::to_string);let mut bytes=vec![];
  words(&mut bytes,&[1,0,2,0,4,0]);bytes.push(0);words(&mut bytes,&[-3,0,0]);
  let tags=read_tags(&mut Cursor{buf:&bytes,pos:0},&names,1009,true).unwrap();
  assert_eq!(tags[0].reference(),Ok(-3));assert!(tags[0].vector().is_err());
 }
}

