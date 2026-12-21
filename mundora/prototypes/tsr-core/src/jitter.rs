pub const JITTER_PERIOD: u64 = 32;

fn radical_inverse(mut index: u64, base: u64) -> f32 {
    let mut value = 0.0;
    let mut place = 1.0;
    while index != 0 {
        place /= base as f32;
        value += (index % base) as f32 * place;
        index /= base;
    }
    value
}

/// Zero-based frame number. Skip the all-zero Halton point.
pub fn halton_2_3(frame: u64) -> [f32; 2] {
    let index = frame % JITTER_PERIOD + 1;
    [radical_inverse(index, 2), radical_inverse(index, 3)]
}

/// Offset from the center of an input pixel, positive right and down.
pub fn jitter_pixels(frame: u64) -> [f32; 2] {
    halton_2_3(frame).map(|x| x - 0.5)
}

/// Normalized sample offset. An empty render target has no valid UVs.
pub fn jitter_uv(frame: u64, [width, height]: [u32; 2]) -> Option<[f32; 2]> {
    if width == 0 || height == 0 {
        return None;
    }
    let [x, y] = jitter_pixels(frame);
    Some([x / width as f32, y / height as f32])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halton_starts_at_index_one() {
        assert_eq!(halton_2_3(0), [0.5, 1.0 / 3.0]);
        assert_eq!(halton_2_3(1), [0.25, 2.0 / 3.0]);
        assert_eq!(halton_2_3(2), [0.75, 1.0 / 9.0]);
    }

    #[test]
    fn cycles_through_32_distinct_subpixel_offsets() {
        for i in 0..32 {
            let point = jitter_pixels(i);
            assert!(point.iter().all(|x| (-0.5..0.5).contains(x)));
            assert!((0..i).all(|j| jitter_pixels(j) != point));
            assert_eq!(point, jitter_pixels(i + 32));
        }
        assert_eq!(jitter_pixels(u64::MAX), jitter_pixels(31));
    }

    #[test]
    fn uv_uses_each_render_dimension() {
        let [x, y] = jitter_uv(1, [100, 50]).unwrap();
        assert!((x + 0.25 / 100.0).abs() < 1e-7);
        assert!((y - 1.0 / 300.0).abs() < 1e-7);
        assert_eq!(jitter_uv(0, [0, 50]), None);
        assert_eq!(jitter_uv(0, [100, 0]), None);
    }
}
