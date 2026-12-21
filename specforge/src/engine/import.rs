//! Host-only asset cook. Paths stay beneath the level folder or the explicit UE Content root.
use crate::engine::{archive::*,math::*,spec::*};
use crate::{geometry::Mesh,mesh,oodle::Codec};
use std::{fs,path::{Path,PathBuf}};
pub fn source(a:&Asset,dir:&Path,root:Option<&Path>,project:Option<&Path>)->R<PathBuf>{
 let missing=||err("E_ASSET",a.line,format!("无法载入 {}",a.path),"确认引用相对于规格目录，UE 资产须传入对应引擎根目录");
 let (base,rel)=if let Some(p)=a.path.strip_prefix("ue/"){(root.ok_or_else(missing)?.join("Engine/Content"),p)}
 else if let Some(p)=a.path.strip_prefix("project/"){(project.ok_or_else(||err("E_PROJECT",a.line,"项目资源需要明确目录","使用 --project 项目根目录，目录下应有 Content"))?.join("Content"),p)}
 else{(dir.to_path_buf(),a.path.as_str())};
 let base=base.canonicalize().map_err(|_|missing())?;
 let p=base.join(rel).canonicalize().map_err(|_|missing())?;
 if !p.starts_with(&base)||!p.is_file(){return Err(missing())}
 if fs::metadata(&p).map_err(|_|missing())?.len()>64*1024*1024{return Err(err("E_ASSET_SIZE",a.line,"单个资源超过 64 MiB","减小模型或图片尺寸"))}
 Ok(p)
}
pub fn load(scene:&Scene,dir:&Path,roots:&crate::forge::Roots)->R<Assets>{
 let (root,project)=(roots.engine,roots.project);
 let mut assets=Assets::default();let mut codec=None;let mut cost=0;
 for a in &scene.assets{
  let fail=|m:&str|err("E_MESH",a.line,format!("{} · {}",a.id,m),"使用 Z 轴朝上的 OBJ、内嵌数据的 GLB 2.0 或受支持的 UE 网格");
  let m=if let Some((mesh,skin))=roots.reuse.as_ref().and_then(|r|r.mesh(&a.path)){
   if let Some(skin)=skin{assets.skins.insert(assets.meshes.len(),skin.clone());}
   mesh.clone()
  }else{
  let p=source(a,dir,root,project)?;
  match p.extension().and_then(|s|s.to_str()).unwrap_or_default().to_lowercase().as_str(){
   "glb"=>{let data=fs::read(&p).map_err(|_|fail("无法读取 GLB"))?;let (m,skin)=crate::glb::Document::open(&data).and_then(|d|d.model()).map_err(fail)?;
    if let Some(skin)=skin{assets.skins.insert(assets.meshes.len(),skin);}m},
   "obj"=>{let text=fs::read_to_string(&p).map_err(|_|fail("OBJ 编码错误"))?;parse_obj(&text).map_err(|m|fail(&m))?},
   "uasset" if crate::linker::has_class(&p,"SkeletalMesh").map_err(fail)?=>{
    let (m,skin)=crate::skeletal::load(&p).map_err(fail)?;assets.skins.insert(assets.meshes.len(),skin);m
   },
   "uasset"=>{if codec.is_none(){codec=Some(Codec::open(root.ok_or_else(||fail("需要 UE 5.9 源码根目录"))?).map_err(fail)?)}
     mesh::load(&p,codec.as_ref().unwrap()).map_err(fail)?},
   _=>return Err(fail("不支持此模型扩展名"))
  }};
  cost+=m.points.len()*12+m.index.len()*24+m.triangles.len()*12;
  if cost>80*1024*1024||m.points.len()>600000||m.index.len()>1200000||m.triangles.len()>400000{return Err(fail("模型超过支持的顶点或字节预算"))}
  assets.meshes.push(m);
 }
 for a in &scene.textures{
  if let Some(rgba)=roots.reuse.as_ref().and_then(|r|r.texture(&a.path)){
   assets.textures.push(rgba.to_vec());continue
  }
  let mut img=a.clone();let mut selected=0usize;
  if let Some((file,idx))=a.path.rsplit_once('#').filter(|(file,_)|file.to_ascii_lowercase().ends_with(".glb")){
   img.path=file.into();selected=idx.parse().map_err(|_|err("E_TEXTURE",a.line,"GLB 图片索引无效","使用 model.glb#0，编号从零开始"))?;
  }
  let p=source(&img,dir,root,project)?;
  let fail=|m:&str|err("E_TEXTURE",a.line,format!("{} · {m}",a.id),"使用 PNG、JPEG、BMP、GLB#图片编号 或带单个 PNG 源图的 UE Texture2D（尺寸至多 8192 × 8192）");
  let image=if p.extension().is_some_and(|s|s.eq_ignore_ascii_case("glb")){
   let data=fs::read(&p).map_err(|_|fail("无法读取 GLB"))?;
   let doc=crate::glb::Document::open(&data).map_err(fail)?;
   picture(doc.image(selected).map_err(fail)?).map_err(fail)?
  }else if p.extension().is_some_and(|s|s.eq_ignore_ascii_case("uasset")){
   if codec.is_none(){codec=Some(Codec::open(root.ok_or_else(||fail("需要 UE 5.9 源码根目录"))?).map_err(fail)?)}
   texture(&p,codec.as_ref().unwrap()).map_err(fail)?
  }else{
   if !matches!(p.extension().and_then(|s|s.to_str()).unwrap_or_default().to_lowercase().as_str(),"jpg"|"jpeg"|"png"|"bmp"){return Err(fail("不支持此图片格式"))}
   picture(&fs::read(&p).map_err(|_|fail("无法读取图片"))?).map_err(fail)?
  };
  assets.textures.push(image.rgba);
 }
 crate::engine::rig::validate(scene,&assets)?;Ok(assets)
}
fn obj_idx(s:&str,len:usize)->Option<usize>{let n=s.parse::<i64>().ok()?;if n==0{return None}let i=if n<0{(len as i64).checked_add(n)?}else{n-1};if i<0||i as usize>=len{None}else{Some(i as usize)}}
pub fn parse_obj(src:&str)->Result<Mesh,String>{
 let mut m=Mesh::default();let mut normals=Vec::<V>::new();let mut tex=Vec::new();
 let mut names=std::collections::BTreeMap::new();let mut material="";let mut groups=Vec::new();
 for(i,line)in src.trim_start_matches('\u{feff}').lines().enumerate(){
  let line=line.split('#').next().unwrap().trim();if line.is_empty(){continue}
  let fail=||format!("OBJ 第 {} 行数据无效",i+1);
  if line.len()>262144{return Err(fail())}
  let mut words=line.split_whitespace();let Some(k)=words.next()else{continue};
  let number=|s:Option<&str>|s.and_then(|s|s.parse::<f32>().ok()).filter(|n|n.is_finite()&&n.abs()<=1e6).ok_or_else(fail);
  match k{
   "v"|"vn"=>{let p=v(number(words.next())?,number(words.next())?,number(words.next())?);
    if k=="v"{m.points.push(p.arr())}else{normals.push(p.norm())}},
   "vt"=>{let uv=[number(words.next())?,1.-number(words.next())?];tex.push(uv)},
   // Unassigned faces form a separate group. Never open paths from mtllib.
   "usemtl"=>{material=line[k.len()..].trim();if material.is_empty()||material.len()>1024{return Err(fail())}},
   "f"=>{let mut face=vec![];
    for term in words{let mut t=term.split('/');let p=obj_idx(t.next().ok_or_else(fail)?,m.points.len()).ok_or_else(fail)?;
     let uv=match t.next(){None|Some("")=>[0.,0.],Some(s)=>tex[obj_idx(s,tex.len()).ok_or_else(fail)?]};
     let n=match t.next(){None|Some("")=>O,Some(s)=>normals[obj_idx(s,normals.len()).ok_or_else(fail)?]};
     if t.next().is_some(){return Err(fail())}face.push((p,uv,n));
    }
    if face.len()<3||face.len()>8192{return Err(fail())}
    for j in 1..face.len()-1{
     let tri=[face[0],face[j],face[j+1]];
     let [a,b,c]=tri.map(|q|V::from(m.points[q.0]));let flat=(b-a).cross(c-a).norm();
     if flat.len2()<0.01{continue}
     let index=m.index.len()as u32;
     for(p,uv,n)in tri{m.index.push(p as u32);m.uv.push(uv);m.normals.push(if n.len2()<0.01{flat}else{n}.arr())}
     let next=names.len() as u32;
     let group=*names.entry(material).or_insert(next);
     if group>=256{return Err("OBJ 使用的材质超过 256 种".into())}
     groups.push(group);
     m.triangles.push([index,index+1,index+2]);
    }
   },
   "g"|"o"|"s"|"mtllib"|"l"|"p"=>{},
   _=>return Err(fail())
  }
  if m.points.len()>600000||m.index.len()>1200000||normals.len()>1200000||tex.len()>1200000{return Err("OBJ 超出网格限制".into())}
 }
 m.assign_groups(&groups).map_err(str::to_string)?;m.check().map_err(str::to_string)?;Ok(m)
}
pub struct Image{pub w:u32,pub h:u32,pub rgba:Vec<u8>}
pub fn texture(path:&Path,codec:&Codec)->Res<Image>{
 if fs::metadata(path).map_err(|_|"找不到 UE 纹理")?.len()>64*1024*1024{return Err("资产超出 64 MiB 限制")}
 let file=fs::read(path).map_err(|_|"无法读取纹理")?;
 let table=crate::linker::Table::open(&file)?;
 if !table.exports.iter().any(|e|table.class(e)=="Texture2D"){return Err("导出表不含 Texture2D")}
 let png=mesh::payload(&file,codec)?;
 if png.len()<33||!png.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"){return Err("Texture2D 源数据不是单张 PNG")}
 let dim=|sl:&[u8]|u32::from_be_bytes(sl.try_into().unwrap());
 let size=(dim(&png[16..20]),dim(&png[20..24]));
 if !(1..=8192).contains(&size.0)||!(1..=8192).contains(&size.1){return Err("源纹理尺寸超限")}
 let img=picture(&png)?;if size!=(img.w,img.h){return Err("源纹理尺寸不匹配")}Ok(img)
}
#[cfg(windows)]
fn picture(bytes:&[u8])->Res<Image>{
 use std::{ffi::c_void,ptr::{null_mut,null}};
 type H=*mut c_void;
 #[link(name="kernel32")]extern "system"{fn LoadLibraryExW(name:*const u16,reserved:H,flags:u32)->H;fn GetProcAddress(h:H,n:*const u8)->H;fn FreeLibrary(h:H)->i32;}
 #[repr(C)]struct Startup{v:u32,callback:H,threads:i32,external:i32}
 #[repr(C)]struct Lock{width:u32,height:u32,stride:i32,format:i32,bits:H,reserved:usize}
 struct Library(H);impl Drop for Library{fn drop(&mut self){unsafe{FreeLibrary(self.0);}}}
 unsafe{
 let lib=Library(LoadLibraryExW("gdiplus.dll\0".encode_utf16().collect::<Vec<u16>>().as_ptr(),null_mut(),0x800));
 if lib.0.is_null(){std::mem::forget(lib);return Err("找不到 Windows 图片解码器")}
 macro_rules! f{($name:literal,$t:ty)=>{{let p=GetProcAddress(lib.0,concat!($name,"\0").as_ptr());if p.is_null(){return Err("图片解码接口缺失")}std::mem::transmute::<H,$t>(p)}}}
 let startup=f!("GdiplusStartup",unsafe extern "system" fn(*mut usize,*const Startup,H)->i32);
 let shutdown=f!("GdiplusShutdown",unsafe extern "system" fn(usize));
 let load=f!("GdipCreateBitmapFromStream",unsafe extern "system" fn(H,*mut H)->i32);
 let shell=Library(LoadLibraryExW("shlwapi.dll\0".encode_utf16().collect::<Vec<u16>>().as_ptr(),null_mut(),0x800));
 if shell.0.is_null(){std::mem::forget(shell);return Err("找不到 Windows 内存流支持")}
 let factory=GetProcAddress(shell.0,b"SHCreateMemStream\0".as_ptr());if factory.is_null(){return Err("无法获取内存流接口")}
 let stream:unsafe extern "system" fn(*const u8,u32)->H=std::mem::transmute(factory);
 let width=f!("GdipGetImageWidth",unsafe extern "system" fn(H,*mut u32)->i32);
 let height=f!("GdipGetImageHeight",unsafe extern "system" fn(H,*mut u32)->i32);
 let lock=f!("GdipBitmapLockBits",unsafe extern "system" fn(H,*const i32,u32,i32,*mut Lock)->i32);
 let unlock=f!("GdipBitmapUnlockBits",unsafe extern "system" fn(H,*mut Lock)->i32);
 let dispose=f!("GdipDisposeImage",unsafe extern "system" fn(H)->i32);
 let mut token=0usize;let info=Startup{v:1,callback:null_mut(),threads:0,external:1};
 if startup(&mut token,&info,null_mut())!=0{return Err("图片解码初始化失败")}
 let mut image=null_mut();let input=stream(bytes.as_ptr(),bytes.len()as u32);
 if input.is_null(){shutdown(token);return Err("无法创建图片内存流")}
 let result=(||{
  if load(input,&mut image)!=0||image.is_null(){return Err("不能解码图片")}
  let(mut w,mut h)=(0u32,0u32);if width(image,&mut w)!=0||height(image,&mut h)!=0||!(1..=8192).contains(&w)||!(1..=8192).contains(&h){return Err("图片尺寸不合法")}
  let mut data:Lock=std::mem::zeroed();if lock(image,null(),1,0x26200a,&mut data)!=0{return Err("无法读取像素")}
  let mut rgb=Vec::with_capacity(PIXELS);
  for y in 0..TEX{let row=(data.bits as *const u8).offset((y*h as usize/TEX)as isize*data.stride as isize);
   for x in 0..TEX{let p=row.add((x*w as usize/TEX)*4);rgb.extend([*p.add(2),*p.add(1),*p,*p.add(3)])}}
  unlock(image,&mut data);Ok(Image{w,h,rgba:rgb})
 })();
 if !image.is_null(){dispose(image);}
 // IStream inherits IUnknown. Release is the third vtable slot.
 let table=*(input as *const *const H);let release:unsafe extern "system" fn(H)->u32=std::mem::transmute(*table.add(2));release(input);shutdown(token);result
 }
}
#[cfg(target_os="linux")]
#[path="picture_linux.rs"] mod picture_linux;
#[cfg(target_os="linux")]use picture_linux::picture;
#[cfg(not(any(windows,target_os="linux")))]fn picture(_:&[u8])->Res<Image>{Err("此平台尚未提供图片解码器")}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn obj_face_and_negative_indices(){let m=parse_obj("v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nvt 0.2 0.3\nf -4/1 -3/1 -2/1 -1/1").unwrap();assert_eq!(m.triangles.len(),2);assert_eq!(m.uv[5],[0.2,0.7]);assert_eq!(m.normals[0],[0.,0.,1.]);}
 #[test]fn obj_groups_follow_faces_and_fans(){
  let head="mtllib ../ignored.mtl\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\n";
  let obj=format!("{head}usemtl quiet blue\nf 1 2 3 4\nusemtl gold\nf -3 -2 -1\nusemtl quiet blue\nf 1 3 4");
  let m=parse_obj(&obj).unwrap();
  assert_eq!(m.triangles.len(),4);
  assert_eq!(m.used_slots(),[0,1]);
  assert_eq!(m.slots,[0,0,0,0,0,0,1,1,1,0,0,0]);
  let mut bad=head.to_owned();
  for i in 0..257{bad.push_str(&format!("usemtl m{i}\nf 1 2 3\n"))}
  assert!(parse_obj(&bad).unwrap_err().contains("256"));
  assert!(parse_obj(&format!("{head}usemtl\nf 1 2 3")).is_err());
 }
 #[test]fn obj_bounds(){for s in ["v 0 0 NaN","v 0 0 0\nf -1 -2 -3","f 1 2 3"]{assert!(parse_obj(s).is_err());}}
}

pub fn describe(p:&Path)->crate::Result<String>{
 let fail=|e:&str|crate::diagnostic("E_MESH",0,e,"使用单个自包含 GLB 2.0 或 UTF-8 OBJ，UE 资产使用 mesh 或 skeleton");
 if fs::metadata(p).map_err(crate::io)?.len()>64*1024*1024{return Err(fail("模型超过 64 MiB"))}
 let bytes=fs::read(p).map_err(crate::io)?;
 let (mesh,skin,images,kind)=match p.extension().and_then(|s|s.to_str()).unwrap_or_default().to_lowercase().as_str(){
  "obj"=>(parse_obj(std::str::from_utf8(&bytes).map_err(|_|fail("OBJ 编码错误"))?).map_err(|e|fail(&e))?,None,0,"obj"),
  "glb"=>{let doc=crate::glb::Document::open(&bytes).map_err(fail)?;let (m,skin)=doc.model().map_err(fail)?;(m,skin,doc.image_count().map_err(fail)?,"glb")},
  _=>return Err(fail("不支持此模型扩展名"))
 };
 let names=skin.map(|s|s.bones.iter().map(|b|crate::quote(&b.name)).collect::<Vec<_>>().join(",")).unwrap_or_default();
 let(lo,hi)=mesh.bounds();
 Ok(format!(r#"{{"ok":true,"format":"{kind}","positions":{},"instances":{},"triangles":{},"bounds_z_up":[{lo:?},{hi:?}],"bones":[{names}],"images":{images},"materials":"explicit_spec","used_slots":{:?},"embedded_animations_played":false}}"#,mesh.points.len(),mesh.index.len(),mesh.triangles.len(),mesh.used_slots()))
}

