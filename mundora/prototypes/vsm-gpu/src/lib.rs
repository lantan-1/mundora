#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

mod cache;
mod projection;

pub use cache::{Cache, Demand, Render};
pub use projection::{mark_pages, sample_shadow, Aabb, GBuffer, Mat4, ShadowMap};

pub const WGSL: &str = include_str!("vsm.wgsl");
pub const PAGE_SIZE: u32 = 128;
pub const GRID: u32 = 128;
pub const PAGES_PER_MAP: u32 = GRID * GRID;
pub const VALID: u32 = 1 << 31;
pub const DIRTY: u32 = 1 << 30;
pub const SLOT_MASK: u32 = DIRTY - 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Page {
    pub map: u32,
    pub x: u32,
    pub y: u32,
}

impl Page {
    pub fn index(self) -> usize {
        assert!(self.x < GRID && self.y < GRID && self.map < u32::MAX / PAGES_PER_MAP);
        (self.map * PAGES_PER_MAP + self.y * GRID + self.x) as usize
    }

    fn from_index(index: u32) -> Self {
        Self {
            map: index / PAGES_PER_MAP,
            x: index % GRID,
            y: index / GRID % GRID,
        }
    }
}

/// Decode the WGSL storage buffer, in map-major, then scanline order.
pub fn requested_pages(words: &[u32]) -> impl Iterator<Item = Page> + '_ {
    words.iter().enumerate().flat_map(|(word, &bits)| {
        let mut remaining = bits;
        std::iter::from_fn(move || {
            if remaining == 0 {
                return None;
            }
            let bit = remaining.trailing_zeros();
            remaining &= remaining - 1;
            Some(Page::from_index(word as u32 * 32 + bit))
        })
    })
}
