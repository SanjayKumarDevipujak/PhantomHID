use std::sync::{mpsc, OnceLock};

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

enum UvcCmd {
    Grab(mpsc::Sender<Result<(RgbImage, String), String>>),
    Release,
}

static UVC_TX: OnceLock<mpsc::Sender<UvcCmd>> = OnceLock::new();

fn get_uvc_worker() -> &'static mpsc::Sender<UvcCmd> {
    UVC_TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<UvcCmd>();
        std::thread::spawn(move || {
            let mut active: Option<(Camera, String)> = None;
            while let Ok(cmd) = rx.recv() {
                match cmd {
                    UvcCmd::Release => {
                        active = None;
                    }
                    UvcCmd::Grab(reply_tx) => {
                        if active.is_none() {
                            match open_best_camera() {
                                Ok(cam) => active = Some(cam),
                                Err(err) => {
                                    let _ = reply_tx.send(Err(err));
                                    continue;
                                }
                            }
                        }

                        if let Some((cam, name)) = active.as_mut() {
                            match read_one_frame(cam) {
                                Ok(rgb) => {
                                    let _ = reply_tx.send(Ok((rgb, name.clone())));
                                }
                                Err(err) => {
                                    active = None;
                                    let _ = reply_tx.send(Err(err));
                                }
                            }
                        }
                    }
                }
            }
        });
        tx
    })
}

fn open_best_camera() -> Result<(Camera, String), String> {
    let (idx, name) = auto_select_uvc_index()
        .ok_or_else(|| "No UVC HDMI capture device detected".to_string())?;
    let requested =
        RequestedFormat::new::<RgbFormat>(RequestedFormatType::AbsoluteHighestFrameRate);
    let mut camera = Camera::new(idx, requested).map_err(|e| format!("Camera open error: {e}"))?;
    camera
        .open_stream()
        .map_err(|e| format!("Camera stream error: {e}"))?;
    Ok((camera, name))
}

fn read_one_frame(camera: &mut Camera) -> Result<RgbImage, String> {
    let frame = camera.frame().map_err(|e| format!("Frame read error: {e}"))?;
    let decoded = frame
        .decode_image::<RgbFormat>()
        .map_err(|e| format!("Frame decode error: {e}"))?;
    let (w, h) = decoded.dimensions();
    let raw = decoded.into_raw();
    RgbImage::from_raw(w, h, raw)
        .ok_or_else(|| "Failed to convert decoded UVC buffer to RgbImage".to_string())
}

/// Releases the held UVC camera handle (e.g., when switching back to Mock mode).
pub fn release_uvc_camera() {
    if let Some(tx) = UVC_TX.get() {
        let _ = tx.send(UvcCmd::Release);
    }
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

/// Captures a single RGB frame from the persistent UVC worker thread.
/// Runs synchronously (call inside `tokio::task::spawn_blocking`).
pub fn capture_uvc_frame_blocking() -> Result<(RgbImage, String), String> {
    let (reply_tx, reply_rx) = mpsc::channel();
    get_uvc_worker()
        .send(UvcCmd::Grab(reply_tx))
        .map_err(|_| "UVC worker channel closed".to_string())?;
    reply_rx
        .recv()
        .map_err(|_| "UVC worker reply dropped".to_string())?
}
