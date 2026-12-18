use image::RgbImage;
use nokhwa::pixel_format::RgbFormat;
use nokhwa::utils::{ApiBackend, CameraIndex, RequestedFormat, RequestedFormatType};
use nokhwa::Camera;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct UvcDeviceInfo {
    pub index: String,
    pub name: String,
    pub description: String,
}

/// Scans available UVC capture devices, prioritizing HDMI / USB capture cards.
pub fn list_uvc_devices() -> Vec<UvcDeviceInfo> {
    let Ok(cams) = nokhwa::query(ApiBackend::Auto) else {
        return Vec::new();
    };
    cams.into_iter()
        .map(|c| UvcDeviceInfo {
            index: format!("{:?}", c.index()),
            name: c.human_name(),
            description: c.description().to_string(),
        })
        .collect()
}

/// Picks the best matching HDMI-to-USB capture device index, or returns None if no cameras exist.
pub fn auto_select_uvc_index() -> Option<(CameraIndex, String)> {
    let cams = nokhwa::query(ApiBackend::Auto).ok()?;
    if cams.is_empty() {
        return None;
    }

    let keywords = ["hdmi", "capture", "macrosilicon", "ms2109", "ms2130", "usb video", "uvc"];
    for cam in &cams {
        let lower = cam.human_name().to_lowercase();
        if keywords.iter().any(|kw| lower.contains(kw)) {
            return Some((cam.index().clone(), cam.human_name()));
        }
    }

    let first = &cams[0];
    Some((first.index().clone(), first.human_name()))
}

/// Captures a single RGB frame from the auto-detected UVC device.
/// Runs synchronously (call inside `tokio::task::spawn_blocking`).
pub fn capture_uvc_frame_blocking() -> Result<(RgbImage, String), String> {
    let (idx, name) = auto_select_uvc_index()
        .ok_or_else(|| "No UVC HDMI capture device detected".to_string())?;

    let requested = RequestedFormat::new::<RgbFormat>(RequestedFormatType::AbsoluteHighestFrameRate);
    let mut camera = Camera::new(idx, requested).map_err(|e| format!("Camera open error: {e}"))?;
    camera
        .open_stream()
        .map_err(|e| format!("Camera stream error: {e}"))?;

    let frame = camera.frame().map_err(|e| format!("Frame read error: {e}"))?;
    let decoded = frame
        .decode_image::<RgbFormat>()
        .map_err(|e| format!("Frame decode error: {e}"))?;

    let (w, h) = decoded.dimensions();
    let raw = decoded.into_raw();
    let rgb = RgbImage::from_raw(w, h, raw)
        .ok_or_else(|| "Failed to convert decoded UVC buffer to RgbImage".to_string())?;

    Ok((rgb, name))
}
