//! Stylized archipelago kit. Every solid is an instance of an imported UE mesh.
use crate::world::{Prop, State, World};
pub type Set = Vec<Prop>;
fn put(o: &mut Set, id: u8, p: [f32; 3], s: [f32; 3], yaw: f32, color: u32) {
	o.push(Prop { id, p, s, yaw, color })
}
fn block(o: &mut Set, x: f32, y: f32, z: f32, w: f32, d: f32, h: f32, c: u32) {
	put(o, 0, [x, y, z], [w, d, h], 0., c)
}
fn round(o: &mut Set, x: f32, y: f32, z: f32, r: f32, h: f32, c: u32) {
	put(o, 1, [x, y, z], [r, r, h], 0., c)
}
fn orb(o: &mut Set, x: f32, y: f32, z: f32, w: f32, d: f32, h: f32, c: u32) {
	put(o, 3, [x, y, z], [w, d, h], 0., c)
}
fn cone(o: &mut Set, x: f32, y: f32, z: f32, r: f32, h: f32, c: u32) {
	put(o, 2, [x, y, z], [r, r, h], 0., c)
}
fn rand(seed: &mut u32) -> f32 {
	*seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
	(*seed >> 9) as f32 / 8388608.
}
fn pine(o: &mut Set, x: f32, y: f32, z: f32, s: f32, i: usize) {
	block(o, x, y, z + 0.26 * s, 0.115 * s, 0.115 * s, 0.55 * s, 0x734331);
	if i % 4 == 3 {
		for k in 0..10 {
			let a = k as f32 * 2.39996;
			let r = (k as f32).sqrt() * 0.157 * s;
			let (px, py) = (x + a.cos() * r, y + a.sin() * r);
			let t = 0.51 + (10 - k) as f32 * 0.04;
			orb(
				o,
				px,
				py,
				z + (t + 0.31) * s,
				0.69 * s,
				0.68 * s,
				0.67 * s,
				[0xffacc0, 0xe86b80, 0xffced3, 0xf78ca4][k % 4],
			);
		}
		block(o, x, y, z + 0.61 * s, 0.138 * s, 0.138 * s, 0.75 * s, 0x833a2b);
		return;
	}
	let colors = [
		[0x144f50, 0x217861, 0x3b9a68],
		[0x174457, 0x1b6465, 0x398379],
		[0x426848, 0x668343, 0xa6b845],
		[0x994931, 0xe67435, 0xffac40],
	][i % 4];
	for (j, &c) in colors.iter().enumerate() {
		let h = j as f32;
		cone(o, x, y, z + (0.67 + h * 0.33) * s, (0.88 - h * 0.16) * s, 0.98 * s, c)
	}
}
fn pagoda(o: &mut Set, x: f32, y: f32, z: f32, s: f32) {
	round(o, x, y, z + 0.18 * s, 1.45 * s, 0.36 * s, 0x657477);
	for i in 0..3 {
		let a = i as f32;
		let h = z + (0.66 + a * 0.88) * s;
		let r = s * (1.05 - a * 0.18);
		block(o, x, y, h, r * 0.78, r * 0.78, 0.78 * s, 0xe7ae70);
		for dx in [-0.4, 0.4] {
			for dy in [-0.4, 0.4] {
				block(o, x + dx * r, y + dy * r, h, 0.115 * s, 0.115 * s, 0.82 * s, 0x993523)
			}
		}
		block(o, x, y, h, r * 0.46, r * 0.84, s * 0.48, 0x573441);
		for k in 0..5 {
			let f = k as f32;
			let d = r * (1.52 - f * 0.19);
			block(
				o,
				x,
				y,
				h + (0.40 + f * 0.09) * s,
				d,
				d,
				s * 0.11,
				if k == 0 { 0x922f2b } else { 0x1a4a55 + (k * 0x030604) },
			);
		}
	}
	round(o, x, y, z + 3.44 * s, 0.08 * s, 0.72 * s, 0xf5b044);
	orb(o, x, y, z + 3.74 * s, 0.17 * s, 0.17 * s, 0.17 * s, 0xffc44b);
}
fn shore(o: &mut Set, x: f32, y: f32, r: f32, kind: usize, seed: &mut u32) {
	for j in 0..11 {
		let a = j as f32 * 2.39996;
		let d = if j == 0 { 0. } else { r * (0.5 + rand(seed) * 0.48) };
		let (px, py) = (x + d * a.cos(), y + d * a.sin());
		let size = if j == 0 {
			r * 1.54
		} else {
			r * (0.49 + rand(seed) * 0.68)
		};
		let h = if j == 0 { 0.12 } else { -0.32 + rand(seed) * 0.38 };
		let ang = rand(seed) * 80.;
		put(
			o,
			0,
			[px, py, h - 0.72],
			[size, size * 0.83, 1.42],
			ang,
			if j % 2 == 0 { 0x526778 } else { 0x365468 },
		);
		put(
			o,
			0,
			[px, py, h],
			[size * 1.01, size * 0.84, 0.12],
			ang,
			if j % 3 == 1 { 0x68a76a } else { 0x94b85a },
		);
		if j % 3 == 1 {
			pine(o, px, py, h + 0.05, 0.34 + 0.56 * rand(seed), j + kind)
		}
	}
	if kind == 0 {
		pagoda(o, x, y, 0.18, r * 0.65)
	} else {
		pine(o, x, y, 0.18, 0.7 + r * 0.48, kind);
		pine(o, x + 0.32 * r, y + 0.3 * r, 0.18, r * 0.64, kind + 1)
	}
	if kind == 1 {
		pine(o, x + 0.40 * r, y + 0.11, 0.13, 0.95, 3)
	}
}
pub fn terrain(w: &World) -> Set {
	let mut o = vec![];
	let mut seed = 4141u32;
	let (a, b) = (w.w as f32 * 0.5, w.h as f32 * 0.5);
	for (p, ch) in w.cells.iter().copied().enumerate() {
		if ch == b'~' {
			continue;
		}
		let (x, y) = w.xy(p);
		let stone = [0x506776, 0x596e7c, 0x415e70, 0x668088][(rand(&mut seed) * 4.) as usize];
		block(&mut o, x, y, -0.72, 0.983, 0.983, 1.18, stone);
		block(&mut o, x, y, -0.28, 1.003, 1.003, 0.10, 0xa87947);
		block(&mut o, x, y, -0.185, 1.001, 1.001, 0.12, 0x465c64);
		let floor = [0xf6dfab, 0xf6e7c0, 0xe9d8b1, 0xffebc6][(rand(&mut seed) * 4.) as usize];
		block(&mut o, x, y, -0.069, 0.966, 0.966, 0.135, floor);
		if ch == b'#' {
			block(&mut o, x, y, 0.063, 0.96, 0.96, 0.13, 0x354459);
			block(&mut o, x, y, 0.32, 0.85, 0.85, 0.49, 0x245568);
			block(&mut o, x, y, 0.48, 0.89, 0.89, 0.058, 0xe79b44);
			block(&mut o, x, y, 0.56, 0.96, 0.96, 0.12, 0x244356);
			block(&mut o, x, y, 0.64, 0.84, 0.84, 0.08, 0x347577);
			put(&mut o, 0, [x, y, 0.694], [0.32, 0.32, 0.045], 45., 0xf1ad53);
			put(&mut o, 0, [x, y, 0.721], [0.21, 0.21, 0.022], 45., 0x206470);
			put(&mut o, 0, [x, y, 0.74], [0.08, 0.08, 0.018], 45., 0xffd280);
		} else {
			put(&mut o, 4, [x, y, 0.004], [0.102, 0.102, 1.], 45., 0xd5ad78);
			if ch == b'*' {
				round(&mut o, x, y, 0.036, 0.66, 0.066, 0xb96728);
				round(&mut o, x, y, 0.079, 0.55, 0.035, 0xffc451);
				round(&mut o, x, y, 0.10, 0.44, 0.025, 0x914329);
			}
			if ch == b'E' {
				round(&mut o, x, y, 0.075, 0.95, 0.15, 0x207478);
				round(&mut o, x, y, 0.16, 0.73, 0.035, 0x82edc0);
				for d in [-1., 1.] {
					let px = x + d * 0.39;
					block(&mut o, px, y - 0.29, 0.63, 0.105, 0.13, 1.23, 0xb52c21);
					block(&mut o, px, y - 0.29, 0.16, 0.18, 0.20, 0.28, 0x30374a);
					block(&mut o, px, y - 0.29, 1.01, 0.14, 0.15, 0.09, 0xffbf4a);
				}
				block(&mut o, x, y - 0.29, 0.97, 1.12, 0.13, 0.09, 0xa72922);
				block(&mut o, x, y - 0.29, 1.19, 1.37, 0.19, 0.12, 0xde4526);
				block(&mut o, x, y - 0.29, 1.29, 1.47, 0.28, 0.12, 0x233e49);
				block(&mut o, x, y - 0.175, 1.09, 0.19, 0.085, 0.28, 0xfabb38);
			}
		}
		if p / w.w == w.h - 1 || p % w.w == w.w - 1 {
			for k in 0..3 {
				let q = rand(&mut seed);
				let r = rand(&mut seed);
				let (px, py) = if p / w.w == w.h - 1 {
					(x + q - 0.5, y + 0.55)
				} else {
					(x + 0.55, y + q - 0.5)
				};
				put(
					&mut o,
					0,
					[px, py, -0.79 - r * 0.22],
					[0.31 + r * 0.2, 0.28, 0.45 + r * 0.43],
					q * 72.,
					if k == 1 { 0x466575 } else { 0x53747a },
				);
			}
		}
	}
	for (x, y, r, i) in [
		(-a - 2.36, -b + 0.3, 1.23, 0),
		(a + 2.27, -b - 0.93, 1.29, 3),
		(-a - 1.88, b + 0.42, 1.03, 1),
		(a + 2.78, b - 0.85, 1.35, 0),
		(a - 0.65, -b - 3.8, 1.68, 1),
		(-a - 1., -b - 4.65, 1.51, 2),
		(0.37, b + 4.45, 1.38, 3),
		(-a - 4.3, 0.92, 1.02, 3),
		(a + 3.3, -b - 3.91, 1.27, 2),
	] {
		shore(&mut o, x, y, r, i, &mut seed)
	}
	for _ in 0..78 {
		let x = (rand(&mut seed) - 0.5) * (a * 4. + 6.);
		let y = (rand(&mut seed) - 0.5) * (b * 4. + 6.);
		if x.abs() < a + 0.35 && y.abs() < b + 0.35 {
			continue;
		}
		let r = rand(&mut seed) * 0.31 + 0.07;
		put(
			&mut o,
			0,
			[x, y, -1.1],
			[r * 1.6, r * 1.35, r * 1.5],
			r * 230.,
			0x456879,
		);
	}
	o.extend_from_slice(&w.props);
	o
}
pub fn moving(w: &World, s: &State, t: f32) -> Set {
	let mut o = vec![];
	for (i, &p) in w.stars.iter().enumerate() {
		if s.mask & (1 << i) != 0 {
			continue;
		}
		let (x, y) = w.xy(p);
		let z = 0.57 + (t * 2.6 + i as f32 * 1.9).sin() * 0.059;
		for j in 0..4 {
			let a = (j as f32 * 1.571 + t * 1.6).sin();
			let b = (j as f32 * 1.571 + t * 1.6).cos();
			block(
				&mut o,
				x + 0.32 * a,
				y + 0.32 * b,
				z + 0.18 * a,
				0.055,
				0.055,
				0.092,
				0xffed65,
			);
		}
		put(&mut o, 2, [x, y, z + 0.21], [0.54, 0.54, 0.59], t * 73., 0xffb309);
		put(&mut o, 2, [x, y, z - 0.235], [0.54, 0.54, -0.31], t * 73., 0xff6205);
		round(&mut o, x, y, z - 0.075, 0.56, 0.055, 0xfff68f);
		for d in [-1., 1.] {
			let k = (t * 2.1).sin();
			block(
				&mut o,
				x + 0.19 * d,
				y + 0.18 * d,
				z + 0.34 + 0.12 * k,
				0.046,
				0.046,
				0.235,
				0xffec70,
			);
			block(
				&mut o,
				x + 0.19 * d,
				y + 0.18 * d,
				z + 0.34 + 0.12 * k,
				0.15,
				0.05,
				0.056,
				0xfff794,
			);
		}
	}
	if let Some(p) = s.hint {
		let (x, y) = w.xy(p);
		for j in 0..4 {
			let a = j as f32 * 1.5707964;
			put(
				&mut o,
				0,
				[x + 0.409 * a.cos(), y + 0.409 * a.sin(), 0.18],
				[0.063, 0.58, 0.072],
				90. * j as f32,
				0x0affaf,
			);
		}
	}
	let (x0, y0) = w.xy(s.from);
	let (x1, y1) = w.xy(s.pos);
	let u = s.progress;
	let f = u * u * (3. - 2. * u);
	let (x, y) = (x0 + (x1 - x0) * f, y0 + (y1 - y0) * f);
	let z = 0.045
		+ (u * std::f32::consts::PI).sin() * 0.27
		+ if s.pos == w.exit {
			0.17
		} else if w.stars.contains(&s.pos) {
			0.12
		} else {
			0.
		};
	let a = -(w.yaw.to_radians() + s.turn as f32 * std::f32::consts::FRAC_PI_2);
	let (sn, cs) = a.sin_cos();
	let pos = |dx: f32, dy: f32| (x + dx * cs - dy * sn, y + dx * sn + dy * cs);
	for dx in [-0.122, 0.122] {
		let (px, py) = pos(dx, 0.025);
		orb(&mut o, px, py, z + 0.07, 0.18, 0.24, 0.16, 0x283446);
	}
	orb(&mut o, x, y, z + 0.285, 0.52, 0.45, 0.53, 0xe66222);
	for k in 0..4 {
		let (px, py) = pos(-0.22 - 0.104 * k as f32, -0.1);
		put(
			&mut o,
			0,
			[px, py, z + 0.427 + (k as f32 + t * 5.).sin() * 0.045],
			[0.16, 0.14, 0.109],
			a.to_degrees(),
			0xd62919,
		)
	}
	round(&mut o, x, y, z + 0.44, 0.51, 0.084, 0xdb321d);
	orb(&mut o, x, y, z + 0.70, 0.66, 0.61, 0.62, 0xfff6d7);
	let (px, py) = pos(0., 0.213);
	put(
		&mut o,
		3,
		[px, py, z + 0.707],
		[0.53, 0.26, 0.36],
		a.to_degrees(),
		0x132d40,
	);
	for dx in [-0.109, 0.109] {
		let (px, py) = pos(dx, 0.336);
		orb(&mut o, px, py, z + 0.732, 0.055, 0.066, 0.124, 0x80fff4);
	}
	for dx in [-0.318, 0.318] {
		let (px, py) = pos(dx, 0.);
		orb(&mut o, px, py, z + 0.67, 0.11, 0.16, 0.20, 0xf7801d);
	}
	round(&mut o, x, y, z + 1.031, 0.036, 0.175, 0x233a4a);
	orb(&mut o, x, y, z + 1.14, 0.108, 0.108, 0.108, 0xff4930);
	o
}
