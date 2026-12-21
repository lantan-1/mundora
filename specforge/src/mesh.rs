// Copyright Epic Games, Inc. All Rights Reserved.
// Use of this file is governed by the Unreal Engine End User License Agreement in LICENSE.txt (https://www.unrealengine.com/eula), unless a custom license from Epic governs your use.
// Limited Rust reader for UE CompressedBuffer and dense MeshDescription attribute arrays.
use crate::{
	geometry::Mesh,
	oodle::Codec,
	package::Cursor,
};
use std::path::Path;
type R<T> = std::result::Result<T, &'static str>;
pub fn crc32(buf: &[u8]) -> u32 {
	let mut crc = !0u32;
	for b in buf {
		crc ^= *b as u32;
		for _ in 0..8 {
			crc = (crc >> 1) ^ (0xedb88320 & ((crc & 1).wrapping_neg()))
		}
	}
	!crc
}
fn be32(b: &[u8]) -> usize {
	u32::from_be_bytes(b[..4].try_into().unwrap()) as usize
}
fn be64(b: &[u8]) -> u64 {
	u64::from_be_bytes(b[..8].try_into().unwrap())
}
// FPackageTrailer v2, CoreUObject/Public/UObject/PackageTrailer.h. This reader
// accepts exactly one local payload. External and virtualized entries require UE.
fn trailer(data:&[u8])->R<Option<(usize,usize)>>{
	if data.len()<20 {return Ok(None)}
	let foot=&data[data.len()-20..];
	let u64le=|s:&[u8]|u64::from_le_bytes(s[..8].try_into().unwrap());
	let u32le=|s:&[u8]|u32::from_le_bytes(s[..4].try_into().unwrap());
	if u64le(foot)!=0x29bfca045138de76{return Ok(None)}
	let n=u64le(&foot[8..]);
	if n<161||n>data.len() as u64{return Err("无效的 UE 包尾长度")}
	let start=data.len()-n as usize;let h=&data[start..];
	if u64le(h)!=0xd1c43b2e80a5f697||u32le(&h[8..])!=2||u32le(&h[12..])!=77||u32le(&h[24..])!=1{return Err("需要版本 2 的单数据块包尾")}
	let e=&h[28..77];let size=u64le(&h[16..]);
	if size!=n-97||u64le(&e[20..])!=0||u64le(&e[28..])!=size||e[48]!=0{return Err("不支持外置、虚拟化或偏移异常的包尾")}
	let c=&h[77..];if !c.starts_with(&[0xb7,0x75,0x63,0x62])||e[..20]!=c[32..52]||be64(&c[16..])!=u64le(&e[36..])||be64(&c[24..])!=size{return Err("包尾描述与压缩块不一致")}
	Ok(Some((start+77,data.len()-20)))
}
pub(crate) fn payload(data: &[u8], codec: &Codec) -> R<Vec<u8>> {
	if !data.ends_with(&0x9e2a83c1u32.to_le_bytes()) {
		return Err("需要带结束标记的完整内联包");
	}
	let mut end = data.len() - 4;
	let mut offset = trailer(data)?;
	if offset.is_none(){
	// A saved inline mesh may be followed by empty bulk data descriptors.
	while end>=64{
		let h=&data[end-64..end];
		if !h.starts_with(&[0xb7,0x75,0x63,0x62])||be64(&h[16..])!=0||be64(&h[24..])!=64||crc32(&h[8..]) as usize!=be32(&h[4..]){break}
		end-=64;
	}
	for (pos, magic) in data[..end].windows(4).enumerate() {
		if magic != [0xb7, 0x75, 0x63, 0x62] || pos + 64 > end {
			continue;
		}
		let hdr = &data[pos..pos + 64];
		let raw = be64(&hdr[16..]);
		if raw == 0 || raw > 32 * 1024 * 1024 || be64(&hdr[24..]) != (end - pos) as u64 {
			continue;
		}
		let mut descriptor = [0u8; 36];
		descriptor[..20].copy_from_slice(&hdr[32..52]);
		descriptor[20..28].copy_from_slice(&raw.to_le_bytes());
		descriptor[28..].copy_from_slice(&(pos as u64).to_le_bytes());
		if data[pos.saturating_sub(65536)..pos]
			.windows(36)
			.any(|window| window == descriptor)
		{
			if offset.replace((pos,end)).is_some() {
				return Err("存在多个候选内联网格");
			}
		}
	}
	}
	let (start,end) = offset.ok_or("未找到受支持的单个本地数据块")?;
	let h = &data[start..end];
	if be64(&h[16..])==0||be64(&h[16..])>32*1024*1024{return Err("解压尺寸超出 32 MiB 限制")}
	let len = be64(&h[16..]) as usize;
	if h[8] == 0 && h.len() == 64 + len && crc32(&h[8..64]) as usize == be32(&h[4..]) {
		return Ok(h[64..].to_vec());
	}
	if h[8] != 3 || !(12..=24).contains(&h[11]) {
		return Err("不支持的压缩方法或块大小");
	}
	let stride = 1usize << h[11];
	let n = be32(&h[12..]);
	if n != len.div_ceil(stride) || 64 + n * 4 > h.len() {
		return Err("数据块数量异常");
	}
	let mut cursor = 64 + n * 4;
	if crc32(&h[8..cursor]) as usize != be32(&h[4..]) {
		return Err("压缩头 CRC 错误");
	}
	let mut raw = vec![0u8; len];
	for (i, block) in raw.chunks_mut(stride).enumerate() {
		let size = be32(&h[64 + 4 * i..]);
		if size == 0 || size > block.len() || size > h.len() - cursor {
			return Err("压缩块长度异常");
		}
		let input = &h[cursor..cursor + size];
		if size == block.len() {
			block.copy_from_slice(input)
		} else {
			codec.decode(input, block)?
		}
		cursor += size;
	}
	if cursor != h.len() {
		return Err("压缩数据末尾不匹配");
	}
	Ok(raw)
}
fn count(c: &mut Cursor, limit: usize) -> R<usize> {
	let n = c.num()? as usize;
	if n > limit {
		Err("属性数量或维度超出支持范围")
	} else {
		Ok(n)
	}
}
fn floats<const N: usize>(raw: &[u8]) -> Vec<[f32; N]> {
	raw.chunks_exact(N * 4)
		.map(|p| std::array::from_fn(|i| f32::from_le_bytes(p[i * 4..i * 4 + 4].try_into().unwrap())))
		.collect()
}
fn integer(raw: &[u8]) -> Vec<u32> {
	raw.chunks_exact(4)
		.map(|p| u32::from_le_bytes(p.try_into().unwrap()))
		.collect()
}
pub fn parse(data: &[u8]) -> R<Mesh> {
	let mut c = Cursor { buf: data, pos: 0 };
	let mut m = Mesh::default();
	let mut seen = std::collections::BTreeSet::new();
    let mut groups=vec![];
	for _ in 0..count(&mut c, 32)? {
		let group = c.string()?;
		if !seen.insert(group.clone()) {
			return Err("重复元素组");
		}
		for layer in 0..count(&mut c, 16)? {
			let n = count(&mut c, 1_000_000)?;
			let allocated = c.bytes(n.div_ceil(32) * 4)?;
			if c.num()? != 0 || count(&mut c, 1_000_000)? != n || (0..n).any(|i| allocated[i / 8] & (1 << (i % 8)) == 0)
			{
				return Err("暂不支持稀疏元素表");
			}
			let mut attrs = std::collections::BTreeSet::new();
			for _ in 0..count(&mut c, 64)? {
				let name = c.string()?.trim_end().to_owned();
				if !attrs.insert(name.clone()) {
					return Err("重复网格属性");
				}
				let ty = count(&mut c, 6)?;
				let dim = count(&mut c, 16)?;
				if dim == 0 || n != count(&mut c, 1_000_000)? {
					return Err("不支持可变长或不等长属性");
				}
				let width = [16, 12, 8, 4, 4, 1, 0][ty];
				for channel in 0..count(&mut c, 16)? {
					if count(&mut c, 16)? != dim {
						return Err("通道维度不符");
					}
					if ty == 6 {
						if count(&mut c, 1_000_000)? != n * dim {
							return Err("名称通道长度不符");
						}
						for _ in 0..n * dim {
							c.string()?;
						}
						continue;
					}
					if count(&mut c, 16)? != width || count(&mut c, 16_000_000)? != n * dim {
						return Err("属性通道长度不匹配");
					}
					let raw = c.bytes(width * n * dim)?;
					if channel != 0 || layer != 0 {
						continue;
					}
					match (group.as_str(), name.as_str(), ty, dim) {
						("Vertices", "Position", 1, 1) => m.points = floats(raw),
						("VertexInstances", "VertexIndex", 4, 1) => m.index = integer(raw),
						("VertexInstances", "Normal", 1, 1) => m.normals = floats(raw),
						("VertexInstances", "TextureCoordinate", 2, 1) => m.uv = floats(raw),
                        ("Triangles","PolygonGroupIndex",4,1)=>groups=integer(raw),
						("Triangles", "VertexInstanceIndex", 4, 3) => {
							m.triangles = integer(raw).chunks_exact(3).map(|v| [v[0], v[1], v[2]]).collect()
						}
						_ => {}
					}
				}
				if ty == 6 {
					c.string()?;
				} else {
					c.bytes(width.max(4))?;
				}
				c.bytes(4)?;
			}
		}
	}
	// Some editor bulk payloads have a short zero-filled reserve after Elements.
	// Do not accept unparsed attributes or any nonzero trailer.
	if data.len()-c.pos>65535||data[c.pos..].iter().any(|&b|b!=0){
		return Err("MeshDescription 尾部有未识别数据");
	}
    m.assign_groups(&groups)?;
	m.check()?;
	Ok(m)
}
pub fn load(path: &Path, codec: &Codec) -> R<Mesh> {
	let size = std::fs::metadata(path).map_err(|_| "找不到 UE 网格文件")?.len();
	if size > 64 * 1024 * 1024 {
		return Err("样本超出 64 MiB 读取上限");
	}
	let data = std::fs::read(path).map_err(|_| "读取网格文件失败")?;
	let table=crate::linker::Table::open(&data)?;
	if !table.exports.iter().any(|e|table.class(e)=="StaticMesh") {
		return Err("导出表不含 StaticMesh");
	}
	parse(&payload(&data, codec)?)
}
pub fn stats(m: &Mesh) -> String {
	let (lo, hi) = m.bounds();
	format!(
		r#"{{"positions":{},"instances":{},"triangles":{},"normals":{},"uv0":{},"material_slots":{},"used_slots":{:?},"bounds_cm":[{:?},{:?}]}}"#,
		m.points.len(),
		m.index.len(),
		m.triangles.len(),
		m.normals.len(),
		m.uv.len(),
        m.slots_count(),m.used_slots(),
		lo,
		hi
	)
}
#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn rejects_broken_description() {
		for n in 0..128 {
			assert!(parse(&vec![255; n]).is_err())
		}
	}
	#[test]
	fn crc_fixture() {
		assert_eq!(crc32(b"123456789"), 0xcbf43926);
	}
	#[test]
	fn bad_vertex_index() {
		let m = Mesh {
            slots:vec![],
			points: vec![[0.; 3]; 3],
			index: vec![0, 1, 9],
			triangles: vec![[0, 1, 2]],
			normals: vec![[0.; 3]; 3],
			uv: vec![[0.; 2]; 3],
		};
		assert!(m.check().is_err())
	}
}
