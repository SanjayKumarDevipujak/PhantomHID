use std::convert::Infallible;
use std::io::Cursor;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::{
    body::Body,
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    http::{header, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use image::{codecs::jpeg::JpegEncoder, RgbImage};
use serde::{Deserialize, Serialize};
use tokio::time::sleep;

use crate::capture::{
    mock::{render_mock_frame, MOCK_HEIGHT, MOCK_WIDTH},
    uvc::{
        auto_select_uvc_index, capture_uvc_frame_blocking, list_uvc_devices, release_uvc_camera,
        UvcDeviceInfo,
    },
    CaptureMode, MockScenario, SignalStatus,
};
use crate::hid::{
    map_to_usb_abs_calibrated,
    serial::{auto_select_serial_port, list_serial_ports, send_serial_hid_blocking, SerialDeviceInfo},
    sim::apply_simulated_hid,
    HidActionRequest, HidActionResponse, HidKeyRequest, HidMode, HidMouseRequest,
};
use crate::state::AppState;
use crate::vision_checks::{
    analyze_signal, compute_frame_diff, detect_letterbox_bounds, CalibrationBounds,
    REACTION_DIFF_THRESHOLD,
};

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/hardware/devices", get(get_hardware_devices))
        .route("/frame", get(get_frame))
        .route("/frame/raw", get(get_frame_raw))
        .route("/stream/mjpeg", get(stream_mjpeg))
        .route("/ws/frames", get(ws_frames))
        .route("/hid/action", post(post_hid_action))
        .route("/hid/key", post(post_hid_key))
        .route("/hid/mouse", post(post_hid_mouse))
        .route("/diagnostics/probe", post(post_diagnostics_probe))
        .route("/config/mode", post(post_config_mode))
        .route("/config/calibration", post(post_config_calibration))
        .with_state(state)
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    capture_mode: CaptureMode,
    hid_mode: HidMode,
    signal_status: SignalStatus,
    resolution: [u32; 2],
    mock_scenario: MockScenario,
    uvc_device: Option<String>,
    serial_port: Option<String>,
    calibration: CalibrationBounds,
}

async fn acquire_frame(state: &AppState) -> (RgbImage, SignalStatus, f64, f64, [u32; 2]) {
    let (capture_mode, mock_snapshot) = {
        let guard = state.inner.read().await;
        (guard.capture_mode, guard.mock.clone())
    };

    if capture_mode == CaptureMode::Uvc {
        let res = tokio::task::spawn_blocking(capture_uvc_frame_blocking).await;
        match res {
            Ok(Ok((img, dev_name))) => {
                let (w, h) = img.dimensions();
                let metrics = analyze_signal(&img, None);
                let mut guard = state.inner.write().await;
                guard.uvc_device_name = Some(dev_name);
                return (img, metrics.signal_status, metrics.mean_luma, metrics.luma_variance, [w, h]);
            }
            _ => {
                let mut fallback = mock_snapshot.clone();
                fallback.scenario = MockScenario::NoSignal;
                let img = render_mock_frame(&fallback);
                let metrics = analyze_signal(&img, Some(MockScenario::NoSignal));
                return (img, SignalStatus::NoSignal, metrics.mean_luma, metrics.luma_variance, [MOCK_WIDTH, MOCK_HEIGHT]);
            }
        }
    }

    let img = render_mock_frame(&mock_snapshot);
    let metrics = analyze_signal(&img, Some(mock_snapshot.scenario));
    (
        img,
        metrics.signal_status,
        metrics.mean_luma,
        metrics.luma_variance,
        [MOCK_WIDTH, MOCK_HEIGHT],
    )
}

async fn health(State(state): State<AppState>) -> Json<HealthResponse> {
    let (_, signal_status, _, _, resolution) = acquire_frame(&state).await;
    let guard = state.inner.read().await;
    let uvc_device = guard
        .uvc_device_name
        .clone()
        .or_else(|| auto_select_uvc_index().map(|(_, name)| name));
    let serial_port = guard
        .serial_port_name
        .clone()
        .or_else(auto_select_serial_port);

    Json(HealthResponse {
        status: "ok",
        capture_mode: guard.capture_mode,
        hid_mode: guard.hid_mode,
        signal_status,
        resolution,
        mock_scenario: guard.mock.scenario,
        uvc_device,
        serial_port,
        calibration: guard.calibration,
    })
}

#[derive(Serialize)]
struct HardwareDevicesResponse {
    uvc_devices: Vec<UvcDeviceInfo>,
    serial_ports: Vec<SerialDeviceInfo>,
    auto_uvc: Option<String>,
    auto_serial: Option<String>,
}

async fn get_hardware_devices() -> Json<HardwareDevicesResponse> {
    let (uvc_devices, serial_ports, auto_uvc, auto_serial) = tokio::task::spawn_blocking(|| {
        (
            list_uvc_devices(),
            list_serial_ports(),
            auto_select_uvc_index().map(|(_, n)| n),
            auto_select_serial_port(),
        )
    })
    .await
    .unwrap_or_default();

    Json(HardwareDevicesResponse {
        uvc_devices,
        serial_ports,
        auto_uvc,
        auto_serial,
    })
}

#[derive(Serialize)]
struct FrameResponse {
    timestamp_ms: u128,
    width: u32,
    height: u32,
    signal_status: SignalStatus,
    mean_luma: f64,
    luma_variance: f64,
    image_base64: String,
}

async fn get_frame(State(state): State<AppState>) -> Result<Json<FrameResponse>, StatusCode> {
    let (img, signal_status, mean_luma, luma_variance, [width, height]) = acquire_frame(&state).await;
    let jpeg = encode_jpeg(&img).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(FrameResponse {
        timestamp_ms: now_ms(),
        width,
        height,
        signal_status,
        mean_luma,
        luma_variance,
        image_base64: B64.encode(jpeg),
    }))
}

async fn get_frame_raw(State(state): State<AppState>) -> Result<impl IntoResponse, StatusCode> {
    let (img, _, _, _, _) = acquire_frame(&state).await;
    let jpeg = encode_jpeg(&img).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(([(header::CONTENT_TYPE, "image/jpeg")], jpeg))
}

async fn stream_mjpeg(State(state): State<AppState>) -> impl IntoResponse {
    let (tx, rx) = tokio::sync::mpsc::channel::<Result<Vec<u8>, Infallible>>(2);
    tokio::spawn(async move {
        loop {
            let (img, _, _, _, _) = acquire_frame(&state).await;
            if let Ok(jpeg) = encode_jpeg_quality(&img, 75) {
                let mut part = format!(
                    "--frame\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n",
                    jpeg.len()
                )
                .into_bytes();
                part.extend_from_slice(&jpeg);
                part.extend_from_slice(b"\r\n");
                if tx.send(Ok(part)).await.is_err() {
                    break;
                }
            }
            sleep(Duration::from_millis(33)).await;
        }
    });

    let stream = futures_util::stream::unfold(rx, |mut rx| async move {
        rx.recv().await.map(|item| (item, rx))
    });
    (
        [(
            header::CONTENT_TYPE,
            "multipart/x-mixed-replace; boundary=frame",
        )],
        Body::from_stream(stream),
    )
}

async fn ws_frames(ws: WebSocketUpgrade, State(state): State<AppState>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_ws_frames(socket, state))
}

async fn handle_ws_frames(mut socket: WebSocket, state: AppState) {
    loop {
        let (img, _, _, _, _) = acquire_frame(&state).await;
        if let Ok(jpeg) = encode_jpeg(&img) {
            if socket.send(Message::Binary(jpeg)).await.is_err() {
                break;
            }
        }
        sleep(Duration::from_millis(200)).await;
    }
}

async fn execute_hid(state: &AppState, req: HidActionRequest) -> HidActionResponse {
    let (before, _, _, _, _) = acquire_frame(state).await;

    let (hid_mode, serial_override, calibration) = {
        let guard = state.inner.read().await;
        (guard.hid_mode, guard.serial_port_name.clone(), guard.calibration)
    };

    let mapped_xy = match (req.x, req.y) {
        (Some(x), Some(y)) => Some(map_to_usb_abs_calibrated(x, y, calibration)),
        _ => None,
    };

    let mut executed = true;
    if hid_mode == HidMode::Serial {
        let req_clone = req.clone();
        match tokio::task::spawn_blocking(move || send_serial_hid_blocking(serial_override, &req_clone, calibration)).await {
            Ok(Ok(used_port)) => {
                let mut guard = state.inner.write().await;
                guard.serial_port_name = Some(used_port);
            }
            Ok(Err(err)) => {
                tracing::warn!("Serial HID failed: {}", err);
                executed = false;
            }
            Err(err) => {
                tracing::warn!("Serial HID task panicked: {}", err);
                executed = false;
            }
        }
    } else {
        let mut guard = state.inner.write().await;
        apply_simulated_hid(&mut guard.mock, &req);
    }

    if req.verify_reaction && req.settle_ms > 0 {
        sleep(Duration::from_millis(req.settle_ms.min(2000))).await;
    }

    let (after, signal_status, _, _, _) = acquire_frame(state).await;
    let diff = if req.verify_reaction {
        compute_frame_diff(&before, &after)
    } else {
        0.0
    };

    HidActionResponse {
        executed,
        hid_mode,
        action: req.action,
        mapped_hid_xy: mapped_xy,
        verify_reaction: req.verify_reaction,
        frame_diff_score: (diff * 10000.0).round() / 10000.0,
        screen_reacted: req.verify_reaction && diff >= REACTION_DIFF_THRESHOLD,
        signal_status,
    }
}

async fn post_hid_action(
    State(state): State<AppState>,
    Json(req): Json<HidActionRequest>,
) -> Json<HidActionResponse> {
    Json(execute_hid(&state, req).await)
}

async fn post_hid_key(
    State(state): State<AppState>,
    Json(req): Json<HidKeyRequest>,
) -> Json<HidActionResponse> {
    let action = if req.text.is_some() && req.key.is_none() {
        "type".to_string()
    } else {
        "key_press".to_string()
    };
    let unified = HidActionRequest {
        action,
        x: None,
        y: None,
        button: None,
        key: req.key,
        text: req.text,
        verify_reaction: req.verify_reaction,
        settle_ms: req.settle_ms,
    };
    Json(execute_hid(&state, unified).await)
}

async fn post_hid_mouse(
    State(state): State<AppState>,
    Json(req): Json<HidMouseRequest>,
) -> Json<HidActionResponse> {
    let unified = HidActionRequest {
        action: req.action,
        x: Some(req.x),
        y: Some(req.y),
        button: Some(req.button),
        key: None,
        text: None,
        verify_reaction: req.verify_reaction,
        settle_ms: req.settle_ms,
    };
    Json(execute_hid(&state, unified).await)
}

#[derive(Deserialize)]
pub struct DiagnosticProbeRequest {
    #[serde(default = "default_probe_coord")]
    pub probe_x: u16,
    #[serde(default = "default_probe_coord")]
    pub probe_y: u16,
    #[serde(default = "default_true")]
    pub include_keyboard_probe: bool,
}

fn default_probe_coord() -> u16 {
    500
}
fn default_true() -> bool {
    true
}

#[derive(Serialize)]
pub struct DiagnosticProbeResponse {
    pub verdict: &'static str,
    pub summary: String,
    pub mouse_probe_reacted: bool,
    pub mouse_diff_score: f64,
    pub keyboard_probe_reacted: bool,
    pub keyboard_diff_score: f64,
    pub signal_status: SignalStatus,
}

async fn post_diagnostics_probe(
    State(state): State<AppState>,
    Json(req): Json<DiagnosticProbeRequest>,
) -> Json<DiagnosticProbeResponse> {
    let (_, initial_signal, _, _, _) = acquire_frame(&state).await;

    if initial_signal == SignalStatus::NoSignal {
        return Json(DiagnosticProbeResponse {
            verdict: "no_video_signal",
            summary: "No HDMI video signal detected from target machine.".to_string(),
            mouse_probe_reacted: false,
            mouse_diff_score: 0.0,
            keyboard_probe_reacted: false,
            keyboard_diff_score: 0.0,
            signal_status: initial_signal,
        });
    }

    if initial_signal == SignalStatus::BlackScreen {
        return Json(DiagnosticProbeResponse {
            verdict: "black_screen_no_output",
            summary: "HDMI link is active but target is outputting a black frame (luma ~ 0).".to_string(),
            mouse_probe_reacted: false,
            mouse_diff_score: 0.0,
            keyboard_probe_reacted: false,
            keyboard_diff_score: 0.0,
            signal_status: initial_signal,
        });
    }

    let mouse_res = execute_hid(
        &state,
        HidActionRequest {
            action: "click".to_string(),
            x: Some(req.probe_x),
            y: Some(req.probe_y),
            button: Some("left".to_string()),
            key: None,
            text: None,
            verify_reaction: true,
            settle_ms: 150,
        },
    )
    .await;

    let (kbd_reacted, kbd_diff) = if req.include_keyboard_probe {
        let kbd_res = execute_hid(
            &state,
            HidActionRequest {
                action: "key_press".to_string(),
                x: None,
                y: None,
                button: None,
                key: Some("TAB".to_string()),
                text: None,
                verify_reaction: true,
                settle_ms: 150,
            },
        )
        .await;
        (kbd_res.screen_reacted, kbd_res.frame_diff_score)
    } else {
        (false, 0.0)
    };

    let (verdict, summary) = if mouse_res.screen_reacted {
        (
            "hardware_input_fault",
            format!(
                "Target screen reacted to virtual USB HID click (diff={:.4}). OS is alive; physical touchscreen/digitizer is likely faulty.",
                mouse_res.frame_diff_score
            ),
        )
    } else if kbd_reacted {
        (
            "pointer_or_focus_blocked",
            format!(
                "Keyboard HID probe reacted (diff={:.4}) while pointer click did not. OS is alive.",
                kbd_diff
            ),
        )
    } else {
        (
            "os_frozen",
            "Active HDMI video signal detected, but target did not react to out-of-band USB mouse or keyboard injection. OS/HMI is frozen.".to_string(),
        )
    };

    Json(DiagnosticProbeResponse {
        verdict,
        summary,
        mouse_probe_reacted: mouse_res.screen_reacted,
        mouse_diff_score: mouse_res.frame_diff_score,
        keyboard_probe_reacted: kbd_reacted,
        keyboard_diff_score: kbd_diff,
        signal_status: mouse_res.signal_status,
    })
}

#[derive(Deserialize)]
struct ConfigModeRequest {
    capture_mode: Option<CaptureMode>,
    hid_mode: Option<HidMode>,
    mock_scenario: Option<MockScenario>,
}

#[derive(Serialize)]
struct ConfigModeResponse {
    status: &'static str,
    capture_mode: CaptureMode,
    hid_mode: HidMode,
    mock_scenario: MockScenario,
}

async fn post_config_mode(
    State(state): State<AppState>,
    Json(req): Json<ConfigModeRequest>,
) -> Json<ConfigModeResponse> {
    let mut guard = state.inner.write().await;
    if let Some(cm) = req.capture_mode {
        if cm == CaptureMode::Mock && guard.capture_mode == CaptureMode::Uvc {
            release_uvc_camera();
        }
        guard.capture_mode = cm;
    }
    if let Some(hm) = req.hid_mode {
        guard.hid_mode = hm;
    }
    if let Some(ms) = req.mock_scenario {
        guard.mock.scenario = ms;
    }
    Json(ConfigModeResponse {
        status: "updated",
        capture_mode: guard.capture_mode,
        hid_mode: guard.hid_mode,
        mock_scenario: guard.mock.scenario,
    })
}

#[derive(Deserialize)]
struct CalibrationRequest {
    #[serde(default)]
    auto_detect: bool,
    left: Option<u16>,
    top: Option<u16>,
    right: Option<u16>,
    bottom: Option<u16>,
}

async fn post_config_calibration(
    State(state): State<AppState>,
    Json(req): Json<CalibrationRequest>,
) -> Json<CalibrationBounds> {
    let bounds = if req.auto_detect {
        let (img, _, _, _, _) = acquire_frame(&state).await;
        detect_letterbox_bounds(&img)
    } else {
        let guard = state.inner.read().await;
        CalibrationBounds {
            left: req.left.unwrap_or(guard.calibration.left).min(999),
            top: req.top.unwrap_or(guard.calibration.top).min(999),
            right: req.right.unwrap_or(guard.calibration.right).min(1000),
            bottom: req.bottom.unwrap_or(guard.calibration.bottom).min(1000),
        }
    };

    let mut guard = state.inner.write().await;
    guard.calibration = bounds;
    Json(bounds)
}

fn encode_jpeg(img: &RgbImage) -> Result<Vec<u8>, image::ImageError> {
    encode_jpeg_quality(img, 85)
}

fn encode_jpeg_quality(img: &RgbImage, quality: u8) -> Result<Vec<u8>, image::ImageError> {
    let mut buf = Cursor::new(Vec::new());
    let mut encoder = JpegEncoder::new_with_quality(&mut buf, quality);
    encoder.encode_image(img)?;
    Ok(buf.into_inner())
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}
