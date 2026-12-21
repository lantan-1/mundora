use crate::{reprojection::visible, Reprojection};

/// Linear RGB in a common exposure space. Values may exceed 1.
pub type Rgb = [f32; 3];

/// Clamp each channel to the range of the nine row-major current samples.
pub fn clamp_history(history: Rgb, neighborhood: &[Rgb; 9]) -> Rgb {
    let mut low = neighborhood[0];
    let mut high = low;
    for color in &neighborhood[1..] {
        for i in 0..3 {
            low[i] = low[i].min(color[i]);
            high[i] = high[i].max(color[i]);
        }
    }
    std::array::from_fn(|i| history[i].clamp(low[i], high[i]))
}

fn luminance([r, g, b]: Rgb) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// One texel of persistent state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct History {
    pub color: Rgb,
    pub depth: f32,
    /// Consecutive accepted frames including this one. Zero means invalid.
    pub samples: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resolved {
    /// Display color and state to save for the next frame.
    pub next: History,
    /// Actual fraction of clamped history used, zero on rejection.
    pub history_weight: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct BlendSettings {
    /// Cap in [0, 1), keeping room for new samples.
    pub max_history_weight: f32,
    /// Positive motion in output pixels/frame that halves the weight.
    pub half_motion_px: f32,
    /// Maximum absolute mismatch in previous-frame device depth.
    pub depth_threshold: f32,
    /// Maximum absolute mismatch in linear Rec. 709 luminance.
    pub luma_threshold: f32,
}

impl Default for BlendSettings {
    fn default() -> Self {
        Self {
            max_history_weight: 0.95,
            half_motion_px: 4.0,
            depth_threshold: 0.01,
            luma_threshold: 0.2,
        }
    }
}

impl BlendSettings {
    fn valid(&self) -> bool {
        (0.0..1.0).contains(&self.max_history_weight)
            && self.half_motion_px.is_finite()
            && self.half_motion_px > 0.0
            && self.depth_threshold >= 0.0
            && self.luma_threshold >= 0.0
    }

    /// Test the raw history before clipping, which could hide a lighting change.
    pub fn history_weight(
        &self,
        current: Rgb,
        hit: Reprojection,
        history: History,
        output_size: [u32; 2],
    ) -> f32 {
        let motion = hit.motion_pixels(output_size);
        if !self.valid()
            || history.samples == 0
            || output_size.contains(&0)
            || !visible(hit.uv, hit.depth)
            || !motion.is_finite()
            || !(0.0..=1.0).contains(&history.depth)
            || !history.color.into_iter().all(f32::is_finite)
            || (history.depth - hit.depth).abs() > self.depth_threshold
            || (luminance(history.color) - luminance(current)).abs() > self.luma_threshold
        {
            return 0.0;
        }

        let n = history.samples as f32;
        let stationary = (n / (n + 1.0)).min(self.max_history_weight);
        stationary / (1.0 + motion / self.half_motion_px)
    }

    /// Resolve one pixel. Supply finite current samples with the center at index 4.
    /// Pass None on a miss, camera cut or first frame.
    pub fn resolve_pixel(
        &self,
        neighborhood: &[Rgb; 9],
        current_depth: f32,
        previous: Option<(Reprojection, History)>,
        output_size: [u32; 2],
    ) -> Resolved {
        let current = neighborhood[4];
        let mut result = Resolved {
            next: History {
                color: current,
                depth: current_depth,
                samples: 1,
            },
            history_weight: 0.0,
        };
        if let Some((hit, history)) = previous {
            let w = self.history_weight(current, hit, history, output_size);
            if w > 0.0 {
                let clipped = clamp_history(history.color, neighborhood);
                result.next.color =
                    std::array::from_fn(|i| current[i] + w * (clipped[i] - current[i]));
                result.next.samples = history.samples.saturating_add(1);
                result.history_weight = w;
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [u32; 2] = [1024, 512];
    const STILL: Reprojection = Reprojection {
        uv: [0.5; 2],
        depth: 0.5,
        motion_uv: [0.0; 2],
    };
    const OLD: History = History {
        color: [0.375; 3],
        depth: 0.5,
        samples: 1,
    };

    #[test]
    fn aabb_includes_corners_and_preserves_hdr() {
        let mut patch = [[0.5; 3]; 9];
        patch[0] = [0.25, 0.75, 0.0];
        patch[8] = [1.0, 0.125, 2.0];
        assert_eq!(clamp_history([0.0, 0.25, 8.0], &patch), [0.25, 0.25, 2.0]);
    }

    #[test]
    fn resolve_clamps_before_interpolation() {
        let mut patch = [[0.5; 3]; 9];
        patch[8] = [0.4375; 3];
        let result = BlendSettings::default().resolve_pixel(&patch, 0.5, Some((STILL, OLD)), SIZE);
        assert_eq!(result.next.color, [0.46875; 3]);
        assert_eq!(result.history_weight, 0.5);
    }

    #[test]
    fn stationary_history_converges_and_keeps_updating() {
        let settings = BlendSettings::default();
        let mut patch = [[0.375; 3]; 9];
        patch[4] = [0.5; 3];
        let mut history = OLD;
        let mut last_weight = 0.0;
        for _ in 0..100 {
            let result = settings.resolve_pixel(&patch, 0.5, Some((STILL, history)), SIZE);
            assert!(result.history_weight >= last_weight);
            assert!(result.next.color[0] > history.color[0]);
            history = result.next;
            last_weight = result.history_weight;
        }
        assert_eq!(last_weight, 0.95);
        assert_eq!(history.samples, 101);
        assert!((history.color[0] - 0.5).abs() < 0.001);
    }

    #[test]
    fn motion_attenuates_weight_in_pixels() {
        let weight = |px: f32| {
            let hit = Reprojection {
                motion_uv: [0.0, px / 512.0],
                ..STILL
            };
            BlendSettings::default().history_weight(OLD.color, hit, OLD, SIZE)
        };
        assert_eq!(weight(4.0), weight(0.0) * 0.5);
        assert!(weight(-8.0) < weight(4.0));
    }

    #[test]
    fn compare_depth_in_previous_frame_and_save_current_depth() {
        let settings = BlendSettings::default();
        let patch = [[0.5; 3]; 9];
        let valid = settings.resolve_pixel(&patch, 0.25, Some((STILL, OLD)), SIZE);
        assert_eq!(valid.next.depth, 0.25);
        assert_eq!(valid.next.samples, 2);
        for depth in [0.25, 0.75] {
            let previous = Some((STILL, History { depth, ..OLD }));
            let rejected = settings.resolve_pixel(&patch, 0.25, previous, SIZE);
            assert_eq!(rejected, settings.resolve_pixel(&patch, 0.25, None, SIZE));
            assert_eq!(rejected.next.samples, 1);
            assert_eq!(rejected.history_weight, 0.0);
        }
    }

    #[test]
    fn lighting_change_rejects_before_clamping_in_both_directions() {
        let settings = BlendSettings::default();
        for value in [0.0, 1.0] {
            let history = History {
                color: [value; 3],
                ..OLD
            };
            let patch = [[0.5; 3]; 9];
            let result = settings.resolve_pixel(&patch, 0.5, Some((STILL, history)), SIZE);
            assert_eq!(result.history_weight, 0.0);
            assert_eq!(result.next.color, patch[4]);
            assert_eq!(result.next.samples, 1);
        }
    }

    #[test]
    fn rejects_invalid_external_reprojection() {
        let mut hit = STILL;
        let settings = BlendSettings::default();
        hit.uv[0] = 1.1;
        assert_eq!(settings.history_weight(OLD.color, hit, OLD, SIZE), 0.0);
        hit = STILL;
        hit.depth = f32::NAN;
        assert_eq!(settings.history_weight(OLD.color, hit, OLD, SIZE), 0.0);
        hit = STILL;
        hit.motion_uv[1] = f32::NAN;
        assert_eq!(settings.history_weight(OLD.color, hit, OLD, SIZE), 0.0);
    }

    #[test]
    fn luminance_rejection_is_more_sensitive_to_green_than_blue() {
        let settings = BlendSettings::default();
        let green = [0.375, 0.875, 0.375];
        let blue = [0.375, 0.375, 0.875];
        assert_eq!(settings.history_weight(green, STILL, OLD, SIZE), 0.0);
        assert_eq!(settings.history_weight(blue, STILL, OLD, SIZE), 0.5);
    }

    #[test]
    fn invalid_history_cannot_contaminate_output() {
        let settings = BlendSettings::default();
        let patch = [[0.5; 3]; 9];
        for history in [
            History { samples: 0, ..OLD },
            History {
                color: [f32::NAN; 3],
                ..OLD
            },
            History {
                depth: f32::NAN,
                ..OLD
            },
        ] {
            let result = settings.resolve_pixel(&patch, 0.5, Some((STILL, history)), SIZE);
            assert_eq!(result, settings.resolve_pixel(&patch, 0.5, None, SIZE));
        }
    }
}
