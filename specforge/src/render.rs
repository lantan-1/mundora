use crate::Level;
use std::fmt::Write;
fn escape(v: &str) -> String {
	v.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
pub fn scene(l: &Level) -> String {
	let mut ripple = String::new();
	let mut seed = 927u32;
	let mut noise = || {
		seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
		seed >> 16
	};
	for _ in 0..205 {
		let x = noise() % 1440;
		let y = 384 + noise() % 385;
		let len = 8 + noise() % 92;
		let color = if y < 480 { "#ffd5a1" } else { "#99bed2" };
		let opacity = 12 + noise() % 26;
		let thick = if y < 530 { 1 } else { 2 };
		write!(
			ripple,
			r##"<path d="M{x} {y}h{len}" stroke="{color}" opacity=".{opacity}" stroke-width="{thick}"/>"##
		)
		.unwrap();
	}
	for _ in 0..59 {
		let x = noise() % 1440;
		let y = noise() % 182;
		let r = if noise() % 3 == 0 { "1.3" } else { ".7" };
		write!(
			ripple,
			r##"<circle cx="{x}" cy="{y}" r="{r}" fill="#fff3c5" opacity=".53"/>"##
		)
		.unwrap();
	}
	let mut s = include_str!("../art/sky.svg").replace("@@WATER@@", &ripple);
	let scale = (904.0 / (l.w as f64 * 96.)).min(451.0 / (l.h as f64 * 64.)).min(1.38);
	let x = 720. - l.w as f64 * 48. * scale;
	let y = 468. - l.h as f64 * 32. * scale;
	let title = escape(&l.title);
	let count = l.stars.len();
	let size = if l.title.chars().count() > 10 { 32 } else { 47 };
	write!(s,r##"<g font-family="Microsoft YaHei, PingFang SC, sans-serif" fill="#fff2d2">
 <g transform="translate(64 57)"><circle cx="23" cy="23" r="22" stroke="#ffce82" stroke-width="1.6" fill="none"/><path d="M23-6L28 18L43 23L28 27L23 52L18 27L4 23L18 18Z" fill="#ffcf85"/><circle cx="23" cy="23" r="4" fill="#66454d"/></g>
 <text x="131" y="95" font-weight="700" font-size="{size}" letter-spacing="4">{title}</text>
 <text x="135" y="128" fill="#ffd497" font-family="Segoe UI, sans-serif" font-size="15" font-weight="600" letter-spacing="6">DUSK RELAY</text>
 <g transform="translate(1092 50)"><rect width="292" height="76" rx="20" fill="#1a203b" opacity=".65" stroke="#fed998" stroke-opacity=".23"/>
 <use href="#shard" transform="translate(35 47) scale(.65)"/><text x="62" y="49" font-size="29" font-weight="600"><tspan id="picked">0</tspan><tspan fill="#ccbace"> / {count}</tspan></text>
 <path d="M144 19V57" stroke="#a592a6" stroke-opacity=".5"/><text x="172" y="47" font-size="18" fill="#e3cbd0">步数</text><text x="251" y="49" id="steps" text-anchor="middle" font-size="29" font-weight="600">0</text></g>
 <ellipse cx="720" cy="709" rx="477" ry="47" fill="#111e37" opacity=".56" filter="url(#soft)"/>
 <g id="board" transform="translate({x:.2} {y:.2}) scale({scale:.5})">"##).unwrap();
	for (p, &ch) in l.cells.iter().enumerate() {
		if ch == b'~' {
			continue;
		}
		let (x, y) = ((p % l.w) * 96, (p / l.w) * 64);
		let front = p + l.w >= l.cells.len() || l.cells[p + l.w] == b'~';
		let depth = if front { 94 + noise() % 19 } else { 78 };
		write!(s,r##"<g transform="translate({x} {y})"><path d="M0 8H96V{depth}L82 {}H13L0 {depth}Z" fill="url(#stone)" stroke="#192843" stroke-width="2"/>"##,depth+8).unwrap();
		if front {
			write!(s,r##"<path d="M8 61H89V78H8Z" fill="#314762"/><path d="M21 82H74M34 87H60" stroke="#60808b" opacity=".58"/><path d="M5 75V{}L18 {}V76Z" fill="#3e526a" opacity=".45"/>"##,depth-3,depth+3).unwrap();
		}
		let shade = if (p / l.w + p % l.w) % 2 == 0 {
			"#5e8990"
		} else {
			"#57818c"
		};
		write!(s,r##"<path d="M7 0H89L95 6V58L89 63H7L1 58V6Z" fill="{shade}" stroke="#22354d" stroke-width="2"/><path d="M7 3H88L92 7V56L87 60H8L4 56V7Z" fill="url(#floor)" opacity=".63"/><path d="M3 13V7L9 2H87L93 7" fill="none" stroke="#a6bdac" stroke-opacity=".72" stroke-width="2"/><path d="M5 54L10 59H85L91 54" stroke="#315965" fill="none" stroke-width="2"/>"##).unwrap();
		if ch != b'#' {
			s.push_str(r##"<path d="M44 33L48 30L52 33L48 36Z" fill="#c0d5bc" opacity=".48"/>"##);
			if noise() % 3 == 0 {
				s.push_str(r##"<path d="M15 48h12l6-5m-8 5 2 4M64 16h9" fill="none" stroke="#335260" opacity=".6"/>"##);
			}
		}
		s.push_str("</g>");
	}
	for (p, &ch) in l.cells.iter().enumerate() {
		let (x, y) = ((p % l.w) * 96 + 48, (p / l.w) * 64 + 32);
		match ch{
   b'#'=>write!(s,r##"<g transform="translate({x} {y})"><path d="M-44-18H43L54 27H-34L-46 16Z" fill="#192a41" opacity=".56"/><path d="M-42-33H42V11L32 22H-32L-42 11Z" fill="#272c49" stroke="#192640" stroke-width="2"/><path d="M-32-16H32V20H-32Z" fill="#363651"/><path d="M-24 6H-12L-6 12H6L12 6H24" fill="none" stroke="#756077" stroke-width="2"/><path d="M-42-37L-30-46H30L42-37V-13L32-4H-32L-42-13Z" fill="url(#block)" stroke="#252943" stroke-width="2"/><path d="M-41-28V-36L-30-45H31L41-36" stroke="#c79289" fill="none" stroke-width="2.5"/><path d="M-24-25L0-36L24-25L0-14Z" stroke="#88758b" stroke-width="1.5" fill="#414362"/><path d="M-8-25L0-29L8-25L0-21Z" fill="#da9682"/><path d="M-36-3V9M36-3V9" stroke="#ae7976" stroke-width="2"/></g>"##).unwrap(),
   b'*'=>write!(s,r##"<g id="gem{p}" transform="translate({x} {y})"><use href="#shard"/></g>"##).unwrap(),
   b'E'=>write!(s,r##"<g id="gate" transform="translate({x} {y})"><use href="#portal"/></g>"##).unwrap(),
   _=>{}
  }
	}
	let (px, py) = ((l.start % l.w) * 96 + 48, (l.start / l.w) * 64 + 32);
	write!(s,r##"<g id="cursor"></g><g id="pilot" transform="translate({px} {py})"><use href="#pawn"/></g></g>
 <g font-size="19"><text x="720" y="776" text-anchor="middle" fill="#f7dfbb" id="message" letter-spacing="2">滑到尽头，集齐晶石后停在星门</text>
 <g transform="translate(74 813)" fill="#182942" stroke="#7f8b9f" stroke-width="1.5">
 <g data-dir="3"><rect width="48" height="45" rx="10"/><path d="M34 22H14M22 14L13 22L22 30" stroke="#f4e9d3" stroke-width="2.6" fill="none"/></g>
 <g data-dir="0" transform="translate(57)"><rect width="48" height="45" rx="10"/><path d="M24 32V12M16 20L24 11L32 20" stroke="#f4e9d3" stroke-width="2.6" fill="none"/></g>
 <g data-dir="2" transform="translate(114)"><rect width="48" height="45" rx="10"/><path d="M24 12V32M16 24L24 33L32 24" stroke="#f4e9d3" stroke-width="2.6" fill="none"/></g>
 <g data-dir="1" transform="translate(171)"><rect width="48" height="45" rx="10"/><path d="M14 22H34M26 14L35 22L26 30" stroke="#f4e9d3" stroke-width="2.6" fill="none"/></g></g>
 <text x="316" y="843" fill="#c0cadd">方向键 / WASD / 滑动</text>
 <g id="hint" transform="translate(915 812)"><rect width="133" height="47" rx="12" fill="#342f41" stroke="#ecbe7a"/><path d="M25 11L34 23L25 35L16 23Z" fill="none" stroke="#ffd689" stroke-width="2"/><text x="44" y="31" fill="#ffdaa2">提示 H</text></g>
 <g id="undo" transform="translate(1064 812)"><rect width="133" height="47" rx="12" fill="#1e2e47" stroke="#58687d"/><path d="M17 19H29Q40 19 35 30H23M23 13L16 19L23 25" fill="none" stroke="#d3d8e3" stroke-width="2"/><text x="45" y="31">撤销 Z</text></g>
 <g id="restart" transform="translate(1213 812)"><rect width="143" height="47" rx="12" fill="#1e2e47" stroke="#58687d"/><path d="M18 20A10 10 0 1 1 18 27M18 12V21H27" fill="none" stroke="#d3d8e3" stroke-width="2"/><text x="48" y="31">重来 R</text></g>
 </g></g></svg>"##).unwrap();
	s
}
