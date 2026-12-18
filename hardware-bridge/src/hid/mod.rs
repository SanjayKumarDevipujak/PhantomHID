pub mod serial;
pub mod sim;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HidMode {
    Simulation,
    Serial,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HidActionRequest {
    pub action: String,
    pub x: Option<u16>,
    pub y: Option<u16>,
    pub button: Option<String>,
    pub key: Option<String>,
    pub text: Option<String>,
    #[serde(default = "default_true")]
    pub verify_reaction: bool,
    #[serde(default = "default_settle_ms")]
    pub settle_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HidKeyRequest {
    pub key: Option<String>,
    pub text: Option<String>,
    #[serde(default = "default_true")]
    pub verify_reaction: bool,
    #[serde(default = "default_settle_ms")]
    pub settle_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HidMouseRequest {
    pub x: u16,
    pub y: u16,
    #[serde(default = "default_click")]
    pub action: String,
    #[serde(default = "default_left")]
    pub button: String,
    #[serde(default = "default_true")]
    pub verify_reaction: bool,
    #[serde(default = "default_settle_ms")]
    pub settle_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HidActionResponse {
    pub executed: bool,
    pub hid_mode: HidMode,
    pub action: String,
    pub mapped_hid_xy: Option<[u16; 2]>,
    pub verify_reaction: bool,
    pub frame_diff_score: f64,
    pub screen_reacted: bool,
    pub signal_status: crate::capture::SignalStatus,
}

fn default_true() -> bool {
    true
}

fn default_settle_ms() -> u64 {
    250
}

fn default_click() -> String {
    "click".to_string()
}

fn default_left() -> String {
    "left".to_string()
}

/// Maps normalized 0..1000 coordinates to 0..32767 USB Absolute HID space,
/// accounting for calibrated active-video letterbox/pillarbox bounds.
pub fn map_to_usb_abs(x: u16, y: u16) -> [u16; 2] {
    map_to_usb_abs_calibrated(x, y, crate::vision_checks::CalibrationBounds::default())
}

pub fn map_to_usb_abs_calibrated(
    x: u16,
    y: u16,
    bounds: crate::vision_checks::CalibrationBounds,
) -> [u16; 2] {
    let span_x = bounds.right.saturating_sub(bounds.left).max(1) as u32;
    let span_y = bounds.bottom.saturating_sub(bounds.top).max(1) as u32;
    let cx = bounds.left as u32 + ((x.min(1000) as u32 * span_x) / 1000);
    let cy = bounds.top as u32 + ((y.min(1000) as u32 * span_y) / 1000);
    let hx = ((cx.min(1000) * 32767) / 1000) as u16;
    let hy = ((cy.min(1000) * 32767) / 1000) as u16;
    [hx, hy]
}
