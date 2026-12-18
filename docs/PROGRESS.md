# PhantomHID Progress Tracker

## Phase 1: Mock / Simulation MVP (BYOK + MCP + KVM Console)
- [x] Create anti-hallucination & context management docs (`ARCHITECTURE.md`, `PROGRESS.md`, `BUGS.md`, `AI_INSTRUCTIONS.md`)
- [x] Write Phase 1 detailed design document (`PHASE1_DESIGN.md`)
- [x] Scaffold `hardware-bridge/` (Rust) with `Cargo.toml` and `axum` server on `localhost:9001`
- [x] Implement `capture/mock.rs` (synthetic screens: BIOS menu, OS desktop, HMI alive, HMI frozen OS, no-signal, black screen)
- [x] Implement `hid/sim.rs` (simulation HID handler updating mock state + coordinate mapping `0..1000` -> `0..32767`)
- [x] Implement `vision_checks.rs` (signal detection & frame-differencing) + `/hid/key`, `/hid/mouse`, `/diagnostics/probe`
- [x] Scaffold `ai-brain/` (Python FastAPI) with `requirements.txt` (`litellm`, `mcp`, `fastapi`, `httpx`) on `localhost:8000`
- [x] Implement `core/agent.py` (Multi-Provider BYOK via `litellm`: Gemini, Claude, OpenAI, Offline Ollama)
- [x] Implement `core/safety.py` (`requires_confirmation` guardrail + deterministic keyword/action rules)
- [x] Implement `core/diagnostics.py` (Hardware vs. Software Diagnostic Probe)
- [x] Implement `mcp_server.py` (`FastMCP` server exposing `capture_target_screen`, `press_hid_key`, `click_hid_coordinate`, `diagnose_hardware_health`)
- [x] Build Obsidian & Industrial Amber KVM Console (`static/index.html`) with BYOK popover, `[ TEST CONNECTION ]`, Fault Isolation Matrix, quick-inject key strip, and Safety Interlock Modal
- [x] Add `README.md` with quickstart and `mcp_config.json` setup snippet
- [ ] End-to-end verification of Phase 1 (Rust build, Python/MCP checks, Mock/Simulation flow)

## Phase 2: Real HDMI Capture & Serial HID
- [x] Implement `capture/uvc.rs` (HDMI-to-USB UVC auto-detection & capture via `nokhwa`)
- [x] Implement `hid/serial.rs` (serial port auto-detection & protocol framing to ESP32-S3 / Raspberry Pi Pico)
- [x] Create `firmware/esp32s3_pico_hid/` USB composite Keyboard + True Absolute Mouse (`0..32767`) firmware (`phantomhid_firmware.ino`, `platformio.ini`, `README.md`)
- [x] Add screen aspect-ratio / letterbox calibration for accurate `(x, y)` mapping (`POST /config/calibration`)
- [ ] Verify real hardware capture + HID injection on a physical target machine

## Phase 3: Hardware vs. Software Diagnostic Probes (Advanced)
- [x] Multi-probe diagnostic suite (mouse click probe, keyboard hotkey probe, cursor/focus delta tracking)
- [x] Automated diagnostic report export (`GET /api/diagnostics/export` JSON/Markdown with snapshot)
- [ ] Watchdog / bootloop detection across consecutive frames

## Phase 4: Industrial IoT & OT Drivers
- [ ] Support common industrial HMI resolutions & touch-calibration profiles
- [ ] Optional Modbus/OPC-UA passive telemetry correlation (read-only out-of-band context)
- [ ] Role-based operator audit logging & replayable action timelines
