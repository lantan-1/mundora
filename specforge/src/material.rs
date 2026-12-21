// Copyright Epic Games, Inc. All Rights Reserved.
// Use of this file is governed by the Unreal Engine End User License Agreement in LICENSE.txt (https://www.unrealengine.com/eula), unless a custom license from Epic governs your use.
//! Read direct, unconnected material constants, parameter expressions and instance overrides.
//! Scope: MaterialShared.cpp SerializeExpressionInput / SerializeMaterialInput and
//! the scalar, vector and texture parameter arrays serialized by UMaterialInstance.
//! This inspection tool is not a shader graph evaluator.
use crate::{engine::{archive::Res,math::*},linker::{self,find,Table,Tag},quote};
use std::{collections::{BTreeMap,BTreeSet},path::Path};
#[derive(Clone)]
enum Value{Scalar(f32),Color([f32;4]),Image(String)}
impl Value{
 fn json(&self)->String{match self{Self::Scalar(x)=>x.to_string(),Self::Color(c)=>format!("{c:?}"),Self::Image(s)=>quote(s)}}
}
fn word(b:&[u8],i:usize)->Res<i32>{Ok(i32::from_le_bytes(b.get(i..i+4).ok_or("材质输入字段不完整")?.try_into().unwrap()))}
fn scalar(b:&[u8])->Res<f32>{let n=f32::from_bits(word(b,0)?as u32);if !n.is_finite()||n.abs()>1e10{return Err("材质参数不是有限数值")}Ok(n)}
fn color(b:&[u8])->Res<[f32;4]>{
 match b.len(){
  16=>Ok([scalar(b)?,scalar(&b[4..])?,scalar(&b[8..])?,scalar(&b[12..])?]),
  4=>Ok([b[2],b[1],b[0],b[3]].map(|v|v as f32/255.)),
  _=>Err("无法识别颜色分量")
 }
}
fn property(tab:&Table,t:&Tag)->Res<Value>{
 match t.ty{
  "FloatProperty"|"DoubleProperty"=>Ok(Value::Scalar(t.number()?)),
  "StructProperty" if matches!(t.subtype,"LinearColor"|"Color")=>Ok(Value::Color(color(t.value)?)),
  "ObjectProperty"=>Ok(Value::Image(tab.package_path(t.reference()?)?.unwrap_or("").into())),
  _=>Err("未支持的材质参数类型")
 }
}
// MaterialShared.cpp SerializeExpressionInput stores five int32 masks after the FName.
// Passing R,G,B together leaves a color input unchanged. A swizzle or alpha-only
// connection needs real graph evaluation and is deliberately left unresolved.
fn supported_output(b:&[u8],color:bool)->Res<bool>{
 if word(b,4)?!=0{return Ok(false)}
 let mask=word(b,16)?;
 Ok(mask==0||color&&mask==1&&[word(b,20)?,word(b,24)?,word(b,28)?,word(b,32)?]==[1,1,1,0])
}
fn direct(tab:&Table,input:&Tag)->Res<(String,Value)>{
 if input.ty!="StructProperty"||!matches!(input.subtype,"ColorMaterialInput"|"ScalarMaterialInput")||!matches!(input.value.len(),44|56){return Err("不支持此材质输入结构")}
 let b=input.value;let reference=word(b,0)?;
 if word(b,36)?==1{
  let v=if input.subtype=="ColorMaterialInput"{Value::Color(color(&b[40..])?)}else{Value::Scalar(scalar(&b[40..])?)};
  return Ok((input.key.into(),v))
 }
 if reference<=0{return Err("没有直接连接的表达式")}
 let e=tab.exports.get(reference as usize-1).ok_or("材质表达式引用越界")?;
 if !supported_output(b,input.subtype=="ColorMaterialInput")?{return Err("不支持通道遮罩或非零输出索引")}
 let tags=tab.tags(e)?;
 let name=find(&tags,"ParameterName").map(|t|tab.value_name(t)).transpose()?.unwrap_or_else(||input.key.into());
 match tab.class(e){
  "MaterialExpressionScalarParameter"|"MaterialExpressionVectorParameter"=>Ok((name,property(tab,find(&tags,"DefaultValue").ok_or("参数未保存默认值")?)?)),
  "MaterialExpressionConstant"|"MaterialExpressionConstant3Vector"|"MaterialExpressionConstant4Vector"=>{
   let t=find(&tags,"Constant").or_else(||find(&tags,"R")).ok_or("常量值缺失")?;Ok((name,property(tab,t)?))
  },
  "MaterialExpressionTextureSample"|"MaterialExpressionTextureSampleParameter2D"=>Ok((name,property(tab,find(&tags,"Texture").ok_or("纹理引用缺失")?)?)),
  _=>Err("此输入经过复杂表达式，未转换")
 }
}
#[derive(Default)]
pub struct Surface{
 class:String,parent:Option<String>,params:BTreeMap<String,Value>,links:BTreeMap<String,String>,
 unresolved:Vec<String>,graph_nodes:BTreeSet<String>,pub rgb:Option<u32>,pub rough:Option<f32>,pub metal:Option<f32>,pub texture:Option<String>
}
fn normalized_name(key:&str)->String{key.chars().filter(char::is_ascii_alphanumeric).map(|c|c.to_ascii_lowercase()).collect()}
fn srgb(x:f32)->f32{if x<=0.0031308{12.92*x}else{1.055*x.powf(1./2.4)-0.055}}
impl Surface{
 fn resolve(&mut self,key:&str,value:&Value){
  match (normalized_name(key).as_str(),value){
   ("basecolor"|"color"|"albedo"|"diffusecolor"|"basecolour"|"tint"|"basetint",Value::Color([r,g,b,_]))=>self.rgb=Some(hex(v(srgb(*r),srgb(*g),srgb(*b)))),
   ("roughness"|"rough",Value::Scalar(x))=>self.rough=Some(x.clamp(0.04,1.)),
   ("metallic"|"metalness"|"metal",Value::Scalar(x))=>self.metal=Some(x.clamp(0.,1.)),
   ("basecolor"|"albedo"|"diffuse"|"basecolortexture",Value::Image(s))if !s.is_empty()=>self.texture=Some(s.clone()),
   _=>{}
  }
 }
 fn parse(tab:&Table)->Res<Self>{
  let mut out=Self::default();
  for e in &tab.exports {
   let class=tab.class(e);
   if let Some(name)=class.strip_prefix("MaterialExpression") {
    out.graph_nodes.insert(name.to_owned());
   }
  }
  for e in &tab.exports{
   match tab.class(e){
    "MaterialInstanceConstant"=>{
     out.class="MaterialInstanceConstant".into();let tags=tab.tags(e)?;
     if let Some(parent)=find(&tags,"Parent"){out.parent=tab.package_path(parent.reference()?)?.map(str::to_string);}
     for key in ["ScalarParameterValues","VectorParameterValues","TextureParameterValues"]{
      let Some(array)=find(&tags,key)else{continue};
      for element in tab.struct_array(array)?{
       let name=if let Some(info)=find(&element,"ParameterInfo"){
        let fields=tab.nested(info.value)?;tab.value_name(find(&fields,"Name").ok_or("材质参数信息缺少名称")?)?
       }else{tab.value_name(find(&element,"ParameterName").ok_or("材质实例参数缺少名称")?)?};
       let value=property(tab,find(&element,"ParameterValue").ok_or("材质覆盖参数缺少值")?)?;
       if out.params.contains_key(&name){out.unresolved.push(format!("{name} 存在同名图层参数"));continue}
       out.resolve(&name,&value);out.params.insert(name,value);
      }
     }
    },
    "MaterialEditorOnlyData"|"Material"=>{
     out.class="Material".into();let tags=tab.tags(e)?;
     for field in ["BaseColor","Roughness","Metallic","EmissiveColor","Opacity","Specular","Normal"]{
      let Some(input)=find(&tags,field)else{continue};
      match direct(tab,input){
       Ok((name,value))=>{out.resolve(field,&value);out.links.insert(field.into(),name.clone());out.params.insert(name,value);}
       Err(e)=>out.unresolved.push(format!("{field} · {e}"))
      }
     }
    },_=>{}
   }
  }
  if out.class.is_empty(){return Err("包中没有 Material 或 MaterialInstanceConstant")}Ok(out)
 }
 pub fn suggestion(&self,id:&str)->Option<String>{
  if self.rgb.is_none()&&self.metal.is_none()&&self.rough.is_none(){return None}
  Some(format!("material {id} {:06X} {} {} 0",self.rgb.unwrap_or(0xffffff),self.rough.unwrap_or(0.5),self.metal.unwrap_or(0.)))
 }
 pub fn report(&self)->String{
  let fields=self.params.iter().map(|(name,value)|format!("{}:{}",quote(name),value.json())).collect::<Vec<_>>().join(",");
  let links=self.links.iter().map(|(field,name)|format!("{}:{}",quote(field),quote(name))).collect::<Vec<_>>().join(",");
  let issues=self.unresolved.iter().map(|n|quote(n)).collect::<Vec<_>>().join(",");
  let graph_nodes=self.graph_nodes.iter().map(|n|quote(n)).collect::<Vec<_>>().join(",");
  let defaults=[(self.rgb.is_none(),"base_color"),(self.rough.is_none(),"roughness"),(self.metal.is_none(),"metallic"),(true,"emission")].into_iter().filter_map(|(v,k)|v.then(||quote(k))).collect::<Vec<_>>().join(",");
  let string=|s:Option<&str>|s.map(quote).unwrap_or_else(||"null".into());
  format!(r#"{{"ok":true,"class":{},"scope":"direct_inputs_and_instance_overrides","computed_graph":false,"graph_node_count":{},"graph_nodes":[{}],"parent":{},"parent_evaluated":false,"instance_channels_by_name":{},"parameters":{{{fields}}},"links":{{{links}}},"unresolved":[{issues}],"base_texture":{},"suggested_spec":{},"fallback_channels":[{defaults}]}}"#,quote(&self.class),self.graph_nodes.len(),graph_nodes,string(self.parent.as_deref()),self.class=="MaterialInstanceConstant",string(self.texture.as_deref()),string(self.suggestion("surface").as_deref()))
 }
}
pub fn load(path:&Path)->Res<Surface>{let data=linker::read(path)?;Surface::parse(&Table::open(&data)?)}
pub fn describe(path:&Path)->Res<String>{Ok(load(path)?.report())}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn simple_rgb_mask_is_identity_only_for_color(){
  let mut b=[0;44];assert!(supported_output(&b,false).unwrap());
  for i in [16,20,24,28]{b[i]=1;}
  assert!(supported_output(&b,true).unwrap());assert!(!supported_output(&b,false).unwrap());
  b[24]=0;assert!(!supported_output(&b,true).unwrap());
  b[24]=1;b[4]=2;assert!(!supported_output(&b,true).unwrap());
 }
 #[test]fn color_conversion_and_clamp(){
  let mut s=Surface::default();assert!(s.suggestion("m").is_none());
  s.resolve("Base Color",&Value::Color([0.5,0.0,1.,0.]));s.resolve("Metallic",&Value::Scalar(1.2));s.resolve("Roughness",&Value::Scalar(-1.));
  assert_eq!(s.suggestion("m").as_deref(),Some("material m BC00FF 0.04 1 0"));
  assert!(scalar(&f32::NAN.to_le_bytes()).is_err());
 }
}


#[cfg(test)]
mod graph_tests {
    use super::*;
    #[test]
    fn graph_inventory_is_explicitly_separate_from_evaluation() {
        let mut s=Surface::default();
        s.graph_nodes.insert("Multiply".into());
        s.graph_nodes.insert("TextureSample".into());
        assert_eq!(s.graph_nodes.len(),2);
        assert!(!s.graph_nodes.contains("UnsupportedEvaluator"));
        let report=s.report();
        assert!(report.contains(r#""computed_graph":false"#));
        assert!(report.contains(r#""graph_nodes":["Multiply","TextureSample"]"#));
        assert!(!report.contains(r#""graph_nodes":{"#));
    }
}
