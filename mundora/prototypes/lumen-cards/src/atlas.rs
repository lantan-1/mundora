use crate::{CaptureError, Vec3};

/// A half-open rectangle on one square page. Width and height are in texels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub page: usize,
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

/// Next-fit shelf packing without rotation. Only the current shelf can grow.
#[derive(Debug)]
pub struct Shelf {
    side: usize,
    page: usize,
    x: usize,
    y: usize,
    height: usize,
}

impl Shelf {
    pub fn new(side: usize) -> Self {
        Self {
            side,
            page: 0,
            x: 0,
            y: 0,
            height: 0,
        }
    }

    pub fn allocate(&mut self, width: usize, height: usize) -> Result<Rect, CaptureError> {
        if width == 0 || height == 0 || width > self.side || height > self.side {
            return Err(CaptureError::InvalidRect);
        }
        if width > self.side - self.x {
            self.y += self.height;
            self.x = 0;
            self.height = 0;
        }
        if height > self.side - self.y {
            self.page += 1;
            self.x = 0;
            self.y = 0;
            self.height = 0;
        }
        let rect = Rect {
            page: self.page,
            x: self.x,
            y: self.y,
            width,
            height,
        };
        self.x += width;
        self.height = self.height.max(height);
        Ok(rect)
    }

    pub fn page_count(&self) -> usize {
        self.page + usize::from(self.x != 0)
    }
}

/// Linear RGB. Both lighting channels store outgoing diffuse radiosity (πL).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Texel {
    pub albedo: Vec3,
    pub direct: Vec3,
    pub indirect: Vec3,
}

pub(crate) struct Atlas {
    pub side: usize,
    pub pages: Vec<Vec<Texel>>,
}

impl Atlas {
    pub fn new(side: usize, count: usize) -> Result<Self, CaptureError> {
        let area = side.checked_mul(side).ok_or(CaptureError::InvalidSettings)?;
        let mut pages = Vec::new();
        for _ in 0..count {
            let mut page = Vec::new();
            page.try_reserve_exact(area).map_err(|_| CaptureError::InvalidSettings)?;
            page.resize(area, Texel::default());
            pages.push(page);
        }
        Ok(Self { side, pages })
    }

    pub fn texel(&self, rect: Rect, x: usize, y: usize) -> Texel {
        self.pages[rect.page][(rect.y + y) * self.side + rect.x + x]
    }

    pub fn texel_mut(&mut self, rect: Rect, x: usize, y: usize) -> &mut Texel {
        &mut self.pages[rect.page][(rect.y + y) * self.side + rect.x + x]
    }

    pub fn bilinear(&self, r: Rect, uv: [f32; 2], channel: fn(Texel) -> Vec3) -> Vec3 {
        // Clamp both taps in local space, including for one-texel dimensions.
        let taps = |t: f32, size: usize| {
            let s = (t * size as f32 - 0.5).clamp(0.0, (size - 1) as f32);
            let i = s as usize;
            (i, (i + 1).min(size - 1), s - i as f32)
        };
        let (x0, x1, tx) = taps(uv[0], r.width);
        let (y0, y1, ty) = taps(uv[1], r.height);
        let at = |x, y| channel(self.texel(r, x, y));
        let row = |y| at(x0, y) * (1.0 - tx) + at(x1, y) * tx;
        row(y0) * (1.0 - ty) + row(y1) * ty
    }
}
