use crate::{diagnostic, quote, Result};
use std::collections::VecDeque;

pub const KEYS: [char; 4] = ['U', 'R', 'D', 'L'];
pub const DIR: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
#[derive(Clone, Copy, Debug, Default)]
pub struct Edge {
	pub to: usize,
	pub mask: u32,
}
#[derive(Debug)]
pub struct Level {
	pub title: String,
	pub w: usize,
	pub h: usize,
	pub cells: Vec<u8>,
	pub start: usize,
	pub exit: usize,
	pub stars: Vec<usize>,
	pub moves: Vec<[Edge; 4]>,
	pub solution: String,
	pub hints: Vec<i8>,
}
impl Level {
	pub fn parse(s: &str) -> Result<Self> {
		if s.len() > 32768 {
			return Err(diagnostic("E_SIZE", 0, "规格超过 32 KiB", "精简说明或拆分关卡"));
		}
		let mut title = None;
		let mut rules = false;
		let mut version = false;
		let mut grid = false;
		let mut done = false;
		let (mut cells, mut stars, mut w, mut first) = (Vec::new(), Vec::new(), 0, 0);
		let (mut spawn, mut gate) = (None, None);
		for (i, raw) in s.trim_start_matches('\u{feff}').lines().enumerate() {
			let line = i + 1;
			let t = raw.trim();
			if grid && t != "end" {
				if t.is_empty() || !t.is_ascii() || !t.bytes().all(|b| b".#~SE*".contains(&b)) {
					return Err(diagnostic(
						"E_TILE",
						line,
						"地图含非法字符或空行",
						"仅使用 . # ~ S E *，以 end 结束",
					));
				}
				if w == 0 {
					w = t.len();
					first = line;
				}
				if w != t.len() || !(3..=16).contains(&w) {
					return Err(diagnostic(
						"E_WIDTH",
						line,
						"地图行宽不一致或超限",
						"使用 3 到 16 列的等宽字符地图",
					));
				}
				if cells.len() >= w * 12 {
					return Err(diagnostic("E_HEIGHT", line, "地图超高", "最多 12 行"));
				}
				for b in t.bytes() {
					let p = cells.len();
					match b {
						b'S' => {
							if spawn.replace(p).is_some() {
								return Err(diagnostic("E_SPAWN", line, "重复出生点", "只保留一个 S"));
							}
						}
						b'E' => {
							if gate.replace(p).is_some() {
								return Err(diagnostic("E_GATE", line, "重复终点", "只保留一个 E"));
							}
						}
						b'*' => {
							stars.push(p);
							if stars.len() > 6 {
								return Err(diagnostic("E_STARS", line, "晶石过多", "最多 6 枚"));
							}
						}
						_ => {}
					}
					cells.push(b)
				}
				continue;
			}
			if t.is_empty() || t.starts_with('#') {
				continue;
			}
			if done {
				return Err(diagnostic("E_TRAILING", line, "end 后仍有指令", "删除多余指令"));
			}
			if !version && t != "spec 1" {
				return Err(diagnostic("E_VERSION", line, "未知版本", "首行声明 spec 1"));
			}
			match t {
				"spec 1" if !version => version = true,
				"rules glide" if !rules => rules = true,
				"board" if rules && title.is_some() => grid = true,
				"end" if grid => {
					grid = false;
					done = true
				}
				_ if t.starts_with("title ") && title.is_none() => {
					let v = t[6..].trim();
					if v.chars().count() > 20 || v.is_empty() || v.chars().any(|c| c.is_control()) {
						return Err(diagnostic(
							"E_TITLE",
							line,
							"标题长度或字符无效",
							"使用 1 到 20 个可见字符",
						));
					}
					title = Some(v.to_string())
				}
				_ => {
					return Err(diagnostic(
						"E_SYNTAX",
						line,
						"未知、重复或顺序错误的指令",
						"依次填写 spec 1、title 名称、rules glide、board、地图、end",
					))
				}
			}
		}
		if !done || w == 0 || cells.len() < w * 2 {
			return Err(diagnostic(
				"E_BOARD",
				s.lines().count().max(1),
				"地图不完整",
				"使用 board 和 end 包含至少两行地图",
			));
		}
		let (Some(start), Some(exit)) = (spawn, gate) else {
			return Err(diagnostic("E_ENDPOINT", first, "缺少出生点或终点", "各放置一个 S 和 E"));
		};
		if stars.is_empty() {
			return Err(diagnostic("E_STARS", first, "缺少晶石", "加入至少一个 *"));
		}
		let h = cells.len() / w;
		let mut l = Level {
			title: title.unwrap(),
			w,
			h,
			start,
			exit,
			stars,
			moves: vec![[Edge::default(); 4]; cells.len()],
			cells,
			solution: String::new(),
			hints: vec![],
		};
		l.compile(first)?;
		Ok(l)
	}
	pub fn all(&self) -> u32 {
		(1 << self.stars.len()) - 1
	}
	fn compile(&mut self, first: usize) -> Result<()> {
		let n = self.cells.len();
		for p in 0..n {
			for (d, (dx, dy)) in DIR.iter().copied().enumerate() {
				let (mut x, mut y) = ((p % self.w) as i32, (p / self.w) as i32);
				let mut e = Edge { to: p, mask: 0 };
				if !b"#~".contains(&self.cells[p]) {
					loop {
						x += dx;
						y += dy;
						if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
							break;
						}
						let to = y as usize * self.w + x as usize;
						if b"#~".contains(&self.cells[to]) {
							break;
						}
						e.to = to;
						if let Some(bit) = self.stars.iter().position(|s| *s == to) {
							e.mask |= 1 << bit
						}
					}
				}
				self.moves[p][d] = e;
			}
		}
		// Reverse BFS supplies a shortest valid hint for every solvable position, including detours.
		let total = n * (1 << self.stars.len());
		let mut rev = vec![Vec::new(); total];
		for k in 0..total {
			for d in 0..4 {
				let e = self.moves[k % n][d];
				if e.to != k % n {
					rev[e.to + n * ((k / n) | e.mask as usize)].push((k, d as i8))
				}
			}
		}
		self.hints = vec![-1; total];
		let goal = self.exit + self.all() as usize * n;
		let mut q = VecDeque::from([goal]);
		self.hints[goal] = 4;
		while let Some(k) = q.pop_front() {
			for &(prev, d) in &rev[k] {
				if self.hints[prev] < 0 {
					self.hints[prev] = d;
					q.push_back(prev);
				}
			}
		}
		if self.hints[self.start] < 0 {
			return Err(diagnostic(
				"E_UNSOLVABLE",
				first + self.exit / self.w,
				"起点无法完成全部目标并停靠终点",
				"调整障碍，让晶石可经过且能在 E 处停下",
			));
		}
		let mut k = self.start;
		while k != goal {
			let d = self.hints[k] as usize;
			self.solution.push(KEYS[d]);
			let e = self.moves[k % n][d];
			k = e.to + n * ((k / n) | e.mask as usize);
		}
		Ok(())
	}
	pub fn json(&self) -> String {
		let grid = self
			.cells
			.chunks(self.w)
			.map(|r| quote(std::str::from_utf8(r).unwrap()))
			.collect::<Vec<_>>()
			.join(",");
		let moves = self
			.moves
			.iter()
			.map(|row| {
				format!(
					"[{}]",
					row.iter()
						.map(|e| format!("[{},{}]", e.to, e.mask))
						.collect::<Vec<_>>()
						.join(",")
				)
			})
			.collect::<Vec<_>>()
			.join(",");
		format!(
			r#"{{"schema":1,"rules":"glide","title":{},"grid":[{}],"w":{},"h":{},"start":{},"exit":{},"stars":{:?},"all":{},"moves":[{}],"hints":{:?},"solution":"{}"}}"#,
			quote(&self.title),
			grid,
			self.w,
			self.h,
			self.start,
			self.exit,
			self.stars,
			self.all(),
			moves,
			self.hints,
			self.solution
		)
	}
}
#[cfg(test)]
mod tests {
	use super::*;
	const EX: &str = include_str!("../examples/tide.game");
	#[test]
	fn solves_sample() {
		let l = Level::parse(EX).unwrap();
		let (mut p, mut m) = (l.start, 0);
		for a in l.solution.chars() {
			let e = l.moves[p][KEYS.iter().position(|k| *k == a).unwrap()];
			assert_ne!(p, e.to);
			p = e.to;
			m |= e.mask
		}
		assert_eq!((p, m), (l.exit, l.all()));
	}
	#[test]
	fn error_line() {
		assert!(Level::parse(&EX.replace("..*..#..E", "..*..#..X"))
			.unwrap_err()
			.contains(r#""line":6"#));
	}
	#[test]
	fn rejects_duplicates() {
		assert!(Level::parse(&EX.replace("..*..#..E", "S.*..#..E"))
			.unwrap_err()
			.contains("E_SPAWN"));
	}
	#[test]
	fn rejects_wrong_width() {
		assert!(Level::parse(&EX.replace("..*..#..E", "E"))
			.unwrap_err()
			.contains("E_WIDTH"))
	}
	#[test]
	fn reports_impossible() {
		let s = "spec 1\ntitle Test\nrules glide\nboard\nS#E\n.#*\nend";
		assert!(Level::parse(s).unwrap_err().contains("E_UNSOLVABLE"));
	}
	#[test]
	fn collects_during_slide() {
		let s = "spec 1\ntitle 海\nrules glide\nboard\nS**E\n####\nend";
		let l = Level::parse(s).unwrap();
		assert_eq!(l.solution, "R");
		assert_eq!(l.moves[0][1].mask, 3)
	}
	#[test]
	fn handles_bom_and_crlf() {
		assert!(Level::parse(&format!("\u{feff}{}", EX.replace('\n', "\r\n"))).is_ok())
	}
}
