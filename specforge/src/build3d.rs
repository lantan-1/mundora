use crate::{
	diagnostic, io,
	level::KEYS,
	mesh,
	oodle::Codec,
	quote,
	raster::Painter,
	world::{Prop, State, World, NAMES},
	Level, Result,
};
use std::{fs, io::Read, path::Path};
fn err(m: &str) -> String {
	diagnostic("E_WORLD", 0, m, "检查 UE 5.9 根目录、静态网格和三维场景参数")
}
pub fn parse(text: &str) -> Result<(Level, f32, f32, Vec<Prop>)> {
	let mut core = String::new();
	let mut props = vec![];
	let (mut yaw, mut pitch) = (19., 49.);
	let mut has_view = false;
	let mut map = false;
	for (i, row) in text.trim_start_matches('\u{feff}').lines().enumerate() {
		let f = row.split_whitespace().collect::<Vec<_>>();
		if row.trim() == "board" {
			map = true
		}
		let fail = || {
			diagnostic(
				"E_SCENE",
				i + 1,
				"无效的视角、模型、尺寸、坐标或颜色",
				"view 18 49 或 prop Cube 0 0 0 1 1 1 0 F0A040。放在 board 之前",
			)
		};
		let num = |k: usize, min: f32, max: f32| {
			f[k].parse::<f32>()
				.ok()
				.filter(|n| (min..=max).contains(n))
				.ok_or_else(fail)
		};
		match f.first().copied() {
			Some("view") if !map => {
				if has_view || f.len() != 3 {
					return Err(fail());
				}
				yaw = num(1, -38., 38.)?;
				pitch = num(2, 38., 70.)?;
				has_view = true;
			}
			Some("prop") if !map => {
				if f.len() != 10
					|| props.len() >= 128
					|| f[9].len() != 6
					|| !f[9].bytes().all(|b| b.is_ascii_hexdigit())
				{
					return Err(fail());
				}
				let id = NAMES.iter().position(|&n| n == f[1]).ok_or_else(fail)? as u8;
				props.push(Prop {
					id,
					p: [num(2, -40., 40.)?, num(3, -40., 40.)?, num(4, -40., 40.)?],
					s: [num(5, 0.01, 20.)?, num(6, 0.01, 20.)?, num(7, 0.01, 20.)?],
					yaw: num(8, -360., 360.)?,
					color: u32::from_str_radix(f[9], 16).map_err(|_| fail())?,
				});
			}
			_ => core.push_str(row),
		}
		core.push('\n')
	}
	Ok((Level::parse(&core)?, yaw, pitch, props))
}
pub fn compile(text: &str, root: &Path) -> Result<(World, String)> {
	let (l, yaw, pitch, props) = parse(text)?;
	let codec = Codec::open(root).map_err(err)?;
	let mut meshes = vec![];
	let mut stats = vec![];
	for name in NAMES {
		let file = root.join(format!("Engine/Content/BasicShapes/{name}.uasset"));
		let m = mesh::load(&file, &codec).map_err(|e| err(&format!("{name} · {e}")))?;
		if m.triangles.len() > 5000 {
			return Err(err("网格超出样例预算"));
		}
		stats.push(format!("{}:{}", quote(name), mesh::stats(&m)));
		meshes.push(m)
	}
	let world = assemble(l, yaw, pitch, props, meshes);
	Ok((world, stats.join(",")))
}
fn assemble(l: Level, yaw: f32, pitch: f32, props: Vec<Prop>, meshes: Vec<crate::geometry::Mesh>) -> World {
	let moves = l
		.moves
		.iter()
		.map(|edges| edges.map(|e| (e.to, e.mask as u8)))
		.collect();
	let solution = l
		.solution
		.chars()
		.map(|k| KEYS.iter().position(|s| *s == k).unwrap() as u8)
		.collect();
	World {
		title: l.title,
		w: l.w,
		h: l.h,
		start: l.start,
		exit: l.exit,
		stars: l.stars,
		cells: l.cells,
		moves,
		hints: l.hints,
		solution,
		meshes,
		props,
		yaw,
		pitch,
	}
}
pub(crate) fn base64(data: &[u8]) -> String {
	const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
	let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
	for part in data.chunks(3) {
		let q = u32::from_be_bytes([0, part[0], *part.get(1).unwrap_or(&0), *part.get(2).unwrap_or(&0)]);
		for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
			out.push(if i > part.len() {
				'='
			} else {
				ABC[((q >> shift) & 63) as usize] as char
			});
		}
	}
	out
}
fn page(w: &World, bytes: &[u8], wasm: &[u8]) -> String {
	let meta = format!(
		r#"{{"title":{},"best":{},"stars":{}}}"#,
		quote(&w.title),
		w.solution.len(),
		w.stars.len()
	);
	include_str!("../art/island.html")
		.replace("@@WORLD@@", &base64(bytes))
		.replace("@@WASM@@", &base64(wasm))
		.replace("@@META@@", &meta)
}
pub fn run(args: &[String]) -> Result<String> {
	if args.len() != 4 {
		return Err(diagnostic(
			"E_USAGE",
			0,
			"缺少三维构建参数",
			"specforge make3d file.game new-directory UE-root",
		));
	}
	let dir = Path::new(&args[2]);
	if dir.exists() {
		return Err(diagnostic("E_EXISTS", 0, "输出目录已存在", "指定新目录"));
	}
	let input: Box<dyn Read> = if args[1] == "-" {
		Box::new(std::io::stdin())
	} else {
		Box::new(fs::File::open(&args[1]).map_err(io)?)
	};
	let mut data = Vec::new();
	input.take(32769).read_to_end(&mut data).map_err(io)?;
	if data.len() > 32768 {
		return Err(err("规格超过 32 KiB"));
	}
	let text = std::str::from_utf8(&data).map_err(|_| err("需要 UTF-8 规格"))?;
	let (w, stats) = compile(text, Path::new(&args[3]))?;
	let bytes = w.encode();
	let w = World::read(&bytes).map_err(err)?;
	let mut s = State::new(&w);
	let mut r = Painter::new(&w, 1600, 1000);
	r.draw(&w, &s, 0.);
	let preview = r.bmp();
	for &d in &w.solution {
		s.action(&w, d);
		s.progress = 1.
	}
	if !s.won(&w) {
		return Err(err("回放失败"));
	}
	let solution: String = w.solution.iter().map(|d| KEYS[*d as usize]).collect();
	let me = std::env::current_exe().map_err(io)?;
	let wasm =
		fs::read(me.with_file_name("specplayer.wasm")).map_err(|_| err("未找到 specplayer.wasm，请运行 build.ps1"))?;
	let player =
		fs::read(me.with_file_name("SpecPlayer.exe")).map_err(|_| err("未找到 SpecPlayer.exe，请运行 build.ps1"))?;
	if !wasm.starts_with(b"\0asm") || !player.starts_with(b"MZ") {
		return Err(err("运行时格式错误"));
	}
	let html = page(&w, &bytes, &wasm);
	let report = format!(
		r#"{{"ok":true,"backend":"rust-software-3d","ue_packaged":false,"targets":["rust-win64","rust-wasm"],"play":"play.html","windows":"SpecPlayer.exe","world":"world.sfg","preview":"preview.bmp","title":{},"steps":{},"solution":"{}","replayed":true,"view":[{},{}],"props":{},"assets":{{{}}}}}"#,
		quote(&w.title),
		solution.len(),
		solution,
		w.yaw,
		w.pitch,
		w.props.len(),
		stats
	);
	let parent = dir.parent().ok_or_else(|| err("无效输出目录"))?;
	fs::create_dir_all(parent).map_err(io)?;
	let temp = parent.join(format!(".sf3-{}", std::process::id()));
	fs::create_dir(&temp).map_err(io)?;
	fs::write(temp.join("world.sfg"), &bytes).map_err(io)?;
	fs::write(temp.join("SpecPlayer.exe"), player).map_err(io)?;
	fs::write(temp.join("play.html"), html).map_err(io)?;
	fs::write(temp.join("preview.bmp"), preview).map_err(io)?;
	fs::write(temp.join("report.json"), &report).map_err(io)?;
	fs::rename(temp, dir).map_err(io)?;
	Ok(report)
}
#[cfg(test)]
mod tests {
	use super::*;
	fn sample() -> World {
		let (l, yaw, pitch, props) = parse(include_str!("../examples/shrine.game")).unwrap();
		let mesh = crate::geometry::Mesh {
            slots: vec![],
			points: vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]],
			index: vec![0, 1, 2],
			triangles: vec![[0, 1, 2]],
			normals: vec![[0., 0., 1.]; 3],
			uv: vec![[0., 0.], [1., 0.], [0., 1.]],
		};
		assemble(l, yaw, pitch, props, vec![mesh; NAMES.len()])
	}
	#[test]
	fn world_roundtrip_and_crc() {
		let mut data = sample().encode();
		let w = World::read(&data).unwrap();
		assert_eq!(w.encode(), data);
		assert_eq!(w.props.len(), 6);
		assert_eq!(w.meshes[0].uv[2], [0., 1.]);
		assert!(World::read(&data[..data.len() - 1]).is_err());
		data[22] ^= 1;
		assert_eq!(World::read(&data).unwrap_err(), "世界数据 CRC 错误");
	}
	#[test]
	fn hints_follow_camera_on_every_move() {
		let w = sample();
		let mut s = State::new(&w);
		for (step, &dir) in w.solution.iter().enumerate() {
			s.action(&w, 8);
			s.action(&w, 6);
			let target = w.moves[s.pos][dir as usize].0;
			let screen = (dir + s.turn as u8) % 4;
			assert_eq!((s.feedback, s.hint), (3 + screen, Some(target)));
			s.action(&w, screen);
			s.progress = 1.;
			assert_eq!((s.pos, s.history.len()), (target, step + 1));
		}
		assert!(s.won(&w));
		s.action(&w, 4);
		assert!(!s.won(&w));
		s.action(&w, 5);
		assert_eq!((s.pos, s.mask, s.turn, s.history.len()), (w.start, 0, 0, 0));
	}
	#[test]
	fn bad_scene_reports_original_line() {
		let spec = include_str!("../examples/shrine.game");
		for bad in [
			"view 0 75",
			"prop Other 0 0 0 1 1 1 0 123456",
			"prop Cube 0 0 0 0 1 1 0 123456",
		] {
			let error = parse(&spec.replace("view 17 46", bad)).unwrap_err();
			assert!(error.contains(r#""code":"E_SCENE","line":5"#));
		}
	}
	#[test]
	fn encodes_bytes() {
		assert_eq!(base64(b"a"), "YQ==");
		assert_eq!(base64(b"ab"), "YWI=");
		assert_eq!(base64(b"abc"), "YWJj");
	}
	#[test]
	fn invalid_camera() {
		let text = include_str!("../examples/tide.game").replace("board", "view 1 NaN\nboard");
		assert!(parse(&text).unwrap_err().contains("E_SCENE"))
	}
	#[test]
	fn plain_specs_still_work() {
		assert_eq!(
			parse(include_str!("../examples/tide.game")).unwrap().0.solution.len(),
			11
		)
	}
	#[test]
	fn prop_validation() {
		let text = include_str!("../examples/cove.game").replace("board", "prop Cone 1 2 0 1 1 2 15 11AACC\nboard");
		assert_eq!(parse(&text).unwrap().3[0].id, 2)
	}
}
