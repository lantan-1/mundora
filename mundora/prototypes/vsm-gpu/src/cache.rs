use crate::{Aabb, Page, ShadowMap, DIRTY, PAGES_PER_MAP, PAGE_SIZE, SLOT_MASK, VALID};
use std::collections::HashSet;

#[derive(Debug, PartialEq, Eq)]
pub struct Render {
    pub page: Page,
    pub slot: u32,
    pub evicted: Option<Page>,
}

#[derive(Default, Debug)]
pub struct Demand {
    pub to_render: Vec<Render>,
    pub reusable: Vec<Page>,
    pub failed: Vec<Page>,
}

struct Slot {
    owner: Page,
    last_used: u64,
    pinned: bool,
}

pub struct Cache {
    table: Vec<u32>,
    slots: Vec<Slot>,
    capacity: u32,
    columns: u32,
    clock: u64,
}

impl Cache {
    pub fn new(maps: u32, capacity: u32, columns: u32) -> Self {
        assert!((1..=u32::MAX / PAGES_PER_MAP).contains(&maps));
        assert!((1..=SLOT_MASK + 1).contains(&capacity));
        assert!((1..=capacity).contains(&columns));
        assert!(columns.max(capacity.div_ceil(columns)) <= u32::MAX / PAGE_SIZE);
        Self {
            table: vec![0; (maps * PAGES_PER_MAP) as usize],
            slots: Vec::new(),
            capacity,
            columns,
            clock: 0,
        }
    }

    pub fn table(&self) -> &[u32] {
        &self.table
    }

    pub fn atlas_size(&self) -> [u32; 2] {
        [self.columns * PAGE_SIZE, self.capacity.div_ceil(self.columns) * PAGE_SIZE]
    }

    pub fn origin(&self, slot: u32) -> [u32; 2] {
        assert!(slot < self.capacity);
        [slot % self.columns * PAGE_SIZE, slot / self.columns * PAGE_SIZE]
    }

    pub fn begin_frame(&mut self) {
        for slot in &mut self.slots {
            slot.pinned = false;
        }
    }

    /// Demand order sets recency. Protect the whole working set before eviction.
    pub fn process(&mut self, pages: impl IntoIterator<Item = Page>) -> Demand {
        let mut seen = HashSet::new();
        let pages: Vec<_> = pages.into_iter().filter(|p| {
            assert!(p.index() < self.table.len());
            seen.insert(*p)
        }).collect();
        for page in &pages {
            let entry = self.table[page.index()];
            if entry & VALID != 0 {
                self.slots[(entry & SLOT_MASK) as usize].pinned = true;
            }
        }

        let mut demand = Demand::default();
        for page in pages {
            self.clock += 1;
            let index = page.index();
            let entry = self.table[index];
            if entry & VALID != 0 {
                let slot = entry & SLOT_MASK;
                self.slots[slot as usize].last_used = self.clock;
                if entry & DIRTY != 0 {
                    demand.to_render.push(Render { page, slot, evicted: None });
                } else {
                    demand.reusable.push(page);
                }
                continue;
            }

            let new = Slot { owner: page, last_used: self.clock, pinned: true };
            let (slot, evicted) = if self.slots.len() < self.capacity as usize {
                self.slots.push(new);
                (self.slots.len() as u32 - 1, None)
            } else {
                let Some((id, victim)) = self.slots.iter_mut().enumerate()
                    .filter(|(_, s)| !s.pinned)
                    .min_by_key(|(_, s)| s.last_used) else {
                    demand.failed.push(page);
                    continue;
                };
                let old = victim.owner;
                self.table[old.index()] = 0;
                *victim = new;
                (id as u32, Some(old))
            };
            self.table[index] = VALID | DIRTY | slot;
            demand.to_render.push(Render { page, slot, evicted });
        }
        demand
    }

    /// Confirm a synchronous render before the next invalidation or frame.
    pub fn mark_rendered(&mut self, job: &Render) {
        let entry = &mut self.table[job.page.index()];
        assert_eq!(*entry, VALID | DIRTY | job.slot);
        *entry &= !DIRTY;
    }

    /// Invalidate only resident pages in the projected bounds. Returns newly dirty count.
    pub fn invalidate(&mut self, map: u32, projection: &ShadowMap, bounds: Aabb) -> usize {
        assert!((map as usize) < self.table.len() / PAGES_PER_MAP as usize);
        let Some(([x0, y0], [x1, y1])) = projection.page_bounds(bounds) else {
            return 0;
        };
        let mut count = 0;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let entry = &mut self.table[Page { map, x, y }.index()];
                if *entry & (VALID | DIRTY) == VALID {
                    *entry |= DIRTY;
                    count += 1;
                }
            }
        }
        count
    }

    /// Old and new footprints both matter. Do not dirty the empty space between them.
    pub fn moved(&mut self, maps: &[ShadowMap], old: Aabb, new: Aabb) -> usize {
        assert_eq!(maps.len(), self.table.len() / PAGES_PER_MAP as usize);
        if old == new {
            return 0;
        }
        let mut total = 0;
        for (i, map) in maps.iter().enumerate() {
            total += self.invalidate(i as u32, map, old);
            total += self.invalidate(i as u32, map, new);
        }
        total
    }
}
