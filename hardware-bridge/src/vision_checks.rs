use image::{imageops::FilterType, DynamicImage, RgbImage};

use crate::capture::{MockScenario, SignalStatus};

pub const REACTION_DIFF_THRESHOLD: f64 = 0.008;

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
