use image::{imageops::FilterType, DynamicImage, RgbImage};

use crate::capture::{MockScenario, SignalStatus};

pub const REACTION_DIFF_THRESHOLD: f64 = 0.008;

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct CalibrationBounds {
    pub left: u16,
    pub top: u16,
    pub right: u16,
    pub bottom: u16,
}

impl Default for CalibrationBounds {
    fn default() -> Self {
        Self {
            left: 0,
            top: 0,
            right: 1000,
            bottom: 1000,
        }
    }
}

/// Detects active video bounds (0..1000) by trimming black letterbox/pillarbox borders.
pub fn detect_letterbox_bounds(img: &RgbImage) -> CalibrationBounds {
    let w = 160u32;
    let h = 90u32;
    let gray = DynamicImage::ImageRgb8(img.clone())
        .resize_exact(w, h, FilterType::Nearest)
        .to_luma8();

    let threshold = 8u8;
    let mut min_x = w;
    let mut max_x = 0u32;
    let mut min_y = h;
    let mut max_y = 0u32;

    for y in 0..h {
        for x in 0..w {
            if gray.get_pixel(x, y)[0] > threshold {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }

    if min_x >= max_x || min_y >= max_y {
        return CalibrationBounds::default();
    }

    let left = ((min_x * 1000) / w) as u16;
    let right = (((max_x + 1) * 1000) / w).min(1000) as u16;
    let top = ((min_y * 1000) / h) as u16;
    let bottom = (((max_y + 1) * 1000) / h).min(1000) as u16;

    if right.saturating_sub(left) < 100 || bottom.saturating_sub(top) < 100 {
        return CalibrationBounds::default();
    }

    CalibrationBounds {
        left,
        top,
        right,
        bottom,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SignalMetrics {
    pub signal_status: SignalStatus,
    pub mean_luma: f64,
    pub luma_variance: f64,
}

/// Computes luma statistics on a downsampled 160x90 grayscale buffer and classifies signal health.
pub fn analyze_signal(img: &RgbImage, scenario: Option<MockScenario>) -> SignalMetrics {
    if matches!(scenario, Some(MockScenario::NoSignal)) {
        let (mean_luma, luma_variance) = luma_stats(img);
        return SignalMetrics {
            signal_status: SignalStatus::NoSignal,
            mean_luma,
            luma_variance,
        };
    }

    let (mean_luma, luma_variance) = luma_stats(img);
    let signal_status = if mean_luma < 4.0 && luma_variance < 2.0 {
        SignalStatus::BlackScreen
    } else {
        SignalStatus::Active
    };

    SignalMetrics {
        signal_status,
        mean_luma,
        luma_variance,
    }
}

/// Computes normalized Mean Absolute Difference (0.0..1.0) between two RGB frames.
pub fn compute_frame_diff(before: &RgbImage, after: &RgbImage) -> f64 {
    let g1 = DynamicImage::ImageRgb8(before.clone())
        .resize_exact(160, 90, FilterType::Nearest)
        .to_luma8();
    let g2 = DynamicImage::ImageRgb8(after.clone())
        .resize_exact(160, 90, FilterType::Nearest)
        .to_luma8();

    let mut total_abs_diff: u64 = 0;
    let pixels = (160 * 90) as f64;
    for (p1, p2) in g1.as_raw().iter().zip(g2.as_raw().iter()) {
        total_abs_diff += (*p1 as i32 - *p2 as i32).unsigned_abs() as u64;
    }
    (total_abs_diff as f64) / (pixels * 255.0)
}

fn luma_stats(img: &RgbImage) -> (f64, f64) {
    let gray = DynamicImage::ImageRgb8(img.clone())
        .resize_exact(160, 90, FilterType::Nearest)
        .to_luma8();
    let raw = gray.as_raw();
    let n = raw.len() as f64;
    if n == 0.0 {
        return (0.0, 0.0);
    }

    let sum: f64 = raw.iter().map(|&v| v as f64).sum();
    let mean = sum / n;
    let var: f64 = raw
        .iter()
        .map(|&v| {
            let d = (v as f64) - mean;
            d * d
        })
        .sum::<f64>()
        / n;
    (mean, var)
}
