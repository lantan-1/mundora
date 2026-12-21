//! Strict, bounded JSON reader for local glTF metadata and the AI command channel.
//! No implicit network, external files, or object deserialization hooks.
use std::collections::BTreeMap;
pub type Res<T> = Result<T, &'static str>;
#[derive(Clone, Debug, PartialEq)]
pub enum Value { Null, Bool(bool), Number(f64), String(String), Array(Vec<Value>), Object(BTreeMap<String, Value>) }
impl Value {
 pub fn object(&self) -> Res<&BTreeMap<String, Value>> {
  if let Self::Object(v)=self{Ok(v)}else{Err("需要 JSON 对象")}
 }
 pub fn get(&self,key:&str)->Option<&Value>{self.object().ok()?.get(key)}
 pub fn field(&self,key:&str)->Res<&Value>{self.get(key).ok_or("缺少必要字段")}
 pub fn at(&self,i:usize)->Res<&Value>{self.list()?.get(i).ok_or("数组索引越界")}
 pub fn list(&self)->Res<&[Value]>{if let Self::Array(v)=self{Ok(v)}else{Err("需要 JSON 数组")}}
 pub fn text(&self)->Res<&str>{if let Self::String(v)=self{Ok(v)}else{Err("需要 JSON 字符串")}}
 pub fn f(&self)->Res<f32>{match self{Self::Number(v)if v.abs()<=1.0e30=>Ok(*v as f32),_=>Err("数值无效")}}
 pub fn size(&self)->Res<usize>{
  match self{Self::Number(v) if (0.0..=u32::MAX as f64).contains(v)&&v.fract()==0.=>Ok(*v as usize),_=>Err("需要非负整数")}
 }
 pub fn number(&self,key:&str)->Res<usize>{self.field(key)?.size()}
 pub fn optional(&self,key:&str,default:usize)->Res<usize>{Ok(self.get(key).map(Value::size).transpose()?.unwrap_or(default))}
}
struct Reader<'a>{ data:&'a [u8], at:usize, count:usize }
impl Reader<'_>{
 fn peek(&self)->u8{self.data.get(self.at).copied().unwrap_or(0)}
 fn eat(&mut self,b:u8)->bool{if self.peek()!=b{return false}self.at+=1;true}
 fn spaces(&mut self){while matches!(self.peek(),b' '|b'\t'|b'\n'|b'\r'){self.at+=1;}}
 fn literal(&mut self,s:&[u8],v:Value)->Res<Value>{if !self.data[self.at..].starts_with(s){return Err("无效 JSON 常量")}self.at+=s.len();Ok(v)}
 fn hex(&mut self)->Res<u32>{
  let h=self.data.get(self.at..self.at+4).ok_or("截断的 Unicode 转义")?;
  self.at+=4;
  h.iter().try_fold(0u32,|n,&b|(b as char).to_digit(16).map(|v|n*16+v).ok_or("非法 Unicode 转义"))
 }
 fn string(&mut self)->Res<String>{
  if !self.eat(b'"'){return Err("需要带引号的 JSON 字符串")}
  let mut s=Vec::new();
  loop{
   let c=self.peek();if c<32{return Err("字符串截断或含非法控制符")}self.at+=1;
   match c{
    b'"'=>return String::from_utf8(s).map_err(|_|"非法 UTF-8"),
    b'\\'=>{
     let k=self.peek();self.at+=1;
     if k==b'u'{
      let mut v=self.hex()?;
      if (0xd800..=0xdbff).contains(&v){
       if !self.eat(b'\\')||!self.eat(b'u'){return Err("缺少 Unicode 代理项")}
       let low=self.hex()?;if !(0xdc00..=0xdfff).contains(&low){return Err("无效的 Unicode 代理项")}
       v=0x10000+((v-0xd800)<<10)+(low-0xdc00);
      }
      let ch=char::from_u32(v).ok_or("无效的 Unicode 码位")?;
      s.extend_from_slice(ch.encode_utf8(&mut [0;4]).as_bytes());
     }else{s.push(match k{b'"'|b'\\'|b'/'=>k,b'b'=>8,b'f'=>12,b'r'=>13,b't'=>9,b'n'=>10,_=>return Err("不支持的 JSON 转义")})}
    }
    _=>s.push(c)
   }
  }
 }
 fn digits(&mut self)->Res<()>{let start=self.at;while self.peek().is_ascii_digit(){self.at+=1;}if start==self.at{Err("JSON 数字不完整")}else{Ok(())}}
 fn numeric(&mut self)->Res<Value>{
  let start=self.at;self.eat(b'-');if !self.eat(b'0'){self.digits()?}
  if self.eat(b'.'){self.digits()?}
  if self.eat(b'e')||self.eat(b'E'){if !self.eat(b'+'){self.eat(b'-');}self.digits()?}
  let num=std::str::from_utf8(&self.data[start..self.at]).ok().filter(|s|s.len()<=128).and_then(|s|s.parse::<f64>().ok()).filter(|v|v.is_finite()).ok_or("JSON 数值溢出")?;
  Ok(Value::Number(num))
 }
 fn value(&mut self,depth:usize)->Res<Value>{
  self.count+=1;if depth>64||self.count>300000{return Err("JSON 层级或对象数量超限")}
  self.spaces();match self.peek(){
   b'n'=>self.literal(b"null",Value::Null),b't'=>self.literal(b"true",Value::Bool(true)),b'f'=>self.literal(b"false",Value::Bool(false)),
   b'"'=>Ok(Value::String(self.string()?)),
   b'-'|b'0'..=b'9'=>self.numeric(),
   b'['=>{self.at+=1;self.spaces();let mut a=Vec::new();if !self.eat(b']'){loop{
    a.push(self.value(depth+1)?);self.spaces();if self.eat(b']'){break}if !self.eat(b','){return Err("JSON 数组缺少逗号")}
   }}Ok(Value::Array(a))},
   b'{'=>{self.at+=1;self.spaces();let mut a=BTreeMap::new();if !self.eat(b'}'){loop{
    self.spaces();let key=self.string()?;self.spaces();if !self.eat(b':'){return Err("JSON 对象缺少冒号")}
    if a.insert(key,self.value(depth+1)?).is_some(){return Err("JSON 对象包含重复字段")}
    self.spaces();if self.eat(b'}'){break}if !self.eat(b','){return Err("JSON 对象缺少逗号")}
   }}Ok(Value::Object(a))},
   _=>Err("无效 JSON 值")
  }
 }
}
pub fn parse(data:&[u8])->Res<Value>{
 if data.len()>8*1024*1024{return Err("JSON 元数据超过 8 MiB")}
 let mut r=Reader{data,at:0,count:0};let v=r.value(0)?;r.spaces();
 if r.at!=data.len(){return Err("JSON 结束后含多余数据")}Ok(v)
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn utf8_escapes(){
  let j=parse(r#" {"位移": [-1.6e-3, 0, 42, null, true, false], "s": "\ud83d\ude80\n\"汉字"} "#.as_bytes()).unwrap();
  assert_eq!(j.field("s").unwrap().text().unwrap(),"🚀\n\"汉字");
  assert_eq!(j.field("位移").unwrap().at(2).unwrap().size(),Ok(42));
  assert!(j.field("位移").unwrap().at(0).unwrap().size().is_err());
 }
 #[test]fn invalid_document(){
  for s in [r#"{"a":0,"a":2}"#,r#""\uD800""#,r#""\uDE02""#,"[1,]","1.","00","true false","1e600","+.3","[-1","\"\\","[",r#"{"a":}"#]{assert!(parse(s.as_bytes()).is_err(),"{s}")}
  assert!(parse(&[b'[';80]).is_err());assert!(parse(&[34,255,34]).is_err());
 }
}
