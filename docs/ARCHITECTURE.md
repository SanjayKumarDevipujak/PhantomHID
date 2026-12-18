# PhantomHID Architecture

## 1. System Overview
PhantomHID is an **Out-of-Band Hardware AI & Diagnostic Agent** built with a hybrid architecture:
- **Hardware Layer (`hardware-bridge/` — Rust, `localhost:9001`)**: Handles live HDMI-to-USB UVC frame capture (or Mock Image fallback), USB HID Keyboard & Absolute Mouse `(x, y)` injection over Serial to an ESP32-S3 / Raspberry Pi Pico (or Simulation Mode fallback), low-level signal & frame-differencing checks, and exposes a local HTTP/WebSocket API.
- **AI Brain & Web Dashboard (`ai-brain/` — Python FastAPI, `localhost:8000`)**: Connects to the Rust hardware bridge, runs the autonomous Vision-Action reasoning loop via **Multi-Provider BYOK** (`litellm`: Gemini, Claude, OpenAI, or local offline Ollama), executes Hardware vs. Software diagnostic probes, enforces strict human-in-the-loop safety guardrails, and serves the Obsidian & Industrial Amber KVM engineering console (`static/index.html`).
- **MCP Interface (`ai-brain/mcp_server.py`)**: Exposes the Rust hardware bridge directly as a **Model Context Protocol (MCP)** server (`FastMCP`) so external AI clients (Claude Desktop, Cursor, Antigravity) can capture target screens, inject BIOS/OS keystrokes and clicks, and run hardware health diagnostics directly.

---

## 2. Folder Tree
```text
PhantomHID/
├── README.md                # Quickstart & MCP client setup (mcp_config.json)
├── docs/
│   ├── ARCHITECTURE.md      # System architecture, folder tree, and API contracts
│   ├── PROGRESS.md          # Phased implementation checklist
│   ├── BUGS.md              # Compiler/runtime issue log
│   ├── AI_INSTRUCTIONS.md   # Rules for AI assistants working on this repo
│   └── PHASE1_DESIGN.md     # Detailed design spec for Phase 1 (Mock/Simulation MVP)
│
├── hardware-bridge/         # Rust daemon (localhost:9001)
│   ├── Cargo.toml
│   └── src/
│       ├── main.rs          # Axum HTTP/WS server & bootstrap
│       ├── state.rs         # Shared AppState (mode, mock screen state, UVC/Serial handles)
│       ├── api.rs           # REST & WebSocket route handlers
│       ├── capture/
│       │   ├── mod.rs       # VideoCapture trait & SignalStatus enum
│       │   ├── mock.rs      # Mock frame generator (BIOS/OS/HMI/NoSignal/Frozen)
│       │   └── uvc.rs       # [Phase 2] Real HDMI-to-USB UVC auto-detect & capture
│       ├── hid/
│       │   ├── mod.rs       # HidController trait & HidCommand types
│       │   ├── sim.rs       # Simulation HID handler (updates mock state & logs)
│       │   └── serial.rs    # [Phase 2] ESP32-S3 / Pico serial auto-detect & protocol
│       └── vision_checks.rs # Signal detection (No Signal vs. black) & frame-diffing
│
├── ai-brain/                # Python FastAPI service, BYOK agent & MCP server
│   ├── requirements.txt
│   ├── .env.example         # Optional default provider/key & BRIDGE_URL
│   ├── mcp_server.py        # FastMCP server for Claude Desktop / Cursor / Antigravity
│   ├── core/
│   │   ├── __init__.py
│   │   ├── agent.py         # Multi-provider BYOK Vision-Action engine (litellm)
│   │   ├── safety.py        # Safety Guardrail (requires_confirmation + keyword rules)
│   │   └── diagnostics.py   # Hardware vs. Software diagnostic probe logic
│   ├── app/
│   │   ├── __init__.py
│   │   ├── main.py          # FastAPI entry point, static mount, API routes
│   │   ├── config.py        # Settings & environment configuration
│   │   ├── bridge_client.py # Async HTTP client for hardware-bridge (:9001)
│   │   └── loop.py          # Autonomous Vision-Action loop & state machine
│   └── static/
│       └── index.html       # Single-file Obsidian & Amber KVM console (Tailwind CDN + Vanilla JS)
│
└── firmware/                # [Phase 2] Microcontroller USB HID firmware
    └── esp32s3_pico_hid/    # Serial-to-USB-HID bridge firmware
```

---

## 3. Data Flow (`:8000` / `mcp_server.py` <-> `:9001`)

```text
+-------------------+       HTTP / WebSocket       +-----------------------+
|   Web Dashboard   | <--------------------------> |   ai-brain (FastAPI)  |
|  (Browser UI)     |        localhost:8000        |  core/agent (litellm) |
+-------------------+                              +-----------+-----------+
                                                               |
+-------------------+         MCP (stdio)                      |
| Claude / Cursor / | <---> [ mcp_server.py ] -----------------+
|   Antigravity     |                                          |
+-------------------+                         HTTP / WebSocket | localhost:9001
                                                               v
                                                   +-----------+-----------+
                                                   | hardware-bridge (Rust)|
                                                   |    localhost:9001     |
                                                   +-----+-----------+-----+
                                                         |           |
                                          UVC / Mock     |           | Serial / Sim
                                                         v           v
                                                  [HDMI Capture] [ESP32-S3 / Pico]
                                                         ^           |
                                                         |  Video    | USB HID
                                                         +---[Target PC / HMI]
```

---

## 4. JSON API Contracts

### A. Hardware Bridge (`hardware-bridge` on `http://127.0.0.1:9001`)

#### `GET /health`
Returns service status, active capture/HID modes, detected hardware devices, and target signal state.
```json
{
  "status": "ok",
  "capture_mode": "mock",
  "hid_mode": "simulation",
  "signal_status": "active",
  "resolution": [1280, 720],
  "mock_scenario": "bios_menu",
  "uvc_device": null,
  "serial_port": null
}
```

#### `GET /hardware/devices`
Auto-scans and returns available UVC HDMI capture devices and USB Serial ports (ESP32-S3 / Pico).

#### `GET /frame`
Returns the latest captured frame as JSON with base64-encoded JPEG and signal diagnostics.
```json
{
  "timestamp_ms": 1734527200123,
  "width": 1280,
  "height": 720,
  "signal_status": "active",
  "mean_luma": 42.5,
  "luma_variance": 1180.2,
  "image_base64": "/9j/4AAQSkZJRg..."
}
```

#### `GET /frame/raw`
Returns raw `image/jpeg` bytes (`Content-Type: image/jpeg`) for low-overhead dashboard streaming.

#### `WS /ws/frames`
Streams binary JPEG frames to WebSocket subscribers.

#### `POST /hid/action`
Unified HID action endpoint with optional post-action frame-differencing.
```json
{
  "action": "click",
  "x": 640,
  "y": 360,
  "button": "left",
  "key": null,
  "text": null,
  "verify_reaction": true,
  "settle_ms": 350
}
```

#### `POST /hid/key`
Convenience endpoint (used by `mcp_server.py` and quick-inject buttons) for keystrokes or text strings.
```json
{
  "key": "F2",
  "text": null,
  "verify_reaction": true,
  "settle_ms": 300
}
```

#### `POST /hid/mouse`
Convenience endpoint (used by `mcp_server.py` and viewport clicks) for absolute mouse clicks/moves (`0..1000` normalized).
```json
{
  "x": 500,
  "y": 500,
  "action": "click",
  "button": "left",
  "verify_reaction": true,
  "settle_ms": 300
}
```

#### `POST /diagnostics/probe`
Runs a hardware vs. software diagnostic probe on the Rust bridge (checks `signal_status`, injects out-of-band HID mouse + optional keyboard probe, and measures `frame_diff_score`).
```json
{
  "probe_x": 500,
  "probe_y": 500,
  "include_keyboard_probe": true
}
```

#### `POST /config/mode`
Switches capture/HID modes or mock simulation scenario at runtime (`bios_menu`, `os_desktop`, `hmi_alive`, `hmi_frozen_os`, `no_signal`, `black_screen`).

#### `POST /config/calibration`
Auto-detects (`{"auto_detect": true}`) or sets active-video letterbox/pillarbox bounds (`left`, `top`, `right`, `bottom` in `0..1000`) for calibrated USB Absolute HID mapping.

---

### B. AI Brain & Web Dashboard (`ai-brain` on `http://127.0.0.1:8000`)

#### `GET /api/status`
Returns agent state, bridge health, active goal, pending confirmation, fault matrix states, and execution log.

#### `POST /api/goal/start`
Starts the Vision-Action reasoning loop. Accepts optional BYOK overrides (`provider`, `model`, `api_key`, `base_url`) per run.

#### `POST /api/goal/stop` / `POST /api/goal/pause`
Halts or pauses the active reasoning loop (Emergency Stop calls `/api/goal/stop`).

#### `POST /api/safety/decision`
Operator response (`{"approved": true|false}`) when `agent_state == "awaiting_confirmation"`.

#### `POST /api/model/test`
Tests connectivity to the selected BYOK provider (`gemini`, `anthropic`, `openai`, `ollama`) with the provided model/API key/base URL.

#### `POST /api/diagnostics/run`
Triggers `POST /diagnostics/probe` on `hardware-bridge` and updates the Fault Isolation Matrix.

#### `GET /api/diagnostics/export`
Downloads a timestamped diagnostic incident report (`?format=markdown` or `json`) with the Fault Isolation verdict, logs, and target screen snapshot.

#### `POST /api/hardware/mode`
Forwards mode/scenario changes to `hardware-bridge` (`POST /config/mode`).

#### `POST /api/hardware/hid`
Forwards manual quick-inject keystrokes or viewport clicks to `hardware-bridge`.

---

### C. MCP Server (`ai-brain/mcp_server.py`)
Exposes 4 `FastMCP` tools over stdio talking directly to `http://localhost:9001`:
- `capture_target_screen()` -> returns MCP `Image` (`jpeg`)
- `press_hid_key(key: str | None, text: str | None)` -> `POST /hid/key`
- `click_hid_coordinate(x: int, y: int, button: str = "left")` -> `POST /hid/mouse`
- `diagnose_hardware_health(probe_x: int = 500, probe_y: int = 500)` -> `POST /diagnostics/probe`
