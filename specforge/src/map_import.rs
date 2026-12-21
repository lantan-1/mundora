//! Converts selected classes in an editor map to readable Spec 2. Only reads files
//! underneath an explicit Content root. No embedded logic is run or translated.
use crate::{bundle_import,diagnostic,engine::{archive::Res,math::*,pilot,spec::{self,Asset,Scene},ue_math::*},forge::{self,Roots},linker::{self,find,Table},mesh,oodle::Codec,quote,Result};
use std::{path::{Path,PathBuf},fs,collections::BTreeMap};
const MAP_FIX:&str="输入未烘焙的 .umap 和 UE 根目录。/Game/ 资源另加 --project 项目根目录，或使用 catalog --properties 检查";
fn problem(m:&str)->String{diagnostic("E_MAP",0,m,MAP_FIX)}
fn fallback_problem(count:usize,detail:&str)->String{
 let message=format!("严格转换拒绝 {count} 个无法映射的材质覆盖，首个位置 {detail}");
 format!(r#"{{"ok":false,"code":"E_MAP","line":0,"message":{},"fix":{},"fallback":{}}}"#,quote(&message),quote(MAP_FIX),detail)
}
#[derive(Clone,Copy)]
struct Placing{frame:Transform,local:Option<(V,V)>,parent:i32}
impl Placing{
 fn read(tags:&[linker::Tag])->Res<Self>{
  let val=|key,default|->Res<V>{Ok(find(tags,key).map(|t|t.vector()).transpose()?.unwrap_or(default))};
  let p=val("RelativeLocation",O)?;let rot=val("RelativeRotation",O)?;let scale=val("RelativeScale3D",v(1.,1.,1.))?;
  let parent=find(tags,"AttachParent").map(|a|a.reference()).transpose()?.unwrap_or(0);
  if parent!=0&&["bAbsoluteRotation","bAbsoluteLocation","bAbsoluteScale"].iter().any(|k|find(tags,k).is_some_and(|t|t.flag)){return Err("暂不支持挂接组件混用绝对坐标")}
  if parent!=0&&find(tags,"AttachSocketName").is_some(){return Err("暂不支持挂接到指定插槽")}
  Ok(Self{frame:scale_rotation_translation(p,rot,scale),local:Some((rot,scale)),parent})
 }
 fn world(mut self,tab:&Table)->Res<Self>{
  let mut depth=0;
  while self.parent!=0{
   depth+=1;if depth>64||self.parent<1{return Err("组件挂接链成环、跨包或超过限制")}
   let e=tab.exports.get(self.parent as usize-1).ok_or("挂接父对象越界")?;
   let parent=Placing::read(&tab.tags(e)?)?;
   self.frame=parent.frame.compose(self.frame);self.local=None;self.parent=parent.parent;
  }
  let t=self.frame;
  if t.p.arr().iter().any(|x|x.abs()>204800.)||[t.x,t.y,t.z].iter().any(|p|p.arr().iter().any(|x|x.abs()>10000.||!x.is_finite()))||!t.p.finite()||t.x.dot(t.y.cross(t.z)).abs()<1e-9{
   return Err("变换不可逆或超出当前世界范围")
  }Ok(self)
 }
 fn spec(&self,id:&str,shape:&str,mat:&str)->String{
  let t=self.frame;let format=|v:V|format!("{} {} {}",v.x,v.y,v.z);
  if let Some((rot,scale))=self.local{
   format!("uepart {id} {shape} {mat} {} {} {}\n",format(t.p),format(rot),format(scale))
  }else{
   format!("ueframe {id} {shape} {mat} {} {} {} {}\n",format(t.p),format(t.x),format(t.y),format(t.z))
  }
 }
}
struct Instance{package:String,frame:Placing,component:String,overrides:Vec<Option<String>>}
#[derive(Default)]
struct Extract{instances:Vec<Instance>,skipped:Vec<(String,String)>,player:Option<(V,f32)>,sun:Option<(f32,f32)>,seen:usize,bytes:usize}
fn prefixed_path(package:&str)->Res<String>{
 let (prefix,tail)=if let Some(path)=package.strip_prefix("/Engine/"){("ue",path)}
 else if let Some(path)=package.strip_prefix("/Game/"){("project",path)}
 else{return Err("仅支持 /Engine/ 和 /Game/ 路径")};
 let path=format!("{prefix}/{tail}.uasset");
 if !spec::safe_path(&path)||path.chars().any(|c|c.is_whitespace()||c=='#'){return Err("包名不能安全映射为资源路径")}Ok(path)
}
impl Extract{
 fn collect(&mut self,file:&Path)->Res<()>{
  let bytes=linker::read(file)?;self.bytes+=bytes.len();if self.bytes>192*1024*1024{return Err("地图及外置对象合计超过 192 MiB")}
  let tab=Table::open(&bytes)?;
  for (i,e)in tab.exports.iter().enumerate(){
   let class=tab.class(e);
   if matches!(class,"InstancedStaticMeshComponent"|"HierarchicalInstancedStaticMeshComponent"|"SkeletalMeshComponent"|"SplineMeshComponent"|"LandscapeComponent"){
    self.skipped.push((tab.name(e.name),format!("未转换的组件类型 {class}")));continue
   }
   if !matches!(class,"StaticMeshComponent"|"CapsuleComponent"|"DirectionalLightComponent"){continue}
   let owner=if e.outer>0{tab.exports.get(e.outer as usize-1)}else{None};
   if class=="CapsuleComponent"&&owner.is_none_or(|a|tab.class(a)!="PlayerStart"){continue}
   let name=format!("{} / {} (#{} )",tab.obj_name(e.outer).unwrap_or_default(),tab.name(e.name),i+1);
   let tags=match tab.tags(e){Ok(t)=>t,Err(err)=>{self.skipped.push((name,err.into()));continue}};
   let result=Placing::read(&tags).and_then(|p|p.world(&tab));
   if class!="StaticMeshComponent"{
    if let Ok(p)=result{
     let axis=centimeters(p.frame.x).norm();
     if class=="CapsuleComponent"&&self.player.is_none(){self.player=Some((centimeters(p.frame.p),axis.az().to_degrees()))}
     if class=="DirectionalLightComponent"&&self.sun.is_none(){self.sun=Some(((-axis).az().to_degrees(),(-axis.z).clamp(-1.,1.).asin().to_degrees().clamp(6.,85.)))}
    }
    continue
   }
   let Some(reference)=find(&tags,"StaticMesh")else{continue};
   let reference=reference.reference()?;if reference==0{continue}
   self.seen+=1;
   if self.seen>1024{return Err("地图静态网格组件超过 1024 个")}
   let Some(package)=tab.package_path(reference)?else{self.skipped.push((name,"模型不在支持的外部资源包".into()));continue};
   if find(&tags,"bHiddenInGame").is_some_and(|t|t.flag)||find(&tags,"bVisible").is_some_and(|t|!t.flag){self.skipped.push((package.into(),"隐藏组件".into()));continue}
   let frame=match result{Ok(t)=>t,Err(m)=>{self.skipped.push((package.into(),m.into()));continue}};
   let mut overrides=vec![];
   if let Some(prop)=find(&tags,"OverrideMaterials"){
    if prop.ty!="ArrayProperty"||prop.subtype!="ObjectProperty"||prop.value.len()<4{return Err("材质覆盖数组类型无效")}
    let n=i32::from_le_bytes(prop.value[..4].try_into().unwrap())as usize;
    if n>256||prop.value.len()!=4+n*4{return Err("材质覆盖数组数量或长度无效")}
    for word in prop.value[4..].chunks_exact(4){
     let id=i32::from_le_bytes(word.try_into().unwrap());
     // Zero is an empty override; dropping it would shift every later slot.
     overrides.push(if id==0{None}else{Some(tab.package_path(id)?.unwrap_or("").to_owned())});
    }
   }
   self.instances.push(Instance{package:package.into(),frame,component:name,overrides});
  }
  Ok(())
 }
}
fn external_files(map:&Path,roots:&Roots)->Res<Vec<PathBuf>>{
 let mut out=vec![];let file=map.canonicalize().map_err(|_|"地图不存在")?;
 for primary in [roots.engine.map(|p|p.join("Engine/Content")),roots.project.map(|p|p.join("Content"))].into_iter().flatten(){
  let Ok(root)=primary.canonicalize()else{continue};let Ok(name)=file.strip_prefix(&root)else{continue};
  let dir=root.join("__ExternalActors__").join(name.with_extension(""));
  if !dir.exists(){continue}let dir=dir.canonicalize().map_err(|_|"外置对象目录无效")?;
  if !dir.starts_with(&root){return Err("外置对象目录越界")}
  let mut queue=vec![(dir.clone(),0)];let mut seen=0;
  while let Some((folder,depth))=queue.pop(){
   if depth>7{return Err("外置对象路径层级太深")}
   for item in fs::read_dir(folder).map_err(|_|"无法读取外置对象目录")?{
    let item=item.map_err(|_|"无法列出外置对象")?;let ty=item.file_type().map_err(|_|"无法识别外置对象类型")?;
    seen+=1;if seen>12000{return Err("外置对象目录过大")}
    if ty.is_symlink(){continue}
    let path=item.path().canonicalize().map_err(|_|"无法定位外置对象")?;
    if !path.starts_with(&dir){return Err("外置对象路径越界")}
    if ty.is_dir(){queue.push((path,depth+1))}
    else if ty.is_file()&&path.extension().is_some_and(|s|s.eq_ignore_ascii_case("uasset")){out.push(path);}
    if out.len()>2048{return Err("外置对象包超过 2048 个")}
   }
  }
  break
 }
 out.sort();Ok(out)
}


#[derive(Clone)]
struct Model{id:String,lo:V,hi:V,triangles:usize,slots:Vec<u16>,reused:bool}
fn load(package:&str,id:String,roots:&Roots,codec:&Codec)->Res<(Model,String)>{
 let path=prefixed_path(package)?;
 let item=Asset{id:id.clone(),path:path.clone(),line:0};
 let cached=roots.reuse.as_ref().and_then(|r|r.mesh(&path));
 let source;
 let m=match cached{
  Some((mesh,None))=>mesh,
  Some((_,Some(_)))=>return Err("静态组件引用了蒙皮网格"),
  None=>{
   let file=bundle_import::source(&item,Path::new("."),roots.engine,roots.project).map_err(|_|"匹配的网格资源不在指定 Content 目录")?;
   source=mesh::load(&file,codec)?;&source
  }
 };
 let(lo,hi)=m.bounds();
 Ok((Model{id,lo:V::from(lo),hi:V::from(hi),triangles:m.triangles.len(),slots:m.used_slots(),reused:cached.is_some()},path))
}
fn box_world(model:&Model,frame:Transform)->(V,V){
 let half=(model.hi-model.lo)*0.5;let mid=frame.point((model.lo+model.hi)*0.5);
 let extent=frame.x.abs()*half.x+frame.y.abs()*half.y+frame.z.abs()*half.z;
 (mid-extent,mid+extent)
}
fn trial(header:&str,player:Option<(V,f32)>,floor:f32,extent:f32,center:V)->Res<(String,bool)>{
 let mut starts=vec![];
 if let Some((p,a))=player{starts.push((p.flat(),a,true))}
 starts.push((center.flat()-Y*7.,0.,false));starts.push((O,0.,false));
 for i in 0..8{let a=i as f32*45.;starts.push((center.flat()-forward(a.to_radians())*10.,a,false));}
 let base=format!("{header}\nspawn 0 0 0\nnode test exit 0 0 1\non test win\n");
 let scene=Scene::parse(&base).map_err(|_|"转换后的规格不满足场景预算或坐标范围")?;
 let gates=vec![false;scene.pieces.len()];let space=crate::engine::collision::Space{scene:&scene,gates:&gates};
 let safe=|p:V|p.flat().len()<extent-1.&&space.free(p.flat()+Z*floor,0.65);
 let mut attempts=0;
 for (start,yaw,original)in starts{
  if !safe(start){continue}
  for len in [6.4,4.5,3.25]{
   for turn in [0.,30.,-30.,60.,-60.,90.,-90.,135.,-135.,180.]{
    let dir=forward((yaw+turn).to_radians());
    if !(1..=20).all(|k|safe(start+dir*(len*k as f32/20.))){continue}
    let dest=start+dir*len;let shard=start+dir*(len*0.47);
    let source=format!("{header}\n# 以下为转换器生成的可替换试玩目标。未执行或翻译原关卡脚本。\nspawn {} {} {yaw}\nnode mark relic {} {} 0.84 星标\nnode finish exit {} {} 1.08 终点\ndormant finish\non mark enable finish\non mark guide finish\non mark+finish win\nroute mark finish\n",start.x,start.y,shard.x,shard.y,dest.x,dest.y);
    let scene=Scene::parse(&source).map_err(|_|"生成的试玩路线超出规格范围")?;
    attempts+=1;if pilot::verify(&scene).is_ok(){return Ok((source,original))}
    if attempts>=12{return Err("自动试玩无法找到安全的出生点和路线，请先用 catalog 检查布局")}
   }
  }
 }
 Err("当前地图没有可用的测试起点和路线")
}
pub fn run(args:&[String])->Result<String>{
 let input=Path::new(&args[1]);let target=Path::new(&args[2]);forge::fresh(target)?;
 if !input.extension().is_some_and(|s|s.eq_ignore_ascii_case("umap")){return Err(problem("import-map 需要 .umap 文件"))}
 let roots=forge::roots(&args[3..])?;
 let root=roots.engine.ok_or_else(||problem("需要 UE 根目录和对应的解码组件"))?;
 let codec=Codec::open(root).map_err(problem)?;
 let (mut loaded,files)=extract(input,&roots)?;
 let mut models=BTreeMap::<String,Model>::new();let mut declarations=String::new();
 let mut used=std::collections::BTreeSet::new();let mut materials=Materials::default();
 let mut objects=String::new();let mut report=vec![];let mut collision=0;
 let mut center=O;let mut floor=None;let mut extent=24f32;let mut base_z=0f32;let mut expanded=0;
 for instance in &loaded.instances{
  let key=&instance.package;let frame=world_matrix(instance.frame.frame);
  if !models.contains_key(key){
   if models.len()>=64{return Err(problem("地图模型种类超过 64 个"))}
   let id=format!("mesh{}",models.len()+1);
   match load(key,id.clone(),&roots,&codec){
    Ok((model,_))=>{models.insert(key.clone(),model);},
    Err(e)=>{loaded.skipped.push((key.clone(),e.into()));continue}
   }
  }
  let model=&models[key];let(lo,hi)=box_world(model,frame);let mid=(lo+hi)*0.5;let size=hi-lo;
  if size.arr().iter().any(|v|v.abs()>500.)||mid.flat().len()>176.||mid.z.abs()>184.{
   loaded.skipped.push((key.clone(),"天空穹顶或对象尺寸超出当前试玩世界".into()));continue
  }
  if used.insert(key){declarations.push_str(&format!("asset {} {}\n",model.id,prefixed_path(key).map_err(problem)?));}
  expanded+=model.triangles;
  if expanded>1_500_000{return Err(problem("导入地图超出场景三角形预算"))}
  let index=report.len()+1;let name=key.to_ascii_lowercase();
  let is_floor=name.contains("floor")&&size.x.min(size.y)>4.;
  let room=name.contains("room");
  let round=name.contains("ball")||name.contains("sphere");
  let mat=if is_floor{"stone"}else if room{"shell"}else if round{"amber"}else if name.contains("cube"){"ceramic"}else{"copper"};
  let id=format!("instance{index}");objects.push_str(&instance.frame.spec(&id,&model.id,mat));
  let bindings=materials.bind(instance,&id,&model.slots,&roots,&mut declarations,&mut objects);
  center+=mid;extent=extent.max(mid.flat().len()+size.flat().len()*0.51+5.);base_z=base_z.min(lo.z);
  if is_floor{floor=Some(hi.z-0.015)}
  let proxy=if (round||name.contains("cube")||name.contains("box"))&&size.x.min(size.y).min(size.z)>0.01&&size.x.max(size.y).max(size.z)<=30.&&(-60.0..=200.).contains(&lo.z){
   let kind=if round{"round"}else{"box"};
   objects.push_str(&format!("part proxy{index} collider 000000 {} {} ={} {} {} {} 0 {kind}\n",mid.x,mid.y,lo.z,size.x,size.y,size.z));collision+=1;kind
  }else{"none"};
  let overrides=override_paths(&instance.overrides);
  report.push(format!(r#"{{"id":"{id}","component":{},"asset":{},"pivot_m":{:?},"aabb_m":[{:?},{:?}],"collision":"{proxy}","material_overrides":[{overrides}],"used_slots":{:?},"packed_mesh":{},"slot_bindings":[{bindings}]}}"#,quote(&instance.component),quote(key),frame.p.arr(),lo.arr(),hi.arr(),model.slots,model.reused));
 }
 if report.is_empty(){
  let reason=loaded.skipped.first().map_or("需要完整地图、外置对象和 Content 资源",|x|x.1.as_str());
  return Err(problem(&format!("没有可转换的静态网格实例。{reason}")))
 }
 if roots.strict&&materials.fallbacks>0{
  let first=materials.fallback_details.first().map(String::as_str).unwrap_or("位置未知");
  return Err(fallback_problem(materials.fallbacks,first))
 }
 if roots.strict&&!loaded.skipped.is_empty(){return Err(problem(&format!("严格转换拒绝跳过 {} 个组件，首项原因为 {}",loaded.skipped.len(),loaded.skipped[0].1)))}
 let center=center/report.len()as f32;
 let floor=floor.unwrap_or_else(||loaded.player.map_or(base_z.clamp(-10.,0.),|(p,_)|(p.z-0.94).clamp(-30.,150.)));
 if let Some((p,_))=loaded.player{extent=extent.max(p.flat().len()+10.)}
 let extent=extent.ceil().min(180.);
 let (sun,yaw)=loaded.sun.unwrap_or((-38.,36.));
 let header=format!("# 由 SpecForge import-map 转换。保留 UE 厘米与枢轴。标准材质和碰撞代理均可修改。\nspec 2\ntitle 来自虚幻的空间\nchapter 场景漫游\nbrief 拾取星标，抵达出口\nworld meadow {extent} 0 {}\nstage {floor} 81909C\nsky day\nlight {sun} {yaw} 0.006 0.9\ncamera 3.8 12 61\ncolors 69EADA A3262A\nmaterial stone 879594 0.79 0.05 0\nmaterial shell D8C8AB 0.7 0.04 0\nmaterial amber D48B30 0.28 0.54 0\nmaterial ceramic 5D8A95 0.45 0.15 0\nmaterial copper BF643E 0.34 0.42 0\n{declarations}{objects}",(floor-4.).min(0.));
 let (source,spawn)=trial(&header,loaded.player,floor,extent,center).map_err(problem)?;
 let skipped=skipped_json(&loaded);let library=materials.report();
 let check=forge::check("-",source.clone())?;
 forge::write(target,source.as_bytes())?;
 let fallback_details=materials.fallback_details.join(",");
 Ok(format!(r#"{{"ok":true,"stage":"map_to_text","scope":"static_mesh_components","external_actor_packages":{},"referenced_components":{},"converted":{},"collision_proxies":{collision},"used_player_start_xy":{spawn},"directional_light":{},"gameplay":"generated_trial","materials":"direct_parameters_and_substitutes","computed_material_graphs":false,"overrides_applied":{},"override_fallbacks":{},"override_fallback_details":[{fallback_details}],"material_library":[{library}],"original_scripts":false,"instances":[{}],"skipped":[{skipped}],"validation":{check}}}"#,files,loaded.seen,report.len(),loaded.sun.is_some(),materials.applied,materials.fallbacks,report.join(",")))
}


fn override_paths(values:&[Option<String>])->String{
 values.iter().map(|x|x.as_deref().map(quote).unwrap_or_else(||"null".into())).collect::<Vec<_>>().join(",")
}
fn skipped_json(loaded:&Extract)->String{
 loaded.skipped.iter().map(|(asset,why)|format!(r#"{{"object":{},"reason":{}}}"#,quote(asset),quote(why))).collect::<Vec<_>>().join(",")
}
fn extract(input:&Path,roots:&Roots)->Result<(Extract,usize)>{
 if !input.extension().is_some_and(|s|s.eq_ignore_ascii_case("umap")){return Err(problem("输入应为 .umap 文件"))}
 let mut loaded=Extract::default();loaded.collect(input).map_err(problem)?;
 let files=external_files(input,roots).map_err(problem)?;
 for file in &files{loaded.collect(file).map_err(problem)?;}
 Ok((loaded,files.len()))
}
pub fn inspect(args:&[String])->Result<String>{
 let roots=forge::roots(&args[2..])?;
 if roots.reuse.is_some()||roots.strict{return Err(forge::invalid("map-info 只接受 UE 根目录和 --project 项目根目录"))}
 let (loaded,files)=extract(Path::new(&args[1]),&roots)?;
 let items=loaded.instances.iter().map(|i|{
  let t=world_matrix(i.frame.frame);let overrides=override_paths(&i.overrides);
  format!(r#"{{"component":{},"asset":{},"pivot_m":{:?},"basis_m_per_cm":[{:?},{:?},{:?}],"material_overrides":[{overrides}]}}"#,
   quote(&i.component),quote(&i.package),t.p.arr(),t.x.arr(),t.y.arr(),t.z.arr())
 }).collect::<Vec<_>>().join(",");
 let start=loaded.player.map(|(p,yaw)|format!(r#"{{"position_m":{:?},"yaw_deg":{yaw}}}"#,p.arr())).unwrap_or_else(||"null".into());
 let sun=loaded.sun.map(|(a,b)|format!("[{a},{b}]")).unwrap_or_else(||"null".into());
 Ok(format!(r#"{{"ok":true,"stage":"map_metadata","mesh_payloads_read":false,"original_scripts":false,"external_actor_packages":{files},"referenced_components":{},"player_start":{start},"directional_light_deg":{sun},"instances":[{items}],"skipped":[{}]}}"#,loaded.seen,skipped_json(&loaded)))
}

struct Conversion { id:String, declaration:Option<String>, summary:String }
#[derive(Default)]
struct Materials {
 entries:BTreeMap<String,Conversion>,bytes:u64,applied:usize,fallbacks:usize,fallback_details:Vec<String>,
}
impl Materials {
 fn note_fallback(&mut self,instance:&Instance,id:&str,slot:usize,asset:Option<&str>,reason:&str){
  self.fallbacks+=1;
  self.fallback_details.push(format!(r#"{{"component":{},"part":{},"slot":{},"asset":{},"reason":{}}}"#,
   quote(&instance.component),quote(id),slot,asset.map(quote).unwrap_or_else(||"null".into()),quote(reason)));
 }
 fn resolve(&mut self,path:&str,roots:&Roots)->Res<Conversion>{
  if self.entries.len()>=128{return Err("不同覆盖材质超过 128 个")}
  if path.is_empty(){return Err("包内材质对象没有外部资源路径")}
  let item=Asset{id:String::new(),path:prefixed_path(path)?,line:0};
  let file=bundle_import::source(&item,Path::new("."),roots.engine,roots.project).map_err(|_|"找不到指定 Content 根目录下的材质")?;
  self.bytes+=fs::metadata(&file).map_err(|_|"无法获取材质尺寸")?.len();
  if self.bytes>192*1024*1024{return Err("地图材质数据超出 192 MiB")}
  let s=crate::material::load(&file)?;
  let id=format!("surface{}",self.entries.len()+1);
  Ok(Conversion{declaration:s.suggestion(&id),summary:s.report(),id})
 }
 fn bind(&mut self,instance:&Instance,id:&str,slots:&[u16],roots:&Roots,decl:&mut String,objects:&mut String)->String{
  let mut info=vec![];
  for (k,path) in instance.overrides.iter().enumerate(){
   let Some(path)=path else{
    info.push(format!(r#"{{"slot":{k},"status":"empty"}}"#));continue
   };
   if !slots.contains(&(k as u16)){
    self.note_fallback(instance,id,k,Some(path),"网格未使用此槽");
    info.push(format!(r#"{{"slot":{k},"status":"unused","reason":"网格未使用此槽"}}"#));continue
   }
   if !self.entries.contains_key(path){
    if self.entries.len()>=128{
     self.note_fallback(instance,id,k,Some(path),"达到 128 种材质预算");
     info.push(format!(r#"{{"slot":{k},"status":"fallback","reason":"达到 128 种材质预算"}}"#));continue
    }
    let surface=self.resolve(path,roots).unwrap_or_else(|e|Conversion{
     id:String::new(),declaration:None,summary:format!(r#"{{"ok":false,"reason":{}}}"#,quote(e))
    });
    if let Some(line)=&surface.declaration{decl.push_str(line);decl.push('\n')}
    self.entries.insert(path.clone(),surface);
   }
   let surface=&self.entries[path];
   if surface.declaration.is_some(){
    self.applied+=1;
    objects.push_str(&format!("slot {id} {k} {}\n",surface.id));
    info.push(format!(r#"{{"slot":{k},"status":"parameter_subset","material":{}}}"#,quote(&surface.id)));
   }else{
    self.note_fallback(instance,id,k,Some(path),"没有可用的直接参数，详见 material_library");
    info.push(format!(r#"{{"slot":{k},"status":"fallback","reason":"没有可用的直接参数，详见 material_library","asset":{}}}"#,quote(path)));
   }
  }
  info.join(",")
 }
 fn report(&self)->String{
  self.entries.iter().map(|(p,s)|format!(r#"{{"asset":{},"declaration":{},"inspection":{}}}"#,
   quote(p),s.declaration.as_deref().map(quote).unwrap_or_else(||"null".into()),s.summary)).collect::<Vec<_>>().join(",")
 }
}

#[cfg(test)]mod tests{
 use super::*;
 #[test]fn sparse_material_bindings_keep_their_original_index(){
  let path="/Engine/BasicShapes/BasicShapeMaterial".to_owned();
  let i=Instance{package:String::new(),component:String::new(),frame:Placing{frame:Transform::at(O,0.),local:None,parent:0},
   overrides:vec![None,Some(path.clone()),Some(path.clone())]};
  let mut m=Materials::default();
  m.entries.insert(path,Conversion{id:"gold".into(),summary:"{}".into(),declaration:Some("material gold AABBCC 0.5 0 0".into())});
  let mut decl=String::new();let mut objects=String::new();let roots=forge::roots(&[]).unwrap();
  let report=m.bind(&i,"test",&[0,2],&roots,&mut decl,&mut objects);
  assert_eq!(objects,"slot test 2 gold\n");assert_eq!((m.applied,m.fallbacks),(1,1));
  assert!(report.contains("empty")&&report.contains("unused"));
  assert!(override_paths(&i.overrides).starts_with("null,"));
 }
 #[test]fn package_paths_stay_below_content(){
  assert_eq!(prefixed_path("/Game/Art/Hall").unwrap(),"project/Art/Hall.uasset");
  for p in ["/Engine/../bad","/Other/test","/Game/foo bar","/Game/Art#query"]{assert!(prefixed_path(p).is_err());}
 }
}
