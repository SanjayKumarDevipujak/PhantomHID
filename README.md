<div align="center">

# `PhantomHID`

**Out-of-Band Hardware AI & Diagnostic Agent**  
*Zero-install BIOS, OS recovery, and industrial HMI control over physical HDMI + USB HID.*

<p>
  <img src="https://img.shields.io/badge/Rust-hardware--bridge-F59E0B?style=for-the-badge&logo=rust&logoColor=white&labelColor=09090B" alt="Rust" />
  <img src="https://img.shields.io/badge/Python-ai--brain-06B6D4?style=for-the-badge&logo=python&logoColor=white&labelColor=09090B" alt="Python" />
  <img src="https://img.shields.io/badge/FastAPI-KVM%20Console-10B981?style=for-the-badge&logo=fastapi&logoColor=white&labelColor=09090B" alt="FastAPI" />
  <img src="https://img.shields.io/badge/MCP-FastMCP%20Server-E4E4E7?style=for-the-badge&logo=modelcontextprotocol&logoColor=white&labelColor=09090B" alt="MCP" />
</p>

<p>
  <img src="https://img.shields.io/badge/ESP32--S3-USB%20HID-EF4444?style=flat-square&logo=espressif&logoColor=white&labelColor=111114" alt="ESP32-S3" />
  <img src="https://img.shields.io/badge/Raspberry%20Pi%20Pico-RP2040-10B981?style=flat-square&logo=raspberrypi&logoColor=white&labelColor=111114" alt="Raspberry Pi Pico" />
  <img src="https://img.shields.io/badge/BYOK-Gemini%20%7C%20Claude%20%7C%20OpenAI%20%7C%20Ollama-F59E0B?style=flat-square&labelColor=111114" alt="BYOK" />
  <img src="https://img.shields.io/badge/PRs-Welcome-10B981?style=flat-square&labelColor=111114" alt="PRs Welcome" />
</p>

</div>

---

## Why PhantomHID?

Software-based computer-use agents fail the moment an OS crashes, cannot interact with BIOS/UEFI or bootloops, and are blocked on air-gapped or locked-down industrial HMIs. **PhantomHID** operates strictly at the physical **HDMI + USB HID** boundary—requiring **zero software** on the target machine.

| Capability | Software Agents | **PhantomHID** |
| :--- | :---: | :---: |
| Works when OS is frozen / crashed / in BIOS | No | **Yes (Out-of-Band)** |
| Zero software / agents installed on target | No | **Yes** |
| Isolates dead touchscreen vs. frozen OS | No | **Yes (`diagnose_hardware_health`)** |
| Air-gapped / offline AI support | Rare | **Yes (Local Ollama `qwen2.5-vl`)** |
| Human-in-the-loop destructive interlock | Optional | **Enforced (`requires_confirmation`)** |

---

## Architecture

```mermaid
flowchart LR
    T["Target PC / Industrial HMI<br/>(Zero Software Installed)"] -->|HDMI Video| UVC["HDMI-to-USB UVC<br/>(or Mock Generator)"]
    HID["ESP32-S3 / Pico<br/>(or Simulation HID)"] -->|USB Keyboard + Mouse| T
    UVC --> RB["hardware-bridge<br/>(Rust / Axum :9001)"]
    RB <-->|Serial 115200| HID
    RB <-->|HTTP / WS + Frame-Diff| AB["ai-brain<br/>(FastAPI + LiteLLM :8000)"]
    RB <-->|HTTP| MCP["mcp_server.py<br/>(MCP Server)"]
    AB <--> UI["Obsidian & Amber<br/>KVM Web Console"]
    MCP <--> EXT["Claude Desktop / Cursor / Antigravity"]
```

### Core Capabilities
- **Rust Hardware Bridge (`hardware-bridge/`, `:9001`):** Auto-detects HDMI-to-USB UVC capture cards (`nokhwa`) and ESP32-S3 / Raspberry Pi Pico serial ports (`serialport`), runs signal-loss vs. black-screen detection, and computes post-action frame-differencing (`frame_diff_score`). Includes full **Mock & Simulation Mode** so you can develop without hardware.
- **Multi-Provider BYOK AI Brain (`ai-brain/`, `:8000`):** Powered by `litellm` supporting:
  - ![Gemini](https://img.shields.io/badge/Google%20Gemini-gemini--2.5--flash-4285F4?style=flat-square&logo=googlegemini&logoColor=white)
  - ![Claude](https://img.shields.io/badge/Anthropic-claude--sonnet--4-D97706?style=flat-square&logo=anthropic&logoColor=white)
  - ![OpenAI](https://img.shields.io/badge/OpenAI-gpt--4o--mini-10A37F?style=flat-square&logo=openai&logoColor=white)
  - ![Ollama](https://img.shields.io/badge/Ollama%20(Offline)-qwen2.5--vl-FFFFFF?style=flat-square&logo=ollama&logoColor=black)
- **Hardware vs. Software Fault Isolation:** Injects out-of-band USB mouse/keyboard probes and measures pixel delta to prove whether an unresponsive HMI is a **physical digitizer failure** or a **frozen OS**.
- **Safety Interlock Guardrail:** Two-layer confirmation (`requires_confirmation` + deterministic keyword/hotkey rules) pauses execution before formatting drives, saving BIOS changes, or resetting alarms.

---

## Quickstart (Simulation Mode — Zero Hardware Required)

### 1. Start the Rust Hardware Bridge (`:9001`)
```bash
cd hardware-bridge
cargo run
```

### 2. Start the Python AI Brain & KVM Console (`:8000`)
```bash
cd ai-brain
pip install -r requirements.txt
uvicorn app.main:app --host 127.0.0.1 --port 8000
```

Open **`http://127.0.0.1:8000`** in your browser:
- Switch between **`BIOS_MENU`**, **`OS_DESKTOP`**, **`HMI_ALIVE`**, **`HMI_FROZEN_OS`**, **`NO_SIGNAL`**, and **`BLACK_SCREEN`**.
- Click **`[ MODEL & API KEY ]`** to configure Gemini, Claude, OpenAI, or local Ollama.
- Click **`[ RUN TOUCH/HID PROBE ]`** to test live Hardware vs. Software fault isolation.

---

## MCP Integration (Claude Desktop / Cursor / Antigravity)

Expose your target machine's HDMI screen and USB HID directly to any MCP-compatible AI client. Ensure `hardware-bridge` is running on `:9001`, then add this to your `mcp_config.json`:

```json
{
  "mcpServers": {
    "phantomhid": {
      "command": "python",
      "args": ["D:/PhantomHID/ai-brain/mcp_server.py"],
      "env": {
        "PHANTOMHID_BRIDGE_URL": "http://127.0.0.1:9001"
      }
    }
  }
}
```

| MCP Tool | Description |
| :--- | :--- |
| `capture_target_screen` | Returns the current HDMI / mock frame as an MCP JPEG `Image`. |
| `press_hid_key` | Sends BIOS/OS keystrokes (`F2`, `F10`, `F12`, `ESC`, `CTRL+ALT+DEL`) or text. |
| `click_hid_coordinate` | Sends an absolute USB mouse click at normalized `(x, y)` in `0..1000`. |
| `diagnose_hardware_health` | Runs an out-of-band HID + frame-delta probe to isolate hardware vs. OS faults. |

---

## Live Hardware Setup (~$15–$25 BOM, Off-the-Shelf)
No pre-flashed hardware is required—use any standard **HDMI-to-USB dongle** and an off-the-shelf **ESP32-S3** or **Raspberry Pi Pico**:

1. **Flash your microcontroller (once):** Follow the 2-minute **Arduino IDE / PlatformIO** guide in [`firmware/esp32s3_pico_hid/README.md`](firmware/esp32s3_pico_hid/README.md).
2. **Plug in the HDMI Capture Card:** Target HDMI Out → HDMI-to-USB UVC dongle → PhantomHID Host Laptop.
3. **Plug in the Microcontroller:** PhantomHID Host Laptop (UART/COM) → ESP32-S3 (`USB-OTG`) or Pico → Target PC / HMI USB port.
4. **Go Live:** Click **`[ LIVE HARDWARE ]`** in the top telemetry bar—`hardware-bridge` auto-detects both devices.

---

## Contributing

Contributions are welcome across Rust, Python, Embedded Firmware, and Industrial OT integrations!

1. Read the project context docs before opening a PR:
   - [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) — Folder structure, data flow, and JSON API contracts
   - [`docs/PROGRESS.md`](docs/PROGRESS.md) — Phased roadmap (`[ ]` items are open for PRs!)
   - [`docs/BUGS.md`](docs/BUGS.md) — Known issues and resolved fixes
   - [`docs/AI_INSTRUCTIONS.md`](docs/AI_INSTRUCTIONS.md) — Repo invariants (API stability & safety guardrail)
2. **High-Impact Areas Looking for Contributors:**
   - **Letterbox & Aspect-Ratio Calibration** for non-16:9 BIOS/HMI resolutions (`hardware-bridge`)
   - **True TinyUSB Absolute Mouse Descriptor** for ESP32-S3 / RP2040 (`firmware/`)
   - **Phase 3 Diagnostic Report Export** (Markdown/JSON with before/after frame snapshots)
   - **Phase 4 Read-Only Industrial Telemetry** (Modbus / OPC-UA correlation)

---

## Safety Notice
PhantomHID injects real hardware keyboard and mouse events into physical machines. Never disable the `Safety Interlock` guardrail (`ai-brain/core/safety.py`) in production or unattended environments.
