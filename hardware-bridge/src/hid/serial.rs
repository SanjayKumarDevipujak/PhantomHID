use std::io::Write;
use std::time::Duration;

use serde::Serialize;
use serialport::SerialPortType;

use crate::hid::{map_to_usb_abs_calibrated, HidActionRequest};
use crate::vision_checks::CalibrationBounds;

#[derive(Debug, Clone, Serialize)]
pub struct SerialDeviceInfo {
    pub port_name: String,
    pub product: String,
    pub vid: Option<u16>,
    pub pid: Option<u16>,
}

/// Lists available USB serial ports (ESP32-S3, Raspberry Pi Pico, CP210x, CH340, FTDI).
pub fn list_serial_ports() -> Vec<SerialDeviceInfo> {
    let Ok(ports) = serialport::available_ports() else {
        return Vec::new();
    };
    ports
        .into_iter()
        .map(|p| match p.port_type {
            SerialPortType::UsbPort(info) => SerialDeviceInfo {
                port_name: p.port_name,
                product: info.product.unwrap_or_else(|| "USB Serial".to_string()),
                vid: Some(info.vid),
                pid: Some(info.pid),
            },
            _ => SerialDeviceInfo {
                port_name: p.port_name,
                product: "Serial Port".to_string(),
                vid: None,
                pid: None,
            },
        })
        .collect()
}

/// Auto-detects the most likely ESP32-S3 / Raspberry Pi Pico HID bridge port.
pub fn auto_select_serial_port() -> Option<String> {
    let ports = serialport::available_ports().ok()?;
    if ports.is_empty() {
        return None;
    }

    // Known VIDs: Espressif (0x303A), Raspberry Pi (0x2E8A), Silicon Labs CP210x (0x10C4), CH340 (0x1A86), FTDI (0x0403)
    let preferred_vids = [0x303A_u16, 0x2E8A, 0x10C4, 0x1A86, 0x0403];
    for p in &ports {
        if let SerialPortType::UsbPort(info) = &p.port_type {
            if preferred_vids.contains(&info.vid) {
                return Some(p.port_name.clone());
            }
        }
    }

    ports
        .into_iter()
        .find(|p| matches!(p.port_type, SerialPortType::UsbPort(_)))
        .map(|p| p.port_name)
}

/// Formats and transmits an HID command over 115200-baud serial to the ESP32-S3 / Pico firmware.
/// Protocol:
///   M,<hx>,<hy>,<ACTION>,<BUTTON>\n
///   K,<KEY_NAME>\n
///   T,<TEXT>\n
pub fn send_serial_hid_blocking(
    port_override: Option<String>,
    req: &HidActionRequest,
    calibration: CalibrationBounds,
) -> Result<String, String> {
    let port_name = port_override
        .or_else(auto_select_serial_port)
        .ok_or_else(|| "No ESP32-S3 / Pico USB serial port detected".to_string())?;

    let mut port = serialport::new(&port_name, 115_200)
        .timeout(Duration::from_millis(500))
        .open()
        .map_err(|e| format!("Failed to open serial port {port_name}: {e}"))?;

    let line = format_protocol_line(req, calibration)?;
    port.write_all(line.as_bytes())
        .map_err(|e| format!("Serial write failed on {port_name}: {e}"))?;
    port.flush().ok();

    Ok(port_name)
}

fn format_protocol_line(req: &HidActionRequest, calibration: CalibrationBounds) -> Result<String, String> {
    let action = req.action.to_lowercase();
    match action.as_str() {
        "click" | "double_click" | "right_click" | "move" => {
            let x = req.x.unwrap_or(500);
            let y = req.y.unwrap_or(500);
            let [hx, hy] = map_to_usb_abs_calibrated(x, y, calibration);
            let act_tag = match action.as_str() {
                "double_click" => "DBLCLICK",
                "right_click" => "RCLICK",
                "move" => "MOVE",
                _ => "CLICK",
            };
            let btn = req.button.as_deref().unwrap_or("left").to_uppercase();
            Ok(format!("M,{hx},{hy},{act_tag},{btn}\n"))
        }
        "key_press" | "hotkey" => {
            let key = req
                .key
                .as_deref()
                .ok_or_else(|| "Missing key for key_press/hotkey".to_string())?;
            Ok(format!("K,{}\n", key.trim().to_uppercase()))
        }
        "type" => {
            let text = req
                .text
                .as_deref()
                .ok_or_else(|| "Missing text for type".to_string())?;
            let sanitized = text.replace(['\r', '\n'], " ");
            Ok(format!("T,{sanitized}\n"))
        }
        _ => Err(format!("Unsupported HID action: {action}")),
    }
}
