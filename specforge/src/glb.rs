//! Binary glTF 2.0 import. Reads the default scene from one memory buffer.
//! Geometry is converted from Y-up to Z-up. The spec explicitly supplies materials.
//! No URI resolution, file traversal, or extension-based decompression is performed.
use crate::{engine::{math::*, ue_anim::Quat},geometry::Mesh,json::{self,Res,Value}};
const GLB_JSON:u32=0x4e4f534a;
const GLB_BIN:u32=0x004e4942;
const F32:usize=5126;
const U8:usize=5121;
const U16:usize=5123;
const U32:usize=5125;

pub struct Document<'a>{root:Value,bin:&'a [u8]}
fn u32_at(b:&[u8],start:usize)->Res<u32>{
 Ok(u32::from_le_bytes(b.get(start..start+4).ok_or("GLB 数据截断")?.try_into().unwrap()))
}
fn chunk<'a>(bytes:&mut &'a [u8],expected:u32)->Res<&'a [u8]>{
 let len=u32_at(bytes,0)? as usize;
 if u32_at(bytes,4)?!=expected||len%4!=0||len==0{return Err("GLB 数据块类型或对齐错误")}
 let body=bytes.get(8..8+len).ok_or("GLB 数据块超出文件")?;*bytes=&bytes[8+len..];Ok(body)
}
impl<'a> Document<'a>{
 pub fn open(bytes:&'a[u8])->Res<Self>{
  if !bytes.starts_with(b"glTF")||u32_at(bytes,4)?!=2||u32_at(bytes,8)?as usize!=bytes.len()||bytes.len()>64*1024*1024{return Err("需要 64 MiB 以内的 GLB 2.0 文件")}
  let mut remain=&bytes[12..];let root=json::parse(chunk(&mut remain,GLB_JSON)?)?;
  let data=chunk(&mut remain,GLB_BIN)?;if !remain.is_empty(){return Err("GLB 只能包含一个 JSON 和一个 BIN 数据块")}
  let a=root.field("asset")?;
  if a.field("version")?.text()?!="2.0"||a.get("minVersion").is_some_and(|v|v.text()!=Ok("2.0")){return Err("仅支持 glTF 2.0")}
  if let Some(req)=root.get("extensionsRequired"){if !req.list()?.is_empty(){return Err("GLB 包含未支持的必要扩展，请导出未压缩的标准 glTF 2.0")}}
  let buffers=root.field("buffers")?.list()?;if buffers.len()!=1||buffers[0].get("uri").is_some(){return Err("GLB 必须使用一个内嵌二进制缓冲区")}
  let n=buffers[0].number("byteLength")?;if n>data.len()||data.len()-n>3||n==0{return Err("GLB 缓冲区长度不符")}
  Ok(Self{root,bin:&data[..n]})
 }
 fn view(&self,i:usize)->Res<(&'a[u8],usize,usize)>{
  let view=self.root.field("bufferViews")?.at(i)?;
  if view.number("buffer")?!=0||view.get("extensions").is_some(){return Err("仅支持无压缩的内部缓冲区视图")}
  let start=view.optional("byteOffset",0)?;let len=view.number("byteLength")?;
  let stride=view.optional("byteStride",0)?;
  if len==0||stride!=0&&(!(4..=252).contains(&stride)||stride%4!=0){return Err("GLB 交错数据步长无效")}
  Ok((self.bin.get(start..start+len).ok_or("GLB 缓冲区视图越界")?,stride,start))
 }
 pub fn image_count(&self)->Res<usize>{Ok(self.root.get("images").map(Value::list).transpose()?.map_or(0,|a|a.len()))}
 pub fn image(&self,i:usize)->Res<&'a[u8]>{
  let value=self.root.field("images")?.at(i)?;
  if value.get("uri").is_some(){return Err("不读取 GLB 外部图片")}
  let (bytes,stride,_)=self.view(value.number("bufferView")?)?;if stride!=0{return Err("GLB 图片视图不能有步长")}
  match value.field("mimeType")?.text()?{
   "image/png" if bytes.starts_with(b"\x89PNG\r\n\x1a\n")=>Ok(bytes),
   "image/jpeg" if bytes.starts_with(b"\xff\xd8\xff")=>Ok(bytes),
   _=>Err("仅支持 GLB 内嵌 PNG 或 JPEG 图片")
  }
 }
 fn accessor(&self,i:usize,shape:&str)->Res<Accessor<'a>>{
  let a=self.root.field("accessors")?.at(i)?;
  if a.get("sparse").is_some()||a.get("extensions").is_some(){return Err("不支持 GLB 稀疏、压缩或扩展访问器")}
  if a.field("type")?.text()?!=shape{return Err("GLB 属性向量维数不正确")}
  let dims=match shape{"SCALAR"=>1,"VEC2"=>2,"VEC3"=>3,"VEC4"=>4,"MAT4"=>16,_=>return Err("不支持此 GLB 属性")};
  let ty=a.number("componentType")?;let width=match ty{U8=>1,U16=>2,U32|F32=>4,_=>return Err("GLB 分量类型不受支持")};
  let norm=match a.get("normalized"){None|Some(Value::Bool(false))=>false,Some(Value::Bool(true))=>true,_=>return Err("GLB normalized 无效")};
  if norm&&!matches!(ty,U8|U16){return Err("GLB 归一化标记不适用于此属性")}
  let (buf,step,base)=self.view(a.number("bufferView")?)?;
  let size=dims*width;let stride=if step==0{size}else{step};
  let n=a.number("count")?;let off=a.optional("byteOffset",0)?;
  if !(1..=1200000).contains(&n)||stride<size||(base+off)%width!=0||off%width!=0||shape=="SCALAR"&&step!=0||off+(n-1)*stride+size>buf.len(){return Err("GLB 访问器未对齐或范围越界")}
  Ok(Accessor{data:&buf[off..],ty,width,stride,n,norm})
 }
}
#[derive(Clone,Copy)]
struct Accessor<'a>{data:&'a [u8],ty:usize,width:usize,stride:usize,n:usize,norm:bool}
impl Accessor<'_>{
 fn raw(self,i:usize,k:usize)->u32{
  let start=i*self.stride+k*self.width;
  let b=&self.data[start..start+self.width];
  match self.width{1=>b[0]as u32,2=>u16::from_le_bytes(b.try_into().unwrap())as u32,_=>u32::from_le_bytes(b.try_into().unwrap())}
 }
 fn f(self,i:usize,k:usize)->Res<f32>{
  let bits=self.raw(i,k);
  let v=match self.ty{F32=>f32::from_bits(bits),U16 if self.norm=>bits as f32/65535.,U8 if self.norm=>bits as f32/255.,_=>return Err("GLB 属性需要浮点数或归一化无符号整数")};
  if !v.is_finite()||v.abs()>1e8{return Err("GLB 含无效或超限属性")}Ok(v)
 }
 fn xyz(self,i:usize)->Res<V>{Ok(v(self.f(i,0)?,self.f(i,1)?,self.f(i,2)?))}
}
fn values<const N:usize>(a:&Value,key:&str,mut default:[f32;N])->Res<[f32;N]>{
 if let Some(field)=a.get(key){
  let list=field.list()?;if list.len()!=N{return Err("GLB 节点变换维数不正确")}
  for (v,x)in default.iter_mut().zip(list){*v=x.f()?;}
 }
 Ok(default)
}
fn transform(a:&Value)->Res<Transform>{
 if a.get("matrix").is_some(){
  if ["translation","rotation","scale"].iter().any(|k|a.get(k).is_some()){return Err("GLB 节点的矩阵和 TRS 不能同时声明")}
  let m=values(a,"matrix",[0.;16])?;if m[3]!=0.||m[7]!=0.||m[11]!=0.||m[15]!=1.{return Err("GLB 只支持仿射矩阵")}
  let column=|k:usize|v(m[k],m[k+1],m[k+2]);
  return Ok(Transform{p:column(12),x:column(0),y:column(4),z:column(8)})
 }
 let p=V::from(values(a,"translation",[0.;3])?);let s=V::from(values(a,"scale",[1.;3])?);
 let [x,y,z,w]=values(a,"rotation",[0.,0.,0.,1.])?;
 let q=Quat{xyz:v(x,y,z),w};if (q.dot(q)-1.).abs()>0.002{return Err("GLB 旋转四元数长度应为一")}
 let q=q.normalized();
 Ok(Transform{p,x:q.rotate(X)*s.x,y:q.rotate(Y)*s.y,z:q.rotate(Z)*s.z})
}
fn determinant(t:Transform)->f32{t.x.dot(t.y.cross(t.z))}
fn inverse_transpose(t:Transform)->Res<Transform>{
 let det=determinant(t);if !det.is_finite()||det.abs()<1e-18{return Err("GLB 变换不可逆")}
 Ok(Transform{p:O,x:t.y.cross(t.z)/det,y:t.z.cross(t.x)/det,z:t.x.cross(t.y)/det})
}
const AXES:Transform=Transform{p:O,x:X,y:Z,z:V{x:0.,y:-1.,z:0.}};


use crate::engine::{rig::{Bone,Skin},ue_anim::Pose};
struct Graph{
 order:Vec<usize>,local:Vec<Transform>,world:Vec<Transform>,parent:Vec<Option<usize>>
}
const ID:Transform=Transform{p:O,x:X,y:Y,z:Z};
impl Document<'_>{
 fn graph(&self)->Res<Graph>{
  let nodes=self.root.field("nodes")?.list()?;if nodes.len()>8192{return Err("GLB 节点数量超过 8192")}
  let mut g=Graph{order:vec![],local:vec![ID;nodes.len()],world:vec![ID;nodes.len()],parent:vec![None;nodes.len()]};
  let scene=self.root.field("scenes")?.at(self.root.optional("scene",0)?)?;
  let mut pending=vec![];let mut seen=vec![false;nodes.len()];
  for v in scene.field("nodes")?.list()?.iter().rev(){pending.push((v.size()?,None,0));}
  while let Some((i,parent,depth))=pending.pop(){
   if depth>128||i>=nodes.len()||seen[i]{return Err("GLB 场景树含重复父节点、循环、越界或深度超限")}
   seen[i]=true;g.order.push(i);g.parent[i]=parent;
   let node=&nodes[i];node.object()?;
   if node.get("extensions").and_then(|e|e.get("EXT_mesh_gpu_instancing")).is_some(){return Err("先在导出工具中展开实例再导入 GLB")}
   let local=transform(node)?;g.local[i]=local;
   let pt=parent.map(|j|g.world[j]).unwrap_or(ID);
   let t=pt.compose(local);
   if [t.p,t.x,t.y,t.z].iter().any(|q|!q.finite()||q.arr().iter().any(|n|n.abs()>1e8)){return Err("GLB 变换超出范围")}
   g.world[i]=t;
   if let Some(children)=node.get("children"){for v in children.list()?.iter().rev(){pending.push((v.size()?,Some(i),depth+1));}}
  }
  Ok(g)
 }
 fn skin(&self,g:&Graph,id:usize)->Res<Binding>{
  let skin=self.root.field("skins")?.at(id)?;
  let joints=skin.field("joints")?.list()?;
  if !(1..=512).contains(&joints.len()){return Err("GLB 骨骼数量应在 1 到 512 之间")}
  let nodes=self.root.field("nodes")?.list()?;
  let mut used=vec![false;nodes.len()];let mut joint=vec![false;nodes.len()];
  for j in joints{
   let i=j.size()?;if i>=nodes.len()||joint[i]{return Err("GLB 骨骼节点越界或重复")}
   joint[i]=true;let mut at=Some(i);
   while let Some(k)=at{if used[k]{break}used[k]=true;at=g.parent[k];}
  }
  let mut bones=vec![];let mut indices=vec![None;nodes.len()];
  for &i in &g.order{
   if !used[i]{continue}
   if bones.len()>=512{return Err("GLB 骨架含父级后超过 512 个节点")}
   let t=g.local[i];let scale=t.x.len();
   if !(1e-6..=10000.).contains(&scale)||((t.y.len()-scale)/scale).abs()>1e-5||((t.z.len()-scale)/scale).abs()>1e-5||(determinant(t)/(scale*scale*scale)-1.).abs()>1e-5{
    return Err("GLB 骨骼层级需要正的等比缩放和正交旋转")
   }
   let rot=Quat::from_axes(t.x/scale,t.y/scale,t.z/scale).normalized();
   let local=Pose{q:Quat{xyz:AXES.vector(rot.xyz),w:rot.w},p:AXES.vector(t.p),scale:v(scale,scale,scale)};
   let name=nodes[i].get("name").map(Value::text).transpose()?.filter(|s|!s.is_empty()).map(|n|n.split_whitespace().collect::<Vec<_>>().join("_")).unwrap_or_else(||format!("bone_{i}"));
   indices[i]=Some(bones.len());bones.push(Bone{name,local,parent:g.parent[i].and_then(|j|indices[j])});
  }
  let inverse=skin.get("inverseBindMatrices").map(|a|self.accessor(a.size()?,"MAT4")).transpose()?;
  if inverse.is_some_and(|a|a.n!=joints.len()||a.ty!=F32){return Err("GLB 逆绑定矩阵数量或属性类型不匹配")}
  let mut map=vec![];let mut rest=ID;
  for (k,j)in joints.iter().enumerate(){
   let i=j.size()?;map.push(indices[i].ok_or("GLB 骨骼节点不在当前场景")? as u16);
   let ibm=if let Some(a)=inverse{
    let col=|c:usize|->Res<V>{Ok(v(a.f(k,c)?,a.f(k,c+1)?,a.f(k,c+2)?))};
    if a.f(k,3)?!=0.||a.f(k,7)?!=0.||a.f(k,11)?!=0.||(a.f(k,15)?-1.).abs()>1e-5{return Err("GLB 逆绑定矩阵不是仿射变换")}
    Transform{x:col(0)?,y:col(4)?,z:col(8)?,p:col(12)?}
   }else{ID};
   let combined=g.world[i].compose(ibm);
   if k==0{rest=combined}
   else if [(combined.p,rest.p),(combined.x,rest.x),(combined.y,rest.y),(combined.z,rest.z)].iter().any(|(a,b)|a.dist(*b)>0.0005*(1.+b.len())){
    return Err("GLB 默认姿态与逆绑定矩阵不一致，请以绑定姿态导出")
   }
  }
  Ok(Binding{map,rest:AXES.compose(rest),skin:Skin{bones,weights:vec![]}})
 }
 pub fn model(&self)->Res<(Mesh,Option<Skin>)>{
  let g=self.graph()?;let nodes=self.root.field("nodes")?.list()?;
  let mut selected=None;let mut rigid=false;
  for &i in &g.order{
   let a=&nodes[i];if a.get("mesh").is_none(){continue}
   if let Some(s)=a.get("skin"){
    let id=s.size()?;if selected.is_some_and(|v|v!=id){return Err("每个 GLB 资产只支持一副骨架")}selected=Some(id)
   }else{rigid=true}
  }
  if selected.is_some()&&rigid{return Err("请分别导出 GLB 静态模型和蒙皮模型")}
  let mut binding=selected.map(|id|self.skin(&g,id)).transpose()?;
  let mut out=Mesh::default();let mut count=0;let mut groups=vec![];
  for &i in &g.order{
   let Some(mesh)=nodes[i].get("mesh")else{continue};
   let mesh=self.root.field("meshes")?.at(mesh.size()?)?;
   let t=binding.as_ref().map_or_else(||AXES.compose(g.world[i]),|b|b.rest);
   for primitive in mesh.field("primitives")?.list()?{
    count+=1;if count>8192{return Err("GLB 图元数量超限")}
    let material=primitive.optional("material",0)?;
    if material>=256||primitive.get("material").is_some()&&self.root.field("materials")?.at(material).is_err(){return Err("GLB 材质槽索引越界")}
    self.primitive(primitive,t,&mut out,binding.as_mut())?;
    groups.resize(out.triangles.len(),material as u32);
   }
  }
  out.assign_groups(&groups)?;out.check()?;if let Some(b)=&binding{b.skin.check(&out)?;}
  Ok((out,binding.map(|b|b.skin)))
 }
}
struct Binding{map:Vec<u16>,rest:Transform,skin:Skin}


impl Document<'_>{
 fn primitive(&self,primitive:&Value,t:Transform,out:&mut Mesh,binding:Option<&mut Binding>)->Res<()>{
  if primitive.optional("mode",4)?!=4||primitive.get("targets").is_some()||primitive.get("extensions").is_some(){
   return Err("GLB 仅支持无压缩的三角形图元，暂不支持变形目标或扩展图元")
  }
  let attr=primitive.field("attributes")?;
  let position=self.accessor(attr.number("POSITION")?,"VEC3")?;
  let n=position.n;
  if n<3||out.points.len()+n>600000||position.ty!=F32{return Err("GLB 位置需为浮点数，且总数不超过 600000")}
  let attribute=|key:&str,format:&str|->Res<Option<Accessor<'_>>>{
   let a=attr.get(key).map(|v|self.accessor(v.size()?,format)).transpose()?;
   if a.is_some_and(|a|a.n!=n){return Err("GLB 顶点属性数量不匹配")}Ok(a)
  };
  let normals=attribute("NORMAL","VEC3")?;let tex=attribute("TEXCOORD_0","VEC2")?;
  if normals.is_some_and(|a|a.ty!=F32){return Err("GLB 法线需要浮点数")}
  let index=primitive.get("indices").map(|v|self.accessor(v.size()?,"SCALAR")).transpose()?;
  if index.is_some_and(|a|a.norm||!matches!(a.ty,U8|U16|U32)){return Err("GLB 三角索引必须为无符号整数")}
  let corners=index.map_or(n,|v|v.n);
  if corners%3!=0||out.triangles.len()+corners/3>400000||out.index.len()+if normals.is_some(){n}else{corners}>1200000{return Err("GLB 三角形数量无效或超限")}
  if let Some(b)=binding{
   let mut channels=vec![];
   for i in 0..3{
    let jj=attribute(&format!("JOINTS_{i}"),"VEC4")?;let wt=attribute(&format!("WEIGHTS_{i}"),"VEC4")?;
    match (jj,wt){
     (None,None) if i>0=>{},
     (Some(j),Some(w))if !j.norm&&matches!(j.ty,U8|U16)&&(w.ty==F32||w.norm)&&channels.len()==i=>channels.push((j,w)),
     _=>return Err("GLB 顶点的骨骼编号与蒙皮权重必须从 0 开始成对连续出现")
    }
   }
   if attr.object()?.keys().any(|k|(k.starts_with("JOINTS_")||k.starts_with("WEIGHTS_"))&&!matches!(k.as_str(),"JOINTS_0"|"JOINTS_1"|"JOINTS_2"|"WEIGHTS_0"|"WEIGHTS_1"|"WEIGHTS_2")){return Err("每个顶点最多 12 个骨骼影响")}
   for i in 0..n{
    let mut weights=vec![];let mut sum=0.;
    for &(j,w)in &channels{
     for k in 0..4{
      let weight=w.f(i,k)?;if weight==0.{continue}if !(0.0..=1.0).contains(&weight){return Err("GLB 蒙皮权重超过 0 到 1")}
      let bone=*b.map.get(j.raw(i,k)as usize).ok_or("GLB 顶点骨骼索引越界")?;
      sum+=weight;weights.push((bone,weight));
     }
    }
    if (sum-1.).abs()>0.012{return Err("GLB 蒙皮权重之和不为一")}
    for (_,w)in &mut weights{*w/=sum;}b.skin.weights.push(weights);
   }
  }else if attr.get("JOINTS_0").is_some()||attr.get("WEIGHTS_0").is_some(){return Err("GLB 蒙皮顶点缺少骨架引用")}
  let nt=inverse_transpose(t)?;let flip=determinant(t)<0.;
  let point_base=out.points.len();let index_base=out.index.len()as u32;
  let uv=|i|->Res<[f32;2]>{if let Some(a)=tex{Ok([a.f(i,0)?,a.f(i,1)?])}else{Ok([0.,0.])}};
  for i in 0..n{
   let p=t.point(position.xyz(i)?);
   if !p.finite()||p.arr().iter().any(|x|x.abs()>1e8){return Err("GLB 顶点坐标越界")}
   out.points.push(p.arr());
   if let Some(a)=normals{
    let normal=nt.vector(a.xyz(i)?).norm();if !normal.finite()||normal.len2()<0.8{return Err("GLB 包含无效法线")}
    out.index.push((point_base+i)as u32);out.uv.push(uv(i)?);out.normals.push(normal.arr());
   }
  }
  for a in (0..corners).step_by(3){
   let mut tri=[a,a+1,a+2].map(|i|index.map_or(i,|ix|ix.raw(i,0)as usize));
   if tri.iter().any(|&i|i>=n){return Err("GLB 三角索引越界")}
   if flip{tri.swap(1,2);}
   if normals.is_some(){out.triangles.push(tri.map(|i|index_base+i as u32))}
   else{
    let [p,q,r]=tri.map(|i|V::from(out.points[point_base+i]));let flat=(q-p).cross(r-p).norm();
    if flat.len2()<0.01{continue}
    let base=out.index.len()as u32;
    for i in tri{out.index.push((point_base+i)as u32);out.uv.push(uv(i)?);out.normals.push(flat.arr())}
    out.triangles.push([base,base+1,base+2]);
   }
  }
  Ok(())
 }
}


#[cfg(test)]
mod tests{
 use super::*;use crate::engine::{archive::{self,Assets,Project},spec::Scene,rig};
 fn bytes(change:&str,attributes:&str,indices:[u8;3])->Vec<u8>{
  let mut bin=vec![];
  for pos in [[0f32,0.,0.],[1.,0.,0.],[0.,1.,0.]]{for v in pos{bin.extend(v.to_le_bytes())}}
  bin.extend(indices);bin.push(0);
  let text=r#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"children":[1],"translation":[0,1,0]},{%node%}],"meshes":[{"primitives":[{"attributes":{%attr%},"indices":1}]}],"buffers":[{"byteLength":39}],"bufferViews":[{"buffer":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":3}],"accessors":[{"componentType":5126,"type":"VEC3","count":3,"bufferView":0},{"componentType":5121,"type":"SCALAR","count":3,"bufferView":1}]}"#.replace("%node%",change).replace("%attr%",attributes);
  wrap(text,&bin)
 }
 fn wrap(text:String,bin:&[u8])->Vec<u8>{
  let mut json=text.into_bytes();while json.len()%4!=0{json.push(b' ')}
  let mut b=b"glTF".to_vec();
  for word in [2,(28+json.len()+bin.len())as u32,json.len()as u32,GLB_JSON]{b.extend(word.to_le_bytes());}
  b.extend(json);b.extend((bin.len()as u32).to_le_bytes());b.extend(GLB_BIN.to_le_bytes());b.extend(bin);b
 }
 const POSITION:&str=r#""POSITION":0"#;
 #[test]fn primitive_slots_are_original_material_indices(){
  let source=bytes(r#""mesh":0"#,POSITION,[0,1,2]);
  let len=u32::from_le_bytes(source[12..16].try_into().unwrap()) as usize;
  let text=std::str::from_utf8(&source[20..20+len]).unwrap();
  let primitive=r#"{"attributes":{"POSITION":0},"indices":1}"#;
  for index in [3,4,256]{
   let make=|id|primitive.replace(r#""indices":1"#,&format!(r#""indices":1,"material":{id}"#));
   let text=text.replace(primitive,&format!("{},{},{}",make(index),make(1),make(index)))
                .replace(r#""meshes":"#,r#""materials":[{},{},{},{}],"meshes":"#);
   let data=wrap(text,&source[28+len..]);
   let doc=Document::open(&data).unwrap();
   if index==3{
    let (mesh,_)=doc.model().unwrap();
    assert_eq!(mesh.used_slots(),[1,3]);
    assert_eq!(mesh.slots,[3,3,3,1,1,1,3,3,3]);
   }else{assert_eq!(doc.model().unwrap_err(),"GLB 材质槽索引越界")}
  }
 }
 #[test]fn nested_mirrored_transform_and_recovered_normal(){
  let b=bytes(r#""mesh":0,"scale":[-2,3,1]"#,POSITION,[0,1,2]);
  let (m,s)=Document::open(&b).unwrap().model().unwrap();assert!(s.is_none());
  assert_eq!(m.points,vec![[0.,0.,1.],[-2.,0.,1.],[0.,0.,4.]]);
  assert_eq!(m.normals[0],[0.,-1.,0.]);assert_eq!(m.index,[0,2,1]);
 }
 #[test]fn rejects_corrupt_and_unsupported_glbs(){
  for src in [r#""mesh":0,"children":[0]"#,r#""mesh":0,"scale":[1,0,1]"#,r#""mesh":50000"#,r#""mesh":0,"skin":0"#,r#""mesh":0,"rotation":[1,2,3,4]"#]{
   let b=bytes(src,POSITION,[0,1,2]);assert!(Document::open(&b).and_then(|d|d.model()).is_err());
  }
  let b=bytes(r#""mesh":0"#,POSITION,[1,2,9]);assert!(Document::open(&b).unwrap().model().is_err());
  for n in 0..b.len(){assert!(Document::open(&b[..n]).is_err())}
  let b=bytes(r#""mesh":0"#,r#""POSITION":1"#,[0,1,2]);assert!(Document::open(&b).unwrap().model().is_err());
 }
 #[test]fn articulated_interleaved_glb_roundtrips_with_weights(){
  let d=Document::open(include_bytes!("../examples/assets/sunweaver.glb")).unwrap();
  let (m,skin)=d.model().unwrap();let skin=skin.unwrap();
  assert_eq!(skin.bones.len(),7);assert!(skin.weights.iter().any(|w|w.len()==2));
  assert!(d.image(0).unwrap().starts_with(b"\x89PNG"));assert!(d.image(1).is_err());
  let src="spec 2\ntitle 青鸢\nspawn 0 0 0\nasset rig assets/sunweaver.glb\npart bird rig FFFFFF 0 5 2 10 5 3 0 none\ntrack bird.Left roll pingpong linear 0:0 1:45\nnode e exit 0 10 1\non e win";
  let scene=Scene::parse(src).unwrap();let mut a=Assets::default();a.meshes.push(m);a.skins.insert(0,skin);
  rig::validate(&scene,&a).unwrap();
  let read=Project::read(&archive::encode(src,&a,&[]).unwrap()).unwrap();let mesh=&read.assets.meshes[0];let rig=&read.assets.skins[&0];
  let pose=rig.deform(mesh,&[&scene.tracks[0]],1.);let mut moved=false;
  for (x,y)in mesh.points.iter().zip(&pose.points){
   if x[0]>1.{assert!(V::from(*x).dist(V::from(*y))<1e-4)}
   if x[0]< -2.&&V::from(*x).dist(V::from(*y))>0.8{moved=true}
  }assert!(moved);
 }
}

