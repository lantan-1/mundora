// Copyright Epic Games, Inc. All Rights Reserved.
// Use of this file is governed by the Unreal Engine End User License Agreement in LICENSE.txt (https://www.unrealengine.com/eula), unless a custom license from Epic governs your use.
// Rust subset of UE 5.9 PackageFileSummary.cpp. Reads metadata only. No UObject deserialization.
use crate::quote;
use std::{io::Read, path::Path};
type R<T> = std::result::Result<T, &'static str>;
pub(crate) struct Cursor<'a> {
	pub(crate) buf: &'a [u8],
	pub(crate) pos: usize,
}
impl<'a> Cursor<'a> {
	pub(crate) fn bytes(&mut self, n: usize) -> R<&'a [u8]> {
		let end = self.pos.checked_add(n).ok_or("偏移溢出")?;
		let data = self.buf.get(self.pos..end).ok_or("资产头截断或超出读取范围")?;
		self.pos = end;
		Ok(data)
	}
	pub(crate) fn num(&mut self) -> R<i32> {
		Ok(i32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))
	}
	pub(crate) fn string(&mut self) -> R<String> {
		let n = self.num()?;
		if !(-65536..=65536).contains(&n) {
			return Err("字符串长度异常");
		}
		if n == 0 {
			return Ok(String::new());
		}
		if n < 0 {
			let mut units = self
				.bytes((-n * 2) as usize)?
				.chunks_exact(2)
				.map(|p| u16::from_le_bytes([p[0], p[1]]))
				.collect::<Vec<_>>();
			if units.pop() != Some(0) {
				return Err("缺少 UTF-16 终止符");
			}
			return String::from_utf16(&units).map_err(|_| "UTF-16 无效");
		}
		let s = self.bytes(n as usize)?;
		if s.last() != Some(&0) {
			return Err("缺少字符串终止符");
		}
		Ok(String::from_utf8_lossy(&s[..s.len() - 1]).into_owned())
	}
	fn table(&mut self, limit: usize) -> R<(usize, usize)> {
		let count = self.num()?;
		let offset = self.num()?;
		if count < 0
			|| count as usize > limit / 4
			|| count > 0 && (offset < 32 || offset as usize > limit.saturating_sub(count as usize * 4))
		{
			return Err("表范围超出包头");
		}
		Ok((count as usize, offset as usize))
	}
}
pub fn probe(path: &Path) -> R<String> {
	let f = std::fs::File::open(path).map_err(|_| "无法打开资产")?;
	let mut data = Vec::new();
	f.take(32 * 1024 * 1024)
		.read_to_end(&mut data)
		.map_err(|_| "读取失败")?;
	inspect(&data)
}
pub(crate) type Guid = [u32; 4];
pub(crate) type Versions = std::collections::BTreeMap<Guid, i32>;

fn custom_versions(c: &mut Cursor) -> R<Versions> {
    let count = c.num()?;
    if !(0..=16384).contains(&count) { return Err("自定义版本数量异常"); }
    // FCustomVersionContainer::Optimized is an array of (FGuid, int32).
    // FGuid serializes four little-endian uint32s, not network-order UUID bytes.
    let mut entries = Versions::new();
    for _ in 0..count {
        let key = [c.num()? as u32, c.num()? as u32, c.num()? as u32, c.num()? as u32];
        if entries.insert(key, c.num()?).is_some() { return Err("重复的自定义版本 GUID"); }
    }
    Ok(entries)
}

pub(crate) struct Summary{
 pub versions:Versions,
 pub legacy:i32,pub ue4:i32,pub ue5:i32,pub header:usize,pub name:String,pub flags:u32,
 pub names:Vec<String>, pub exports:usize, pub export_offset:usize,pub imports:usize,pub import_offset:usize,pub depends:usize,
}
pub(crate) fn summary(data:&[u8])->R<Summary>{
	let mut c = Cursor { buf: data, pos: 0 };
	if c.num()? as u32 != 0x9E2A83C1 {
		return Err("仅支持小端传统 UE 包，不支持容器或其他格式");
	}
	let raw = c.num()?;
	let legacy = if raw == 247 {
		-9
	} else if raw < 0 {
		raw as i8 as i32
	} else {
		raw
	};
	if !matches!(legacy, -8 | -9) {
		return Err("暂不支持此 LegacyFileVersion");
	}
	let _ue3 = c.num()?;
	let ue4 = c.num()?;
	let ue5 = c.num()?;
	let licensee = c.num()?;
	if !(1000..=1018).contains(&ue5) || ue4 < 522 || licensee != 0 {
		return Err("需要版本化、非定制的 UE5 资产");
	}
	let mut header = 0;
	if ue5 >= 1016 {
		c.bytes(20)?;
		header = c.num()?;
	}
    let versions = custom_versions(&mut c)?;
	if ue5 < 1016 {
		header = c.num()?;
	}
	if header < 32 || header as usize > data.len() {
		return Err("包头超过文件或 32 MiB 上限");
	}
	c.buf = &data[..header as usize];
	let name = c.string()?;
	let flags = c.num()? as u32;
	if flags & 0x00000200 != 0 {
		return Err("暂不支持已烘焙的资产");
	}
	let (names, offset) = c.table(c.buf.len())?;
	if ue5 >= 1008 {
		c.bytes(8)?;
	}
	if flags & 0x80000000 == 0 {
		c.string()?;
	}
	c.bytes(8)?;
	let (exports, export_offset) = c.table(c.buf.len())?;
	let (imports, import_offset) = c.table(c.buf.len())?;
 if ue5>=1015{c.bytes(16)?;}
 if ue5>=1014{c.bytes(4)?;}
 let depends=c.num()? as usize;
	if names > 0 && offset < c.pos {
		return Err("名称表覆盖摘要");
	}
 if names>350000||exports>125000||imports>125000{return Err("包内对象数量过多")}
 c.pos=offset;let mut strings=Vec::with_capacity(names);
 for _ in 0..names{
  let n=c.string()?;c.bytes(4)?;if n.len()>4096{return Err("FName 长度超限")}strings.push(n)
 }
 Ok(Summary{versions,legacy,ue4,ue5,header:header as usize,name,flags,names:strings,exports,export_offset,imports,import_offset,depends})
}
pub(crate) fn inspect(data: &[u8]) -> R<String> {
 let Summary{versions,legacy,ue4,ue5,header,name,names:strings,exports,imports,..}=summary(data)?;
 let custom=versions.iter().map(|([a,b,c,d],ver)|
     format!(r#""{a:08X}-{b:08X}-{c:08X}-{d:08X}":{ver}"#)).collect::<Vec<_>>().join(",");
 let names=strings.len();
	let mut paths = std::collections::BTreeSet::new();
	let mut mesh = false;
	let mut texture = false;
 let mut skeleton = false;
	for n in strings {
		if n == "StaticMesh" {
			mesh = true;
		}
		if n=="SkeletalMesh"{skeleton=true;}
  if n == "Texture2D" {
			texture = true;
		}
		if n.starts_with('/') && paths.len() < 32 {
			paths.insert(quote(&n));
		}
	}
	Ok(format!(
		r#"{{"scope":"summary_and_names","legacy":{legacy},"ue4":{ue4},"ue5":{ue5},"header_bytes":{header},"custom_versions":{{{custom}}},"package":{},"names":{names},"imports":{imports},"exports":{exports},"has_static_mesh_name":{mesh},"has_texture2d_name":{texture},"has_skeletal_mesh_name":{skeleton},"path_names":[{}]}}"#,
		quote(&name),
		paths.into_iter().collect::<Vec<_>>().join(",")
	))
}
#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn bad_input() {
		for n in 0..64 {
			assert!(inspect(&vec![0u8; n]).is_err())
		}
	}
	#[test]
	fn unsupported_version() {
		let v = [0x9e2a83c1u32, (-9i32) as u32, 864, 522, 1100, 0]
			.into_iter()
			.flat_map(u32::to_le_bytes)
			.collect::<Vec<_>>();
		assert!(inspect(&v).unwrap_err().contains("版本化"))
	}
	#[test]
	fn utf16_name() {
		let b = [254, 255, 255, 255, 0x77, 0x6d, 0, 0];
		assert_eq!(Cursor { buf: &b, pos: 0 }.string().unwrap(), "海")
	}
}
