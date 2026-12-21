use crate::{
	raster::Painter,
	world::{State, World},
};
pub struct Game {
	pub world: World,
	pub state: State,
	pub paint: Painter,
	pub time: f32,
	pub actions: std::collections::VecDeque<u8>,
}
impl Game {
	pub fn new(data: &[u8], width: usize, height: usize) -> Result<Self, &'static str> {
		let world = World::read(data)?;
		if !(256..=2560).contains(&width) || !(160..=1600).contains(&height) {
			return Err("屏幕尺寸超出支持范围");
		}
		let state = State::new(&world);
		let paint = Painter::new(&world, width, height);
		Ok(Self {
			world,
			state,
			paint,
			time: 0.,
			actions: std::collections::VecDeque::new(),
		})
	}
	pub fn key(&mut self, k: u8) {
		if k > 8 {
			return;
		}
		if k <= 3 && self.state.progress < 1. {
			if self.actions.len() < 3 {
				self.actions.push_back(k)
			};
			return;
		}
		self.actions.clear();
		self.state.action(&self.world, k);
	}
	pub fn frame(&mut self, dt: f32) {
		self.time += dt.clamp(0., 0.1);
		if self.state.progress >= 1. {
			if let Some(k) = self.actions.pop_front() {
				self.state.action(&self.world, k)
			}
		}
		self.state.progress = (self.state.progress + dt.clamp(0., 0.1) * 4.5).min(1.);
		self.paint.draw(&self.world, &self.state, self.time)
	}
	pub fn finished(&self) -> bool {
		self.state.progress >= 1. && self.state.won(&self.world)
	}
	pub fn status(&self) -> u32 {
		let mask = self.state.mask.count_ones();
		(self.state.history.len().min(65535) as u32)
			| (mask << 16)
			| ((self.state.feedback as u32) << 20)
			| ((self.state.turn as u32) << 24)
			| ((self.finished() as u32) << 28)
	}
}
