//! UE targets consume the exact same move table as the portable renderer.
use crate::{diagnostic, io, Level, Result};
use std::{
	fs,
	path::{Path, PathBuf},
	process::{Command, Stdio},
	time::{Duration, Instant},
};
fn native_header(l: &Level) -> String {
	let rows = l
		.moves
		.iter()
		.map(|row| {
			format!(
				"\t{{{}}}",
				row.iter()
					.map(|e| format!("{{{},{}}}", e.to, e.mask))
					.collect::<Vec<_>>()
					.join(",")
			)
		})
		.collect::<Vec<_>>()
		.join(",\n");
	format!("#pragma once\nnamespace Relay {{\nconstexpr int W={}, H={}, Start={}, Exit={}, All={}, Count={};\nconstexpr char Cells[]=\"{}\";\nstruct Edge {{ int To; int Mask; }};\nconstexpr Edge Moves[][4]={{\n{}\n}};\n}}\n",l.w,l.h,l.start,l.exit,l.all(),l.stars.len(),std::str::from_utf8(&l.cells).unwrap(),rows)
}
pub fn generate(l: &Level, out: &Path) -> Result<()> {
	let root = out.join("Native");
	let src = root.join("Source/Relay");
	for sub in ["Source/Relay", "Config", "Content"] {
		fs::create_dir_all(root.join(sub)).map_err(io)?
	}
	fs::write(root.join("Relay.uproject"),r#"{"FileVersion":3,"EngineAssociation":"","Description":"SpecForge local prototype","Modules":[{"Name":"Relay","Type":"Runtime","LoadingPhase":"Default"}]}"#).map_err(io)?;
	fs::write(root.join("Config/DefaultEngine.ini"),"[/Script/EngineSettings.GameMapsSettings]\nGameDefaultMap=/Engine/Maps/Entry\nEditorStartupMap=/Engine/Maps/Entry\nGlobalDefaultGameMode=/Script/Relay.RelayMode\n").map_err(io)?;
	for (name, kind) in [("Relay", "Game"), ("RelayEditor", "Editor")] {
		fs::write(
			root.join(format!("Source/{name}.Target.cs")),
			format!(
				r#"using UnrealBuildTool;
public class {name}Target : TargetRules
{{
	public {name}Target(TargetInfo target) : base(target)
	{{
		Type = TargetType.{kind};
		DefaultBuildSettings = BuildSettingsVersion.V8;
		IncludeOrderVersion = EngineIncludeOrderVersion.Unreal5_9;
		ExtraModuleNames.Add("Relay");
	}}
}}
"#
			),
		)
		.map_err(io)?;
	}
	fs::write(
		src.join("Relay.Build.cs"),
		r#"using UnrealBuildTool;
public class Relay : ModuleRules
{
	public Relay(ReadOnlyTargetRules target) : base(target)
	{
		PCHUsage = PCHUsageMode.UseExplicitOrSharedPCHs;
		PublicDependencyModuleNames.AddRange(new string[] {"Core","CoreUObject","Engine","InputCore"});
	}
}
"#,
	)
	.map_err(io)?;
	fs::write(src.join("Relay.cpp"),"#include \"Modules/ModuleManager.h\"\nIMPLEMENT_PRIMARY_GAME_MODULE(FDefaultGameModuleImpl, Relay, \"Relay\");\n").map_err(io)?;
	fs::write(src.join("RelayData.h"), native_header(l)).map_err(io)?;
	fs::write(src.join("RelayMode.h"), include_str!("../ue/RelayMode.h")).map_err(io)?;
	fs::write(src.join("RelayMode.cpp"), include_str!("../ue/RelayMode.cpp")).map_err(io)?;
	Ok(())
}
fn tool_path(p: &Path) -> Result<PathBuf> {
	// Rust canonicalize uses extended Windows paths. Batch tools expect normal drive paths.
	let abs = fs::canonicalize(p).map_err(io)?;
	let path = abs
		.to_str()
		.ok_or_else(|| diagnostic("E_PATH", 0, "路径不是有效 Unicode", "使用本地工程目录"))?;
	let normal = path.strip_prefix(r"\\?\").unwrap_or(path);
	if normal.contains(['&', '|', '^', '%', '!', '<', '>', '\n', '\r', '"']) || normal.starts_with("UNC\\") {
		return Err(diagnostic("E_PATH", 0, "路径包含批处理特殊字符", "换用本地普通路径"));
	}
	Ok(PathBuf::from(normal))
}
fn invoke(exe: &Path, args: &[&str], out: &Path, name: &str, timeout: u64) -> Result<()> {
	let log = fs::File::create_new(out.join(format!("{name}.log"))).map_err(io)?;
	let mut proc = Command::new(exe)
		.args(args)
		.stdin(Stdio::null())
		.stderr(log.try_clone().map_err(io)?)
		.stdout(log)
		.spawn()
		.map_err(io)?;
	let now = Instant::now();
	loop {
		if let Some(code) = proc.try_wait().map_err(io)? {
			return if code.success() {
				Ok(())
			} else {
				Err(diagnostic(
					"E_UE_STAGE",
					0,
					&format!("UE 阶段 {name} 失败"),
					&format!("查看 {name}.log"),
				))
			};
		}
		if now.elapsed() > Duration::from_secs(timeout) {
			let _ = proc.kill();
			let _ = proc.wait();
			return Err(diagnostic(
				"E_UE_TIMEOUT",
				0,
				&format!("UE 阶段 {name} 超时"),
				"查看阶段日志并检查工具链",
			));
		}
		std::thread::sleep(Duration::from_millis(250));
	}
}
pub fn build(root: &Path, dir: &Path, report: &str) -> Result<String> {
	let out = tool_path(dir)?;
	let engine = tool_path(root)?.join("Engine");
	let editor = engine.join("Binaries/Win64/UnrealEditor.exe");
	let ubt = engine.join("Build/BatchFiles/Build.bat");
	let uat = engine.join("Build/BatchFiles/RunUAT.bat");
	for p in [&editor, &ubt, &uat] {
		if !p.is_file() {
			return Err(diagnostic(
				"E_UE_MISSING",
				0,
				&format!(
					"未找到 {}，仅生成了工程与离线样例",
					p.file_name().unwrap().to_string_lossy()
				),
				"需要完整的 UE 5.9 Win64 编译环境",
			));
		}
	}
	let project = out.join("Native/Relay.uproject");
	let arg = project.to_string_lossy();
	let project_arg = format!("-project={arg}");
	invoke(
		&ubt,
		&[
			"RelayEditor",
			"Win64",
			"Development",
			&project_arg,
			"-WaitMutex",
			"-NoHotReloadFromIDE",
		],
		&out,
		"editor-build",
		7200,
	)?;
	invoke(
		&editor,
		&[
			&arg,
			"/Engine/Maps/Entry",
			"-game",
			"-RenderOffscreen",
			"-unattended",
			"-NoSplash",
			"-NoSound",
			"-NoLoadingScreen",
			"-SpecForgeCapture",
			"-ResX=1440",
			"-ResY=810",
		],
		&out,
		"capture",
		1800,
	)?;
	let capture = out.join("Native/Saved/SpecForge.png");
	if !capture.is_file() || !fs::read(&capture).map_err(io)?.starts_with(b"\x89PNG\r\n\x1a\n") {
		return Err(diagnostic(
			"E_UE_CAPTURE",
			0,
			"UE 未生成预期 PNG",
			"检查 capture.log、GPU 和着色器",
		));
	}
	let archive = out.join("WindowsBuild");
	invoke(
		&uat,
		&[
			"BuildCookRun",
			&project_arg,
			"-noP4",
			"-unattended",
			"-platform=Win64",
			"-clientconfig=Development",
			"-map=/Engine/Maps/Entry",
			"-build",
			"-cook",
			"-stage",
			"-pak",
			"-package",
			"-archive",
			&format!("-archivedirectory={}", archive.display()),
		],
		&out,
		"package",
		7200,
	)?;
	if !archive.join("Windows/Relay.exe").is_file() {
		return Err(diagnostic(
			"E_UE_PACKAGE",
			0,
			"未找到 Windows/Relay.exe",
			"查看 package.log 与归档布局",
		));
	}
	let native=report.replace("\"ue_packaged\":false","\"ue_packaged\":true,\"ue_capture\":\"Native/Saved/SpecForge.png\",\"executable\":\"WindowsBuild/Windows/Relay.exe\"").replace("\"portable-svg\"","\"ue-win64\"");
	fs::write(out.join("ue-report.json"), &native).map_err(io)?;
	Ok(native)
}
#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn native_matches_graph() {
		let l = Level::parse(include_str!("../examples/tide.game")).unwrap();
		let h = native_header(&l);
		assert_eq!(h.matches("\t{{").count(), l.cells.len());
		assert!(h.contains("W=9, H=7, Start=54, Exit=8, All=7, Count=3"));
	}
}
