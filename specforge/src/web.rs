#![allow(dead_code)]
mod geometry;
mod island;
mod raster;
mod session;
mod world;
use session::Game;
use std::cell::RefCell;
thread_local! {
 static DATA:RefCell<Vec<u8>>=const{RefCell::new(Vec::new())};
 static GAME:RefCell<Option<Game>>=const{RefCell::new(None)};
}
#[no_mangle]
pub extern "C" fn reserve(n: usize) -> *mut u8 {
	if n > world::MAX {
		return std::ptr::null_mut();
	}
	DATA.with_borrow_mut(|v| {
		v.resize(n, 0);
		v.as_mut_ptr()
	})
}
#[no_mangle]
pub extern "C" fn init(w: usize, h: usize) -> u32 {
	DATA.with_borrow_mut(|v| {
		let g = Game::new(v, w, h);
		v.clear();
		match g {
			Ok(game) => {
				GAME.with_borrow_mut(|x| *x = Some(game));
				1
			}
			Err(_) => 0,
		}
	})
}
#[no_mangle]
pub extern "C" fn action(k: u8) {
	GAME.with_borrow_mut(|g| {
		if let Some(g) = g {
			g.key(k)
		}
	})
}
#[no_mangle]
pub extern "C" fn draw(dt: f32) -> *const u32 {
	GAME.with_borrow_mut(|g| {
		if let Some(g) = g {
			g.frame(dt);
			g.paint.pixels.as_ptr()
		} else {
			std::ptr::null()
		}
	})
}
#[no_mangle]
pub extern "C" fn status() -> u32 {
	GAME.with_borrow(|g| g.as_ref().map_or(0, Game::status))
}
