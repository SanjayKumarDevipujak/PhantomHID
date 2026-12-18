use std::sync::Arc;
use tokio::sync::RwLock;

use crate::capture::{CaptureMode, MockScenario};
use crate::hid::HidMode;

#[derive(Debug, Clone)]
pub struct MockScreenState {
    pub scenario: MockScenario,
    pub cursor_x: u16, // 0..1000 normalized
    pub cursor_y: u16, // 0..1000 normalized
    pub bios_tab: usize,
    pub bios_row: usize,
    pub bios_modal_open: bool,
    pub os_dialog_open: bool,
    pub os_format_confirm: bool,
    pub hmi_pump_on: bool,
    pub hmi_valve_open: bool,
    pub hmi_alarm_active: bool,
    pub typed_buffer: String,
    pub last_event: String,
    pub interaction_count: u64,
}

impl Default for MockScreenState {
    fn default() -> Self {
        Self {
            scenario: MockScenario::BiosMenu,
            cursor_x: 500,
            cursor_y: 500,
            bios_tab: 1, // Boot tab
            bios_row: 0,
            bios_modal_open: false,
            os_dialog_open: false,
            os_format_confirm: false,
            hmi_pump_on: true,
            hmi_valve_open: false,
            hmi_alarm_active: true,
            typed_buffer: String::new(),
            last_event: "INIT".to_string(),
            interaction_count: 0,
        }
    }
}

#[derive(Clone)]
pub struct AppState {
    pub inner: Arc<RwLock<BridgeState>>,
}

pub struct BridgeState {
    pub capture_mode: CaptureMode,
    pub hid_mode: HidMode,
    pub mock: MockScreenState,
    pub uvc_device_name: Option<String>,
    pub serial_port_name: Option<String>,
    pub calibration: crate::vision_checks::CalibrationBounds,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(RwLock::new(BridgeState {
                capture_mode: CaptureMode::Mock,
                hid_mode: HidMode::Simulation,
                mock: MockScreenState::default(),
                uvc_device_name: None,
                serial_port_name: None,
                calibration: crate::vision_checks::CalibrationBounds::default(),
            })),
        }
    }
}
