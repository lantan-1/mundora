#![windows_subsystem = "windows"]
#![allow(dead_code)]
mod geometry;
mod island;
mod raster;
mod session;
mod world;
use session::Game;
use std::{
	cell::RefCell,
	ffi::c_void as Void,
	fs,
	path::Path,
	ptr::{null, null_mut},
	time::Instant,
};
type Handle = *mut Void;
#[repr(C)]
struct WindowClass {
	style: u32,
	callback: unsafe extern "system" fn(Handle, u32, usize, isize) -> isize,
	cls: i32,
	win: i32,
	instance: Handle,
	icon: Handle,
	cursor: Handle,
	brush: Handle,
	menu: *const u16,
	name: *const u16,
}
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Rect {
	l: i32,
	t: i32,
	r: i32,
	b: i32,
}
#[repr(C)]
struct Paint {
	hdc: Handle,
	erase: i32,
	rect: Rect,
	restore: i32,
	update: i32,
	extra: [u8; 32],
}
#[repr(C)]
struct Msg {
	hwnd: Handle,
	id: u32,
	w: usize,
	l: isize,
	time: u32,
	x: i32,
	y: i32,
	private: u32,
}
#[link(name = "kernel32")]
extern "system" {
	fn GetModuleHandleW(n: *const u16) -> Handle;
	fn LoadLibraryExW(file: *const u16, reserved: Handle, flags: u32) -> Handle;
	fn GetProcAddress(module: Handle, name: *const u8) -> Handle;
	fn FreeLibrary(module: Handle) -> i32;
}
unsafe fn detach_ime(h: Handle) {
	// LOAD_LIBRARY_SEARCH_SYSTEM32. No import library required in the portable GNU kit.
	let module = LoadLibraryExW(wide("imm32.dll").as_ptr(), null_mut(), 0x800);
	if !module.is_null() {
		let proc = GetProcAddress(module, b"ImmAssociateContext\0".as_ptr());
		if !proc.is_null() {
			let associate: unsafe extern "system" fn(Handle, Handle) -> Handle = std::mem::transmute(proc);
			associate(h, null_mut());
		}
		FreeLibrary(module);
	}
}
#[link(name = "user32")]
extern "system" {
	fn RegisterClassW(c: *const WindowClass) -> u16;
	fn LoadCursorW(h: Handle, c: *const u16) -> Handle;
	fn CreateWindowExW(
		ex: u32,
		cls: *const u16,
		name: *const u16,
		style: u32,
		x: i32,
		y: i32,
		w: i32,
		h: i32,
		parent: Handle,
		menu: Handle,
		inst: Handle,
		param: Handle,
	) -> Handle;
	fn GetMessageW(msg: *mut Msg, w: Handle, min: u32, max: u32) -> i32;
	fn TranslateMessage(msg: *const Msg) -> i32;
	fn DispatchMessageW(msg: *const Msg) -> isize;
	fn DefWindowProcW(h: Handle, m: u32, w: usize, l: isize) -> isize;
	fn DestroyWindow(h: Handle) -> i32;
	fn PostQuitMessage(code: i32);
	fn BeginPaint(h: Handle, p: *mut Paint) -> Handle;
	fn EndPaint(h: Handle, p: *const Paint) -> i32;
	fn GetClientRect(h: Handle, r: *mut Rect) -> i32;
	fn InvalidateRect(h: Handle, r: *const Rect, erase: i32) -> i32;
	fn SetTimer(h: Handle, id: usize, ms: u32, func: Handle) -> usize;
	fn MessageBoxW(h: Handle, text: *const u16, title: *const u16, flags: u32) -> i32;
	fn FillRect(dc: Handle, r: *const Rect, b: Handle) -> i32;
	fn SetProcessDPIAware() -> i32;
	fn GetSystemMetrics(id: i32) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
	fn StretchDIBits(
		dc: Handle,
		x: i32,
		y: i32,
		w: i32,
		h: i32,
		sx: i32,
		sy: i32,
		sw: i32,
		sh: i32,
		p: *const u32,
		info: *const i32,
		usage: u32,
		op: u32,
	) -> i32;
	fn CreateCompatibleDC(dc: Handle) -> Handle;
	fn CreateCompatibleBitmap(dc: Handle, w: i32, h: i32) -> Handle;
	fn DeleteDC(dc: Handle) -> i32;
	fn BitBlt(dc: Handle, x: i32, y: i32, w: i32, h: i32, src: Handle, sx: i32, sy: i32, op: u32) -> i32;
	fn CreateSolidBrush(c: u32) -> Handle;
	fn DeleteObject(o: Handle) -> i32;
	fn SetBkMode(dc: Handle, m: i32) -> i32;
	fn SetTextColor(dc: Handle, c: u32) -> u32;
	fn SelectObject(dc: Handle, o: Handle) -> Handle;
	fn TextOutW(dc: Handle, x: i32, y: i32, s: *const u16, n: i32) -> i32;
	fn CreateFontW(
		h: i32,
		w: i32,
		e: i32,
		o: i32,
		weight: i32,
		it: u32,
		under: u32,
		strike: u32,
		cs: u32,
		out: u32,
		clip: u32,
		q: u32,
		pf: u32,
		name: *const u16,
	) -> Handle;
}
fn wide(s: &str) -> Vec<u16> {
	s.encode_utf16().chain(Some(0)).collect()
}
struct App {
	game: Game,
	last: Instant,
	frame: Vec<u32>,
}
thread_local! {static APP:RefCell<Option<App>>=const{RefCell::new(None)};}
fn info(g: &Game) -> String {
	if g.finished() {
		return format!("潮灯已点亮！  共 {} 步    按 R 再玩一次", g.state.history.len());
	}
	match g.state.feedback {
		1 => "前方受阻，换一个方向试试".into(),
		2 => "这条路已走不通，按 Z 撤销".into(),
		3..=6 => format!(
			"提示    向{}滑行",
			["上", "右", "下", "左"][g.state.feedback as usize - 3]
		),
		_ if g.state.mask == g.world.all() => "晶石已集齐，停在红色门楼下".into(),
		_ => "方向键 / WASD  滑行      Q E  转向      H  提示      Z  撤销      R  重来".into(),
	}
}
unsafe fn label(dc: Handle, x: i32, y: i32, sz: i32, color: u32, v: &str) {
	let font = CreateFontW(
		-sz,
		0,
		0,
		0,
		600,
		0,
		0,
		0,
		1,
		0,
		0,
		5,
		0,
		wide("Microsoft YaHei UI").as_ptr(),
	);
	let prev = SelectObject(dc, font);
	SetTextColor(dc, color);
	let s = wide(v);
	TextOutW(dc, x, y, s.as_ptr(), s.len() as i32 - 1);
	SelectObject(dc, prev);
	DeleteObject(font);
}
unsafe fn paint(h: Handle, app: &mut App) {
	let mut p: Paint = std::mem::zeroed();
	let window = BeginPaint(h, &mut p);
	if window.is_null() {
		return;
	}
	let mut r = Rect::default();
	GetClientRect(h, &mut r);
	if r.r <= 0 || r.b <= 0 {
		EndPaint(h, &p);
		return;
	}
	// Present the picture and its text together, including during a camera rebuild.
	let buffer = CreateCompatibleDC(window);
	let bitmap = CreateCompatibleBitmap(window, r.r, r.b);
	let old = if buffer.is_null() || bitmap.is_null() {
		null_mut()
	} else {
		SelectObject(buffer, bitmap)
	};
	let dc = if old.is_null() { window } else { buffer };
	let brush = CreateSolidBrush(0x352513);
	let now = Instant::now();
	app.game.frame((now - app.last).as_secs_f32());
	app.last = now;
	let g = &app.game;
	let (w, ht) = (g.paint.width as i32, g.paint.height as i32);
	for (a, b) in app.frame.iter_mut().zip(&g.paint.pixels) {
		*a = (*b & 0xff00ff00) | ((*b & 255) << 16) | ((*b >> 16) & 255);
	}
	let f = ((r.r as f32 / w as f32).min(r.b as f32 / ht as f32)).max(0.01);
	let (dw, dh) = ((f * w as f32) as i32, (f * ht as f32) as i32);
	let (x, y) = ((r.r - dw) / 2, (r.b - dh) / 2);
	let bmp = [40, w, -ht, 0x200001, 0, 0, 0, 0, 0, 0];
	let bar = (dh / 13).max(1);
	let source_bar = ht / 13;
	for rect in [
		Rect {
			l: 0,
			t: 0,
			r: x,
			b: r.b,
		},
		Rect {
			l: x + dw,
			t: 0,
			r: r.r,
			b: r.b,
		},
		Rect {
			l: x,
			t: 0,
			r: x + dw,
			b: y + bar,
		},
		Rect {
			l: x,
			t: y + dh - bar,
			r: x + dw,
			b: r.b,
		},
	] {
		FillRect(dc, &rect, brush);
	}
	StretchDIBits(
		dc,
		x,
		y + bar,
		dw,
		dh - 2 * bar,
		0,
		source_bar,
		w,
		ht - 2 * source_bar,
		app.frame.as_ptr(),
		bmp.as_ptr(),
		0,
		0x00cc0020,
	);
	SetBkMode(dc, 1);
	let font = (dh / 35).max(11);
	let top = y + bar / 2 - font * 2 / 3;
	let title_size = font.min(dw / 2 / (g.world.title.chars().count() as i32).max(1)).max(8);
	label(dc, x + dw / 32, top, title_size, 0xdff6ff, &g.world.title);
	label(
		dc,
		x + dw * 60 / 100,
		top,
		font,
		0x80d7ff,
		&format!(
			"晶石  {} / {}     步数  {}     最短  {}",
			g.state.mask.count_ones(),
			g.world.stars.len(),
			g.state.history.len(),
			g.world.solution.len()
		),
	);
	label(
		dc,
		x + dw / 32,
		y + dh - bar / 2 - font / 2,
		(font * 4 / 5).max(10),
		0xd4f5ea,
		&info(g),
	);
	DeleteObject(brush);
	if !old.is_null() {
		BitBlt(window, 0, 0, r.r, r.b, buffer, 0, 0, 0x00cc0020);
		SelectObject(buffer, old);
	}
	if !bitmap.is_null() {
		DeleteObject(bitmap);
	}
	if !buffer.is_null() {
		DeleteDC(buffer);
	}
	EndPaint(h, &p);
}
unsafe extern "system" fn callback(h: Handle, m: u32, w: usize, l: isize) -> isize {
	match m {
		2 => {
			PostQuitMessage(0);
			0
		}
		0x14 => 1,
		0x0f => {
			APP.with_borrow_mut(|a| {
				if let Some(app) = a {
					paint(h, app)
				}
			});
			0
		}
		0x113 => {
			InvalidateRect(h, null(), 0);
			0
		}
		0x100 => {
			if w == 27 {
				DestroyWindow(h);
				return 0;
			}
			if l & (1 << 30) == 0 {
				let key = match w {
					38 | 87 => 0,
					39 | 68 => 1,
					40 | 83 => 2,
					37 | 65 => 3,
					90 | 8 => 4,
					82 => 5,
					72 => 6,
					81 => 7,
					69 => 8,
					_ => return 0,
				};
				APP.with_borrow_mut(|a| {
					if let Some(app) = a {
						app.game.key(key)
					}
				});
				InvalidateRect(h, null(), 0);
			}
			0
		}
		_ => DefWindowProcW(h, m, w, l),
	}
}
fn verify(mut game: Game, path: &Path) -> Result<(), String> {
	use std::io::Write;
	let route = game.world.solution.clone();
	game.frame(0.);
	let start = world::crc32(&game.paint.bmp());
	game.key(8);
	game.frame(0.04);
	let side = world::crc32(&game.paint.bmp());
	game.key(7);
	game.key(6);
	if game.state.hint.is_none() || side == start {
		return Err("相机或提示检查失败".into());
	}
	game.key(5);
	for &k in &route {
		game.key(k);
		for _ in 0..4 {
			game.frame(0.08);
		}
	}
	if !game.finished() {
		return Err("未到达终点".into());
	}
	let end = world::crc32(&game.paint.bmp());
	game.key(4);
	if game.finished() {
		return Err("撤销失败".into());
	}
	game.key(5);
	if !game.state.history.is_empty() || game.state.mask != 0 {
		return Err("重开失败".into());
	}
	let result = format!(
		r#"{{"ok":true,"won":true,"moves":{},"camera":true,"undo":true,"hint":true,"restart":true,"frame_crc32":[{start},{side},{end}]}}"#,
		route.len()
	);
	fs::File::create_new(path)
		.and_then(|mut f| f.write_all(result.as_bytes()))
		.map_err(|e| e.to_string())
}
fn run() -> Result<(), String> {
	let exe = std::env::current_exe().map_err(|e| e.to_string())?;
	let data = fs::read(exe.with_file_name("world.sfg")).map_err(|_| "请把 world.sfg 保留在游戏程序旁边")?;
	let game = Game::new(&data, 1280, 800)?;
	if std::env::args().nth(1).as_deref() == Some("--verify") {
		let out = std::env::args_os().nth(2).ok_or("缺少验证输出路径")?;
		return verify(game, Path::new(&out));
	}
	let title = wide(&format!("{}  ·  SpecForge 3D", game.world.title));
	APP.with_borrow_mut(|a| {
		*a = Some(App {
			game,
			last: Instant::now(),
			frame: vec![0; 1280 * 800],
		})
	});
	unsafe {
		SetProcessDPIAware();
		let inst = GetModuleHandleW(null());
		let id = wide("SpecForgeIslandView");
		let wc = WindowClass {
			style: 3,
			callback,
			cls: 0,
			win: 0,
			instance: inst,
			icon: null_mut(),
			cursor: LoadCursorW(null_mut(), 32512usize as _),
			brush: null_mut(),
			menu: null(),
			name: id.as_ptr(),
		};
		if RegisterClassW(&wc) == 0 {
			return Err("窗口注册失败".into());
		}
		let width = (GetSystemMetrics(0) * 9 / 10)
			.min(1344)
			.min((GetSystemMetrics(1) - 115) * 8 / 5)
			.max(640);
		let h = CreateWindowExW(
			0,
			id.as_ptr(),
			title.as_ptr(),
			0x10cf0000,
			i32::MIN,
			i32::MIN,
			width,
			width * 5 / 8 + 36,
			null_mut(),
			null_mut(),
			inst,
			null_mut(),
		);
		if h.is_null() {
			return Err("无法创建窗口".into());
		}
		// This window has no text fields. Keep letter shortcuts out of IME composition.
		detach_ime(h);
		SetTimer(h, 1, 33, null_mut());
		let mut msg: Msg = std::mem::zeroed();
		while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
			TranslateMessage(&msg);
			DispatchMessageW(&msg);
		}
	}
	Ok(())
}
fn main() {
	if let Err(msg) = run() {
		if std::env::args().len() == 1 {
			unsafe {
				MessageBoxW(null_mut(), wide(&msg).as_ptr(), wide("SpecForge").as_ptr(), 16);
			}
		}
		std::process::exit(2)
	}
}
