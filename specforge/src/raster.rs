//! Orthographic triangle rasterizer shared by headless, Win64 and Wasm.
use crate::{
	island,
	world::{Prop, State, World},
};
const SH: usize = 1024;
const WATER: f32 = -1.07;
const LX: f32 = -0.68;
const LY: f32 = -0.42;
#[derive(Clone, Copy, Default)]
struct V {
	x: f32,
	y: f32,
	z: f32,
	lit: f32,
}
#[derive(Clone, Copy)]
struct Cam {
	ca: f32,
	sa: f32,
	sp: f32,
	cp: f32,
	zoom: f32,
	x: f32,
	y: f32,
}
impl Cam {
	fn new(w: &World, turn: i32, width: usize, height: usize) -> Self {
		let (sa, ca) = (w.yaw.to_radians() + std::f32::consts::FRAC_PI_2 * turn as f32).sin_cos();
		let (sp, cp) = w.pitch.to_radians().sin_cos();
		let wf = w.w as f32;
		let hf = w.h as f32;
		let zoom = (width as f32 * 0.73 / (wf * ca.abs() + hf * sa.abs()))
			.min(height as f32 * 0.755 / ((wf * sa.abs() + hf * ca.abs()) * sp + 0.89 * cp))
			.min(width as f32 * 0.115);
		Self {
			sa,
			ca,
			sp,
			cp,
			zoom,
			x: width as f32 * 0.5,
			y: height as f32 * 0.505,
		}
	}
	#[inline]
	fn project(&self, [x, y, z]: [f32; 3]) -> V {
		let f = self.sa * x + self.ca * y;
		V {
			x: self.x + (self.ca * x - self.sa * y) * self.zoom,
			y: self.y + (self.sp * f - self.cp * z) * self.zoom,
			z: self.cp * f + self.sp * z,
			lit: 1.,
		}
	}
	#[inline]
	fn inverse(&self, x: f32, y: f32, z: f32) -> [f32; 3] {
		let r = (x - self.x) / self.zoom;
		let d = (y - self.y) / self.zoom;
		let f = d * self.sp + z * self.cp;
		[
			self.ca * r + self.sa * f,
			-self.sa * r + self.ca * f,
			z * self.sp - d * self.cp,
		]
	}
}
fn color(c: u32) -> [f32; 3] {
	[(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32]
}
fn pack(r: f32, g: f32, b: f32) -> u32 {
	u32::from_le_bytes([r as u8, g as u8, b as u8, 255])
}
fn mix(c: u32, t: [f32; 3], a: f32) -> u32 {
	let [r, g, b, _] = c.to_le_bytes();
	let v = 1. - a;
	pack(
		v * r as f32 + a * t[0],
		v * g as f32 + a * t[1],
		v * b as f32 + a * t[2],
	)
}
fn project_shadow([x, y, z]: [f32; 3]) -> V {
	V {
		x: 512. + (x - LX * z) * 49.,
		y: 512. + (y - LY * z) * 49.,
		z,
		lit: 1.,
	}
}
fn shadow(sh: &[f32], p: [f32; 3]) -> f32 {
	let q = project_shadow(p);
	let (x, y) = (q.x as i32, q.y as i32);
	if !(2..SH as i32 - 2).contains(&x) || !(2..SH as i32 - 2).contains(&y) {
		return 0.;
	}
	let i = y as usize * SH + x as usize;
	let mut hits = 0;
	for j in [i - SH - 1, i - SH + 1, i + SH - 1, i + SH + 1, i] {
		if sh[j] > p[2] + 0.045 {
			hits += 1
		}
	}
	hits as f32 * 0.2
}
struct Target<'a> {
	width: usize,
	height: usize,
	buf: &'a mut [u32],
	depth: &'a mut [f32],
	cam: Cam,
	shadow: &'a [f32],
}
impl Target<'_> {
	fn objects<const SUN: bool>(&mut self, w: &World, set: &[Prop]) {
		let mut points = Vec::<V>::with_capacity(600);
		let mut lit = Vec::<f32>::with_capacity(3000);
		for obj in set {
			let m = &w.meshes[obj.id as usize];
			let (sn, cs) = obj.yaw.to_radians().sin_cos();
			let [sx, sy, sz] = obj.s;
			let [px, py, pz] = obj.p;
			let [r, g, b] = color(obj.color);
			points.clear();
			lit.clear();
			for v in &m.points {
				let (x, y) = (v[0] * sx * 0.01, v[1] * sy * 0.01);
				let p = [px + x * cs - y * sn, py + y * cs + x * sn, pz + v[2] * sz * 0.01];
				points.push(if SUN { project_shadow(p) } else { self.cam.project(p) });
			}
			if !SUN {
				for norm in &m.normals {
					let a = norm[0] / sx;
					let d = norm[1] / sy;
					let z = norm[2] / sz;
					let x = a * cs - d * sn;
					let y = d * cs + a * sn;
					let inv = (x * x + y * y + z * z).max(0.00001).sqrt().recip();
					let direct = ((x * LX + y * LY + z) * inv * 0.78).max(0.);
					lit.push(0.61 + 0.13 * z * inv + 0.43 * direct + 0.068 * (y - x) * inv);
				}
			}
			for tri in &m.triangles {
				let [a, b0, c] = tri.map(|i| {
					let mut v = points[m.index[i as usize] as usize];
					if !SUN {
						v.lit = lit[i as usize]
					}
					v
				});
				let den = (b0.x - a.x) * (c.y - a.y) - (b0.y - a.y) * (c.x - a.x);
				if den.abs() < 0.00001 {
					continue;
				}
				let minx = a.x.min(b0.x).min(c.x).floor().max(0.) as usize;
				let maxx = (a.x.max(b0.x).max(c.x).ceil() as usize).min(self.width);
				let miny = a.y.min(b0.y).min(c.y).floor().max(0.) as usize;
				let maxy = (a.y.max(b0.y).max(c.y).ceil() as usize).min(self.height);
				if maxx <= minx || maxy <= miny {
					continue;
				}
				let ux = (c.y - a.y) / den;
				let uy = (a.x - c.x) / den;
				let vx = (a.y - b0.y) / den;
				let vy = (b0.x - a.x) / den;
				for y in miny..maxy {
					let fy = y as f32 + 0.5;
					let dy = fy - a.y;
					for x in minx..maxx {
						let fx = x as f32 + 0.5;
						let dx = fx - a.x;
						let u = dx * ux + dy * uy;
						let v = dx * vx + dy * vy;
						let t = 1. - u - v;
						if u < -0.00001 || v < -0.00001 || t < -0.00001 {
							continue;
						}
						let z = t * a.z + u * b0.z + v * c.z;
						let i = y * self.width + x;
						if z <= self.depth[i] {
							continue;
						}
						self.depth[i] = z;
						if !SUN {
							let p = self.cam.inverse(fx, fy, z);
							let oc = shadow(self.shadow, p);
							let f = (t * a.lit + u * b0.lit + v * c.lit) * (1. - oc * 0.31);
							let bounce = (1. - f).max(0.);
							self.buf[i] = pack(r * f + 4. * bounce, g * f + 18. * bounce, b * f + 38. * bounce);
						}
					}
				}
			}
		}
	}
}
pub struct Painter {
	pub width: usize,
	pub height: usize,
	pub pixels: Vec<u32>,
	bg: Vec<u32>,
	depth: Vec<f32>,
	base_z: Vec<f32>,
	shadow: Vec<f32>,
	cam: Cam,
	turn: i32,
}
impl Painter {
	pub fn new(w: &World, width: usize, height: usize) -> Self {
		let n = width * height;
		Self {
			width,
			height,
			pixels: vec![0; n],
			bg: vec![0; n],
			depth: vec![0.; n],
			base_z: vec![0.; n],
			shadow: vec![-200.; SH * SH],
			cam: Cam::new(w, 0, width, height),
			turn: -1,
		}
	}
	fn background(&mut self, w: &World, s: &State) {
		self.turn = s.turn;
		self.cam = Cam::new(w, s.turn, self.width, self.height);
		let c = self.cam;
		let static_items = island::terrain(w);
		self.shadow.fill(-200.);
		Target {
			width: SH,
			height: SH,
			buf: &mut [],
			depth: &mut self.shadow,
			cam: c,
			shadow: &[],
		}
		.objects::<true>(w, &static_items);
		let mut seed = 238941u32;
		for y in 0..self.height {
			let fy = y as f32 + 0.5;
			let t = fy / self.height as f32;
			let depth = ((fy - c.y) / c.zoom + c.cp * WATER) * c.cp / c.sp + WATER * c.sp;
			for x in 0..self.width {
				let i = y * self.width + x;
				let fx = x as f32 + 0.5;
				let [wx, wy, _] = c.inverse(fx, fy, depth);
				let shore = ((wx.abs() - w.w as f32 * 0.5).max(0.).powi(2)
					+ (wy.abs() - w.h as f32 * 0.5).max(0.).powi(2))
				.sqrt();
				let wave = (wx * 1.8 + wy * 2.1).sin() * 0.25 + (wx * 3.1 - wy * 2.).cos() * 0.11;
				let near = (1.0 - (shore + wave) * 0.62).clamp(0., 1.);
				let sun = (1. - t).powi(3);
				let shade = shadow(&self.shadow, [wx, wy, WATER]);
				let grain = (((x as u32).wrapping_mul(13783) ^ (y as u32).wrapping_mul(2383)) & 31) as f32 * 0.081;
				let k = wave * 9. + grain + near * 10.;
				let mut sea = pack(
					13. + sun * 94. + k + near * 12.,
					104. + sun * 95. + k + near * 66. - t * 27.,
					131. + sun * 73. + k + near * 34. - t * 20.,
				);
				sea = mix(sea, [10., 53., 83.], shade * 0.62);
				let foam = (shore + wave * 0.31 + ((wx * 11.0 + wy * 9.).sin() * 0.043) - 0.57).abs();
				if foam < 0.072 && shore > 0.2 {
					sea = mix(sea, [177., 240., 221.], (0.072 - foam) * 6.);
				}
				let glint =
					((wx * 4.2 + wy * 8.2).sin() + (wy * 19.4 - wx * 3.56).cos() + (wx * 5.85 - wy * 31.8).sin()
						- 2.31)
						.max(0.);
				if glint > 0. {
					sea = mix(sea, [208., 249., 233.], glint * 0.50);
				}
				self.bg[i] = sea;
				self.base_z[i] = depth;
			}
		}
		for _ in 0..(self.width * self.height / 1350) {
			let mut rnd = || {
				seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
				seed >> 11
			};
			let x = rnd() as usize % self.width;
			let y = rnd() as usize % self.height;
			let l = (rnd() % 37 + 3) as f32 * self.width as f32 / 1600.;
			let op = (rnd() % 30) as f32 * 0.01 + 0.055;
			for xx in x..self.width.min(x + l as usize) {
				let i = y * self.width + xx;
				self.bg[i] = mix(self.bg[i], [165., 243., 235.], op)
			}
		}
		Target {
			width: self.width,
			height: self.height,
			buf: &mut self.bg,
			depth: &mut self.base_z,
			cam: c,
			shadow: &self.shadow,
		}
		.objects::<false>(w, &static_items);
		// Screen-space contact shading uses depth discontinuities at two radii.
		let r = ((c.zoom * 0.048) as usize).max(1);
		let width = self.width;
		for y in r * 2..self.height - r * 2 {
			for x in r * 2..width - r * 2 {
				let i = y * width + x;
				let z = self.base_z[i];
				let mut hits = 0.;
				for d in [r, 2 * r, r * width, 2 * r * width, r * width + r, r * width - r] {
					for dz in [self.base_z[i + d] - z, self.base_z[i - d] - z] {
						if dz > 0.115 && dz < 1.4 {
							hits += 1.
						}
					}
				}
				if hits > 0. {
					self.bg[i] = mix(self.bg[i], [21., 41., 57.], hits * 0.047);
				}
			}
		}
	}
	fn halo(&mut self, v: V, r: f32, tint: [f32; 3], a: f32) {
		let r = r.max(1.);
		for y in (v.y - r).max(0.) as usize..self.height.min((v.y + r + 1.) as usize) {
			for x in (v.x - r).max(0.) as usize..self.width.min((v.x + r + 1.) as usize) {
				let f = (1. - ((x as f32 - v.x).powi(2) + (y as f32 - v.y).powi(2)) / (r * r)).max(0.);
				let i = y * self.width + x;
				if self.depth[i] < v.z + 0.2 {
					self.pixels[i] = mix(self.pixels[i], tint, a * f * f)
				}
			}
		}
	}
	pub fn draw(&mut self, w: &World, s: &State, time: f32) {
		if self.turn != s.turn {
			self.background(w, s)
		}
		self.pixels.copy_from_slice(&self.bg);
		self.depth.copy_from_slice(&self.base_z);
		let c = self.cam;
		let u = s.progress;
		let f = u * u * (3. - 2. * u);
		let (x0, y0) = w.xy(s.from);
		let (x1, y1) = w.xy(s.pos);
		let p = c.project([x0 + (x1 - x0) * f, y0 + (y1 - y0) * f, 0.10]);
		self.halo(p, c.zoom * 0.48, [31., 40., 50.], 0.65);
		for (i, &cell) in w.stars.iter().enumerate() {
			if s.mask & (1 << i) == 0 {
				let (x, y) = w.xy(cell);
				self.halo(c.project([x, y, 0.49]), c.zoom * 0.63, [255., 185., 10.], 0.48)
			}
		}
		let (x, y) = w.xy(w.exit);
		if s.mask == w.all() {
			self.halo(c.project([x, y, 0.55]), c.zoom * 0.91, [55., 255., 204.], 0.65)
		}
		Target {
			width: self.width,
			height: self.height,
			buf: &mut self.pixels,
			depth: &mut self.depth,
			cam: c,
			shadow: &self.shadow,
		}
		.objects::<false>(w, &island::moving(w, s, time));
	}
	pub fn bmp(&self) -> Vec<u8> {
		let mut out = Vec::with_capacity(54 + self.pixels.len() * 4);
		out.extend(b"BM");
		for v in [
			54 + self.pixels.len() as i32 * 4,
			0,
			54,
			40,
			self.width as i32,
			-(self.height as i32),
			0x200001,
			0,
			0,
			0,
			0,
			0,
			0,
		] {
			out.extend(v.to_le_bytes())
		}
		for &p in &self.pixels {
			let [r, g, b, _] = p.to_le_bytes();
			out.extend([b, g, r, 255])
		}
		out
	}
}
