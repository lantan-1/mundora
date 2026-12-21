use crate::geometry::Mesh;
use std::convert::TryInto;
pub const NAMES: [&str; 5] = ["Cube", "Cylinder", "Cone", "Sphere", "Plane"];
pub const MAX: usize = 12 * 1024 * 1024;
pub type R<T> = Result<T, &'static str>;
#[derive(Debug, Clone)]
pub struct Prop {
	pub id: u8,
	pub p: [f32; 3],
	pub s: [f32; 3],
	pub yaw: f32,
	pub color: u32,
}
#[derive(Debug)]
pub struct World {
	pub title: String,
	pub w: usize,
	pub h: usize,
	pub start: usize,
	pub exit: usize,
	pub stars: Vec<usize>,
	pub cells: Vec<u8>,
	pub moves: Vec<[(usize, u8); 4]>,
	pub hints: Vec<i8>,
	pub solution: Vec<u8>,
	pub meshes: Vec<Mesh>,
	pub props: Vec<Prop>,
	pub yaw: f32,
	pub pitch: f32,
}
pub fn crc32(s: &[u8]) -> u32 {
	let mut c = !0u32;
	for &b in s {
		c ^= b as u32;
		for _ in 0..8 {
			c = (c >> 1) ^ (0xedb88320 & ((c & 1).wrapping_neg()))
		}
	}
	!c
}
struct Input<'a>(&'a [u8]);
impl<'a> Input<'a> {
	fn take(&mut self, n: usize) -> R<&'a [u8]> {
		if n > self.0.len() {
			return Err("数据包截断");
		}
		let (a, b) = self.0.split_at(n);
		self.0 = b;
		Ok(a)
	}
	fn byte(&mut self) -> R<u8> {
		Ok(self.take(1)?[0])
	}
	fn word(&mut self) -> R<u32> {
		Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
	}
	fn count(&mut self, max: usize) -> R<usize> {
		let v = self.word()? as usize;
		if v > max {
			Err("数据数量越界")
		} else {
			Ok(v)
		}
	}
	fn f(&mut self) -> R<f32> {
		let x = f32::from_bits(self.word()?);
		if x.is_finite() && x.abs() <= 1.0e8 {
			Ok(x)
		} else {
			Err("世界数据数值错误")
		}
	}
	fn pt(&mut self) -> R<[f32; 3]> {
		Ok([self.f()?, self.f()?, self.f()?])
	}
}
impl World {
	pub fn xy(&self, i: usize) -> (f32, f32) {
		(
			(i % self.w) as f32 - (self.w - 1) as f32 * 0.5,
			(i / self.w) as f32 - (self.h - 1) as f32 * 0.5,
		)
	}
	pub fn all(&self) -> u8 {
		(1 << self.stars.len()) - 1
	}
	pub fn encode(&self) -> Vec<u8> {
		let mut v = b"SFG2".to_vec();
		let word = |v: &mut Vec<u8>, n: usize| v.extend_from_slice(&(n as u32).to_le_bytes());
		let floats = |v: &mut Vec<u8>, f: &[f32]| {
			for x in f {
				v.extend(x.to_le_bytes())
			}
		};
		word(&mut v, self.title.len());
		v.extend(self.title.as_bytes());
		v.extend([
			self.w as u8,
			self.h as u8,
			self.start as u8,
			self.exit as u8,
			self.stars.len() as u8,
		]);
		for n in &self.stars {
			v.push(*n as u8)
		}
		v.extend(&self.cells);
		for &(n, m) in self.moves.iter().flatten() {
			v.extend([n as u8, m])
		}
		v.extend(self.hints.iter().map(|&x| x as u8));
		word(&mut v, self.solution.len());
		v.extend(&self.solution);
		floats(&mut v, &[self.yaw, self.pitch]);
		word(&mut v, self.props.len());
		for p in &self.props {
			v.push(p.id);
			floats(&mut v, &p.p);
			floats(&mut v, &p.s);
			floats(&mut v, &[p.yaw]);
			v.extend(p.color.to_le_bytes())
		}
		for m in &self.meshes {
			for n in [m.points.len(), m.index.len(), m.triangles.len()] {
				word(&mut v, n)
			}
			for p in &m.points {
				floats(&mut v, p)
			}
			for i in &m.index {
				v.extend(i.to_le_bytes())
			}
			for i in m.triangles.iter().flatten() {
				v.extend(i.to_le_bytes())
			}
			for p in &m.normals {
				floats(&mut v, p)
			}
			for p in &m.uv {
				floats(&mut v, p)
			}
		}
		let check = crc32(&v);
		v.extend(check.to_le_bytes());
		v
	}
	pub fn read(data: &[u8]) -> R<Self> {
		if data.len() < 24 || data.len() > MAX || &data[..4] != b"SFG2" {
			return Err("世界数据包头无效");
		}
		let (body, check) = data.split_at(data.len() - 4);
		if crc32(body).to_le_bytes() != check {
			return Err("世界数据 CRC 错误");
		}
		let mut c = Input(&body[4..]);
		let t = c.count(96)?;
		let title = std::str::from_utf8(c.take(t)?).map_err(|_| "标题无效")?.to_string();
		let w = c.byte()? as usize;
		let h = c.byte()? as usize;
		let n = w * h;
		let start = c.byte()? as usize;
		let exit = c.byte()? as usize;
		let k = c.byte()? as usize;
		if !(3..=16).contains(&w) || !(2..=12).contains(&h) || !(1..=6).contains(&k) || start >= n || exit >= n {
			return Err("地图尺寸或端点错误");
		}
		let stars = c.take(k)?.iter().map(|i| *i as usize).collect::<Vec<_>>();
		let cells = c.take(n)?.to_vec();
		if stars.iter().any(|&p| p >= n || cells[p] != b'*') || cells[start] != b'S' || cells[exit] != b'E' {
			return Err("地图内容不匹配");
		}
		let mut moves = vec![[(0usize, 0u8); 4]; n];
		for e in moves.iter_mut().flatten() {
			*e = (c.byte()? as usize, c.byte()?);
			if e.0 >= n || e.1 >= (1 << k) {
				return Err("移动表越界");
			}
		}
		let hints = c.take(n << k)?.iter().map(|i| *i as i8).collect::<Vec<_>>();
		if hints.iter().any(|&i| !(-1..=4).contains(&i)) {
			return Err("提示方向无效");
		}
		let len = c.count(n << k)?;
		let solution = c.take(len)?.to_vec();
		if !solution.iter().all(|d| *d < 4) {
			return Err("解法编码无效");
		}
		let yaw = c.f()?;
		let pitch = c.f()?;
		if yaw.abs() > 38. || !(38.0..=70.0).contains(&pitch) {
			return Err("相机参数超限");
		}
		let mut props = vec![];
		for _ in 0..c.count(128)? {
			let p = Prop {
				id: c.byte()?,
				p: c.pt()?,
				s: c.pt()?,
				yaw: c.f()?,
				color: c.word()?,
			};
			if p.id >= 5 || p.s.iter().any(|s| *s <= 0. || *s > 20.) || p.p.iter().any(|v| v.abs() > 40.) {
				return Err("场景实例超出支持范围");
			}
			props.push(p)
		}
		let mut meshes = vec![];
		for _ in NAMES {
			let mut m = Mesh::default();
			let np = c.count(32000)?;
			let ni = c.count(100000)?;
			let nt = c.count(5000)?;
			for _ in 0..np {
				m.points.push(c.pt()?)
			}
			for _ in 0..ni {
				m.index.push(c.word()?)
			}
			for _ in 0..nt {
				m.triangles.push([c.word()?, c.word()?, c.word()?])
			}
			for _ in 0..ni {
				m.normals.push(c.pt()?)
			}
			for _ in 0..ni {
				m.uv.push([c.f()?, c.f()?])
			}
			m.check()?;
			meshes.push(m);
		}
		if !c.0.is_empty() {
			return Err("世界数据尾部多余");
		}
		let obj = Self {
			title,
			w,
			h,
			start,
			exit,
			stars,
			cells,
			moves,
			hints,
			solution,
			meshes,
			props,
			yaw,
			pitch,
		};
		let (mut cell, mut mask) = (start, 0);
		for &d in &obj.solution {
			let (p, b) = obj.moves[cell][d as usize];
			mask |= b;
			cell = p;
		}
		if cell != exit || mask != obj.all() {
			return Err("解法回放未通关");
		}
		Ok(obj)
	}
}
pub struct State {
	pub pos: usize,
	pub mask: u8,
	pub history: Vec<(usize, u8)>,
	pub hint: Option<usize>,
	pub turn: i32,
	pub feedback: u8,
	pub from: usize,
	pub progress: f32,
}
impl State {
	pub fn new(w: &World) -> Self {
		Self {
			pos: w.start,
			mask: 0,
			history: vec![],
			hint: None,
			turn: 0,
			feedback: 0,
			from: w.start,
			progress: 1.,
		}
	}
	pub fn won(&self, w: &World) -> bool {
		self.pos == w.exit && self.mask == w.all()
	}
	pub fn action(&mut self, w: &World, key: u8) {
		self.feedback = 0;
		self.hint = None;
		match key {
			0..=3 if !self.won(w) => {
				let d = (key as i32 - self.turn).rem_euclid(4) as usize;
				let (to, bits) = w.moves[self.pos][d];
				if to == self.pos {
					self.feedback = 1;
					return;
				}
				self.history.push((self.pos, self.mask));
				self.from = self.pos;
				self.pos = to;
				self.mask |= bits;
				self.progress = 0.;
			}
			4 => {
				if let Some((i, b)) = self.history.pop() {
					self.pos = i;
					self.from = i;
					self.mask = b;
					self.progress = 1.
				}
			}
			5 => *self = Self::new(w),
			6 => {
				let d = w.hints[self.pos + self.mask as usize * w.cells.len()];
				if (0..4).contains(&d) {
					self.hint = Some(w.moves[self.pos][d as usize].0);
					self.feedback = 3 + ((d as i32 + self.turn).rem_euclid(4)) as u8
				} else {
					self.feedback = 2
				}
			}
			7 | 8 => {
				self.turn = (self.turn + if key == 7 { 3 } else { 1 }) % 4;
			}
			_ => {}
		}
	}
}
