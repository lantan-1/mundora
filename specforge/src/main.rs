mod build3d;
mod agent;
mod forge;
mod visibility;
mod json;
mod glb;
mod linker;
mod material;
mod map_import;
mod reuse;
mod engine;
#[path="engine/import.rs"]
mod bundle_import;
mod geometry;
mod island;
mod level;
mod mesh;
mod oodle;
mod package;
mod skeletal;
mod raster;
mod render;
mod unreal;
mod world;
use level::Level;
use std::io::Read;
use std::{env, fs, path::Path, process::ExitCode};
type Result<T> = std::result::Result<T, String>;
const VERSION: &str =
	"SpecForge 0.3.0 | Rust headless engine prototype | UE 5.9.0 source-port subset";
fn quote(v: &str) -> String {
	let mut s = String::from("\"");
	for ch in v.chars() {
		match ch {
			'"' => s.push_str("\\\""),
			'\\' => s.push_str("\\\\"),
			'<' => s.push_str("\\u003c"),
			'>' => s.push_str("\\u003e"),
			'&' => s.push_str("\\u0026"),
			c if c.is_control() || c == '\u{2028}' || c == '\u{2029}' => s.push_str(&format!("\\u{:04x}", c as u32)),
			c => s.push(c),
		}
	}
	s.push('"');
	s
}
fn diagnostic(code: &str, line: usize, message: &str, fix: &str) -> String {
	format!(
		r#"{{"ok":false,"code":{},"line":{},"message":{},"fix":{}}}"#,
		quote(code),
		line,
		quote(message),
		quote(fix)
	)
}
fn io(e: std::io::Error) -> String {
	diagnostic("E_IO", 0, &e.to_string(), "检查路径、权限和剩余空间，使用新的输出目录")
}
fn portable_page(plan: &str, svg: &str) -> String {
	let (start, tail) = include_str!("../art/play.html").split_once("@@SCENE@@").unwrap();
	let (middle, end) = tail.split_once("@@PLAN@@").unwrap();
	[start, svg, middle, plan, end].concat()
}
fn run() -> Result<String> {
	let args = env::args().skip(1).collect::<Vec<_>>();
	if args.len() == 1 && args[0] == "--version" {
		return Ok(VERSION.into());
	}
	if args.first().is_some_and(|s|s=="schema")&&(args.len()==1||args.len()==2&&args[1]=="1") {
		return Ok(include_str!("../schema.json").trim().to_owned());
	}
	match args.first().map(String::as_str){
 Some("doctor")=>return forge::doctor(&args[1..]),
 Some("prompt") if args.len()==1=>return Ok(include_str!("../AI-PROMPT.txt").trim().to_owned()),
 Some("verify") if args.len()==2||args.len()==3&&args[2]=="--strict"=>return forge::verify(&args[1],args.len()==3),
 Some("check") if (3..=9).contains(&args.len())&&args[2]=="--assets"=>return forge::build(&args),
 Some("schema") if args.len()==2&&args[1]=="2"=>return Ok(include_str!("../schema2.json").trim().into()),
 Some("import-map") if (4..=9).contains(&args.len())=>return map_import::run(&args),
 Some("map-info") if (2..=5).contains(&args.len())=>return map_import::inspect(&args),
 Some("material") if args.len()==2=>return material::describe(Path::new(&args[1])).map_err(|e|diagnostic("E_MATERIAL",0,e,"使用保留编辑器属性的 Material 或 MaterialInstanceConstant")),
 Some("catalog") if args.len()==2||args.len()==3&&args[2]=="--properties"=>return linker::catalog(Path::new(&args[1]),args.len()==3).map_err(|e|diagnostic("E_TABLE",0,e,"使用有版本号、未烘焙的 UE5 编辑器包")),
 Some("model") if args.len()==2=>return bundle_import::describe(Path::new(&args[1])),
 Some("init") if (2..=3).contains(&args.len())=>return forge::init(&args),
 Some("cook"|"build") if args.len()>=3=>return forge::build(&args),
 Some("record") if args.len()>=3=>return forge::record(&args),
 Some("render") if args.len()>=3=>return forge::render(&args),
 Some("occlusion") if args.len()>=4=>return forge::occlusion(&args),
 Some("agent") if (2..=3).contains(&args.len())=>return agent::run(&args),
 _=>{}
 }
 if args.len() == 1 && args[0] == "--help" {
		return Ok(format!("{VERSION}\n{}",forge::HELP));
	}
	let usage = || diagnostic("E_USAGE", 0, "命令或参数无效", "运行 specforge --help 查看命令");
	if args.len() < 2 {
		return Err(usage());
	}
	let path = Path::new(&args[1]);
	if args[0] == "make3d" {
		return build3d::run(&args);
	}
	if args[0]=="skeleton"&&args.len()==2{return skeletal::describe(path).map_err(|e|diagnostic("E_SKELETAL",0,e,"使用受支持的 1004、1010 或 1011 版单 LOD、保留编辑器软顶点且无衣料或禁用节的 UE5 SkeletalMesh"))}
 if args[0]=="texture" && args.len()==3{
 let image=oodle::Codec::open(Path::new(&args[2])).and_then(|c|bundle_import::texture(path,&c)).map_err(|e|diagnostic("E_TEXTURE",0,e,"指定 UE 5.9 根目录和带 PNG 源数据的 Texture2D"))?;
 return Ok(format!(r#"{{"ok":true,"source":"Texture2D","size":[{},{}],"cooked":[512,512],"rgba_crc32":"{:08x}","sample":{:?}}}"#,image.w,image.h,engine::archive::crc32(&image.rgba),&image.rgba[..4]))
 }
 if args[0] == "mesh" && args.len() == 3 {
		let result = oodle::Codec::open(Path::new(&args[2]))
			.and_then(|codec| mesh::load(path, &codec))
			.map_err(|e| diagnostic("E_MESH", 0, e, "指定 UE 5.9 根目录和支持的未烘焙内联网格"))?;
		return Ok(format!(r#"{{"ok":true,"mesh":{}}}"#, mesh::stats(&result)));
	}
	if args[0] == "probe" && args.len() == 2 {
		return package::probe(path)
			.map(|data| format!(r#"{{"ok":true,"asset":{data}}}"#))
			.map_err(|e| diagnostic("E_ASSET", 0, e, "使用未烘焙、带版本号的独立 UE5 .uasset 或 .umap"));
	}
	match args[0].as_str() {
		"check" if args.len() == 2 => {}
		"make" if args.len() <= 3 => {}
		"ue" if (3..=4).contains(&args.len()) => {}
		_ => return Err(usage()),
	}
	let input: Box<dyn Read> = if args[1] == "-" {
		Box::new(std::io::stdin())
	} else {
		Box::new(fs::File::open(path).map_err(io)?)
	};
	let mut bytes = Vec::new();
	input.take(262145).read_to_end(&mut bytes).map_err(io)?;
 if args[0]=="check"{
  let text=std::str::from_utf8(&bytes).map_err(|_|diagnostic("E_ENCODING",0,"规格编码错误","请保存为 UTF-8"))?;
  if matches!(forge::header(text),"spec 2"|"journey 1"){return forge::check(&args[1],text.to_owned())}
 }
 if bytes.len() > 32768 {
		return Err(diagnostic("E_SIZE", 0, "规格超过 32 KiB", "精简说明或拆分关卡"));
	}
	let src = String::from_utf8(bytes).map_err(|_| diagnostic("E_ENCODING", 0, "规格编码错误", "请保存为 UTF-8"))?;
	let level = if args[0] == "check" {
		build3d::parse(&src)?.0
	} else {
		Level::parse(&src)?
	};
	let checked = format!(
		r#""width":{},"height":{},"shards":{},"min_moves":{},"solution":"{}""#,
		level.w,
		level.h,
		level.stars.len(),
		level.solution.len(),
		level.solution
	);
	if args[0] == "check" {
		return Ok(format!(r#"{{"ok":true,"stage":"validate",{checked}}}"#));
	}
	let dir = Path::new(args.get(2).map_or("dist", String::as_str));
	if dir.exists() {
		return Err(diagnostic("E_EXISTS", 0, "输出路径已存在，未覆盖", "请指定新的目录名"));
	}
	let plan = level.json();
	let svg = render::scene(&level);
	let html = portable_page(&plan, &svg);
	let (parent, name) = (
		dir.parent().unwrap_or(Path::new(".")),
		dir.file_name().ok_or_else(usage)?,
	);
	let staging = parent.join(format!(".{}.{}.tmp", name.to_string_lossy(), std::process::id()));
	fs::create_dir_all(parent).map_err(io)?;
	fs::create_dir(&staging).map_err(io)?;
	for (file, bytes) in [("game.plan.json", &plan), ("preview.svg", &svg), ("play.html", &html)] {
		fs::write(staging.join(file), bytes).map_err(io)?;
	}
	if args[0] == "ue" {
		unreal::generate(&level, &staging)?;
	}
	let report = format!(
		r#"{{"ok":true,"backend":"portable-svg","stages":["validate","compile","solve","render","package"],{checked},"play":"play.html","render":"preview.svg","ue_source":{},"ue_packaged":false}}"#,
		args[0] == "ue"
	);
	fs::write(staging.join("report.json"), &report).map_err(io)?;
	fs::rename(&staging, dir).map_err(io)?;
	if let Some(root) = args.get(3) {
		let result = unreal::build(Path::new(root), dir, &report);
		if let Err(msg) = &result {
			fs::write(dir.join("ue-report.json"), msg).map_err(io)?;
		}
		return result;
	}
	Ok(report)
}
fn main() -> ExitCode {
    #[cfg(all(target_os="linux",feature="vulkan"))] engine::driver_linux::configure();
	match run() {
		Ok(msg) => {
			println!("{msg}");
			ExitCode::SUCCESS
		}
		Err(msg) => {
			eprintln!("{msg}");
			ExitCode::from(2)
		}
	}
}
#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn title_can_contain_placeholders() {
		let page = portable_page(r#"{"title":"@@SCENE@@"}"#, "<svg>@@PLAN@@</svg>");
		assert!(page.contains(r#"{"title":"@@SCENE@@"}"#));
		assert!(page.contains("<svg>@@PLAN@@</svg>"));
	}
	#[test]
	fn no_script_injection() {
		assert!(!quote("</script>\n&").contains('<'));
		assert!(!quote("\n").contains('\n'))
	}
	#[test]
	fn no_markup_in_title() {
		let l = Level::parse(&include_str!("../examples/tide.game").replace("余晖航线", "<script>")).unwrap();
		assert!(!render::scene(&l).contains("<script>"));
		assert!(!l.json().contains("<script>"))
	}
}
