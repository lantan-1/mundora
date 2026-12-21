use crate::{Result, json::Json};
use std::borrow::Cow;

pub struct Document<'a> {
    pub root: &'a Json,
    pub buffers: Vec<Cow<'a, [u8]>>,
}

struct Accessor<'a> {
    bytes: &'a [u8],
    stride: usize,
    count: usize,
    component: usize,
    normalized: bool,
}

impl Document<'_> {
    fn accessor(&self, id: &Json, shape: &str, width: usize) -> Result<Accessor<'_>> {
        self.accessor_norm(id, shape, width, false)
    }

    fn accessor_norm(&self, id: &Json, shape: &str, width: usize,
                     allow_normalized: bool) -> Result<Accessor<'_>> {
        let a = self.root.at("accessors", id.index()?)?;
        let normalized = match a.get("normalized")? {
            None | Some(Json::Bool(false)) => false,
            Some(Json::Bool(true)) if allow_normalized => true,
            _ => return Err("sparse or normalized accessor unsupported".into()),
        };
        if a.get("sparse")?.is_some() {
            return Err("sparse or normalized accessor unsupported".into());
        }
        if a.field("type")?.string()? != shape {
            return Err(format!("expected {shape} accessor"));
        }
        let component = a.field("componentType")?.index()?;
        let size = match (shape, component) {
            ("SCALAR", 5123) => 2,
            ("SCALAR", 5125) => 4,
            ("VEC2" | "VEC3", 5126) => 4 * width,
            ("VEC4", 5121) => 4,
            ("VEC4", 5123) => 8,
            ("VEC4", 5126) => 16,
            ("MAT4", 5126) => 64,
            _ => return Err(format!("unsupported {shape} componentType {component}")),
        };
        let view = self.root.at("bufferViews", a.field("bufferView")?.index()?)?;
        let buf = self.buffers.get(view.field("buffer")?.index()?).ok_or("bad buffer index")?;
        let start = view.uint("byteOffset", 0)?;
        let length = view.field("byteLength")?.index()?;
        let offset = a.uint("byteOffset", 0)?;
        let data = buf.get(start..).and_then(|s| s.get(..length)).and_then(|s| s.get(offset..))
            .ok_or("bufferView or accessor outside buffer")?;
        let stride = view.uint("byteStride", size)?;
        let count = a.field("count")?.index()?;
        if stride < size || stride > 252 || (shape != "SCALAR" && !stride.is_multiple_of(4)) {
            return Err("invalid byteStride".into());
        }
        // The last element needs no trailing stride padding. Check before allocation.
        if count == 0 || data.len() < size || count - 1 > (data.len() - size) / stride {
            return Err("accessor exceeds bufferView or is empty".into());
        }
        Ok(Accessor { bytes: data, stride, count, component, normalized })
    }

    pub fn attribute<const N: usize>(&self, id: &Json) -> Result<Attribute<'_, N>> {
        let shape = match N {
            2 => "VEC2",
            3 => "VEC3",
            _ => return Err("invalid attribute width".into()),
        };
        self.accessor(id, shape, N).map(Attribute)
    }

    pub fn indices(&self, id: Option<&Json>, vertices: usize) -> Result<Vec<u32>> {
        let Some(id) = id else {
            return Ok((0..vertices as u32).collect());
        };
        let a = self.accessor(id, "SCALAR", 1)?;
        a.bytes.chunks(a.stride).take(a.count).map(|item| {
            let index = if a.component == 5123 {
                u16::from_le_bytes(item[..2].try_into().unwrap()) as u32
            } else {
                u32::from_le_bytes(item[..4].try_into().unwrap())
            };
            if index as usize >= vertices {
                return Err(format!("index {index} outside POSITION"));
            }
            Ok(index)
        }).collect()
    }
}

impl Document<'_> {
    /// JOINTS_n: VEC4 of UNSIGNED_BYTE (5121) or UNSIGNED_SHORT (5123).
    /// Values index into the skin's `joints` array, not node indices.
    pub fn joints(&self, id: &Json) -> Result<Vec<[u16; 4]>> {
        let a = self.accessor(id, "VEC4", 4)?;
        if !matches!(a.component, 5121 | 5123) {
            return Err(format!("JOINTS_0 componentType {} unsupported", a.component));
        }
        Ok(a.bytes.chunks(a.stride).take(a.count).map(|item| {
            std::array::from_fn(|i| if a.component == 5121 {
                item[i] as u16
            } else {
                u16::from_le_bytes(item[2 * i..2 * i + 2].try_into().unwrap())
            })
        }).collect())
    }

    /// WEIGHTS_n: VEC4 float, or normalized UNSIGNED_BYTE/SHORT per spec.
    /// 单组可全零（8 影响顶点的影响可能全在另一组），合并后
    /// 总和 >0 由 primitive 校验。
    pub fn weights(&self, id: &Json) -> Result<Vec<[f32; 4]>> {
        let a = self.accessor_norm(id, "VEC4", 4, true)?;
        let read: fn(&[u8], usize) -> f32 = match (a.component, a.normalized) {
            (5126, false) => |b, i| f32::from_le_bytes(b[4 * i..4 * i + 4].try_into().unwrap()),
            (5121, true) => |b, i| b[i] as f32 / 255.0,
            (5123, true) => |b, i| {
                u16::from_le_bytes(b[2 * i..2 * i + 2].try_into().unwrap()) as f32 / 65535.0
            },
            _ => return Err(format!(
                "WEIGHTS componentType {} normalized={} unsupported", a.component, a.normalized)),
        };
        a.bytes.chunks(a.stride).take(a.count).map(|item| {
            let w = std::array::from_fn(|i| read(item, i));
            if !w.iter().all(|x| x.is_finite() && *x >= 0.0) {
                return Err("invalid skin weight".into());
            }
            Ok(w)
        }).collect()
    }

    /// inverseBindMatrices: MAT4 float, column-major as stored in the file.
    pub fn matrices(&self, id: &Json) -> Result<Vec<[f32; 16]>> {
        let a = self.accessor(id, "MAT4", 4)?;
        a.bytes.chunks(a.stride).take(a.count).map(|item| {
            let m = std::array::from_fn(|i| {
                f32::from_le_bytes(item[4 * i..4 * i + 4].try_into().unwrap())
            });
            if !m.iter().all(|x| x.is_finite()) {
                return Err("non-finite inverse bind matrix".into());
            }
            Ok(m)
        }).collect()
    }
}

pub struct Attribute<'a, const N: usize>(Accessor<'a>);

impl<const N: usize> Attribute<'_, N> {
    pub fn count(&self) -> usize {
        self.0.count
    }

    pub fn read(&self, index: usize) -> Result<[f32; N]> {
        let start = index * self.0.stride;
        let values = std::array::from_fn(|i| {
            let pos = start + 4 * i;
            f32::from_le_bytes(self.0.bytes[pos..pos + 4].try_into().unwrap())
        });
        if !values.iter().all(|x| x.is_finite()) {
            return Err("non-finite vertex attribute".into());
        }
        Ok(values)
    }
}
