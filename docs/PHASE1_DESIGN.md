# Phase 1 Design: Mock / Simulation MVP

## 1. Objective
Deliver a fully working end-to-end **PhantomHID** system on a single development machine with **zero physical hardware** attached. Every component—Rust `hardware-bridge` (`:9001`), Python `ai-brain` (`:8000`), Gemini Vision reasoning loop, Safety Guardrail, Hardware vs. Software Diagnostic Probe, and the dark-mode Web Dashboard—will run against realistic mock video frames and simulated USB HID injection.

---

## 2. `hardware-bridge/` (Rust, `localhost:9001`)

### 2.1 Dependencies (`Cargo.toml`)
- `axum` (with `ws` feature) — HTTP & WebSocket server
- `tokio` (with `full` feature) — async runtime
- `serde`, `serde_json` — JSON serialization matching `ARCHITECTURE.md`
- `image` — pure-Rust RGB/JPEG encoding, drawing primitives, and grayscale frame-diffing (avoids native C/OpenCV build friction in Phase 1)
- `base64` — JPEG-to-base64 encoding for `GET /frame`
- `tower-http` (`cors`, `trace`) — local CORS & request logging
- `tracing`, `tracing-subscriber` — structured logs

### 2.2 Mock Video Generator (`capture/mock.rs`)
Generates `1280x720` JPEG frames on demand based on `MockScreenState` in `AppState`:

| Scenario (`mock_scenario`) | Visual Content | Reacts to HID? | Purpose |
| :--- | :--- | :--- | :--- |
| `bios_menu` | Dark blue/gray UEFI-style setup screen with selectable tabs (`Main`, `Boot`, `Security`, `Exit`), highlighted row, and a `Save & Exit` confirmation prompt | Yes (keys `UP`/`DOWN`/`ENTER`/`ESC` or clicks move highlight & open dialogs) | Tests Vision-Action navigation + Safety Guardrail (`Save & Exit` / `Reset`) |
| `os_desktop` | Simulated OS desktop with terminal/installer window, clickable buttons (`Install`, `Format Disk`, `Cancel`), and cursor reticle | Yes | Tests `(x, y)` click accuracy & destructive-action confirmation |
| `hmi_alive` | Industrial HMI panel (`Pump 1: ON`, `Valve A: OPEN`, `RESET ALARM` button) | Yes | Tests normal HMI interaction |
| `hmi_frozen_os` | Identical HMI panel visual, **but** `sim.rs` does not mutate UI state on HID input | **No** (`frame_diff_score ~ 0.0`) | Tests Diagnostic Mode detecting an **OS/software freeze** |
| `no_signal` | Classic SMPTE-style color bars + `"NO SIGNAL"` banner | No | Tests `signal_status == "no_signal"` detection |
| `black_screen` | Solid near-black frame (`luma ~ 0`, `variance ~ 0`) | No | Tests `signal_status == "black_screen"` detection |

### 2.3 Simulation HID (`hid/sim.rs`)
- Maps normalized `0..1000` `(x, y)` coordinates to:
  - USB Absolute HID space: `hid_x = (x * 32767) / 1000`, `hid_y = (y * 32767) / 1000`
  - Mock canvas pixel space: `px_x = (x * 1280) / 1000`, `px_y = (y * 720) / 1000`
- Logs every HID command with timestamp and mapped coordinates.
- Updates `MockScreenState` (cursor position, active menu selection, typed text buffer, modal state) unless `mock_scenario` is `hmi_frozen_os`, `no_signal`, or `black_screen`.

### 2.4 Signal & Frame-Diff Checks (`vision_checks.rs`)
- **Signal Classification:**
  1. Compute `mean_luma` and `luma_variance` on a downsampled `160x90` grayscale buffer.
  2. If `mock_scenario == "no_signal"` (or in Phase 2, matches a static no-signal template / OSD banner): `SignalStatus::NoSignal`.
  3. Else if `mean_luma < 4.0 && luma_variance < 2.0`: `SignalStatus::BlackScreen`.
  4. Else: `SignalStatus::Active`.
- **Frame Differencing (`compute_diff(before, after)`):**
  1. Downsample both frames to `160x90` grayscale.
  2. Compute normalized Mean Absolute Difference: `diff = sum(|p1 - p2|) / (N * 255.0)` in `[0.0, 1.0]`.
  3. `screen_reacted = diff >= 0.012` (tunable threshold; filters out minor JPEG compression noise while catching cursor movement, highlights, or dialog popups).

---

## 3. `ai-brain/` (Python FastAPI, `localhost:8000`)

### 3.1 Dependencies (`requirements.txt`)
- `fastapi`, `uvicorn[standard]`
- `httpx` — async client for `hardware-bridge` (`:9001`)
- `google-genai` — official Gemini API SDK for Vision + structured JSON output
- `pydantic`, `pydantic-settings`, `python-dotenv`

### 3.2 Agent State Machine (`agent/loop.py`)
```text
IDLE ──(POST /api/goal/start)──> RUNNING
  ^                                 │
  │                    [requires_confirmation == true]
  │                                 v
  │                      AWAITING_CONFIRMATION
  │                        │               │
  │             (Approve)  │               │ (Reject / Stop)
  │                        v               v
  │                     RUNNING         STOPPED
  │
  └──(goal_achieved / max_steps / error / POST /api/goal/stop)
```
- Each loop iteration:
  1. Fetch frame + signal status from `hardware-bridge` (`GET /frame`).
  2. If `signal_status != "active"`, record observation and either wait/retry or report fault.
  3. Call `gemini_vision.decide_next_action(frame_bytes, goal, history)`.
  4. Pass the proposed action through `safety.evaluate_action(proposed, screen_context)`.
  5. If `requires_confirmation` is `True`, set `agent_state = "awaiting_confirmation"`, store `pending_action`, and wait on an `asyncio.Event` for `/api/safety/decision`.
  6. Otherwise (or after approval), call `POST /hid/action` on `hardware-bridge`, record `frame_diff_score` and `screen_reacted` in step history, and repeat.

### 3.3 Gemini Vision Contract (`agent/gemini_vision.py`)
Uses `google-genai` with `response_mime_type="application/json"` and a Pydantic response schema:
```python
class VisionActionPlan(BaseModel):
    observation: str          # What is currently visible on the target screen
    reasoning: str            # Why this next action moves toward the goal
    goal_achieved: bool       # True if the goal is already complete
    action: Literal["click", "double_click", "right_click", "move", "type", "key_press", "hotkey", "wait", "none"]
    x: Optional[int] = None   # 0..1000 normalized X
    y: Optional[int] = None   # 0..1000 normalized Y
    text: Optional[str] = None
    key: Optional[str] = None
    requires_confirmation: bool
    confirmation_reason: Optional[str] = None
```
- Fallback: If `GEMINI_API_KEY` is not set, log a clear configuration error when starting a goal (while keeping manual HID, live preview, and Diagnostic Probe fully functional).

### 3.4 Safety Guardrail (`agent/safety.py`)
Two-layer enforcement so destructive actions cannot slip through:
1. **Model Flag:** Honors `plan.requires_confirmation == True`.
2. **Deterministic Rules:** Forces `requires_confirmation = True` if any of the following match `plan.observation`, `plan.reasoning`, `plan.text`, or `plan.key`:
   - Destructive disk/OS keywords: `format`, `wipe`, `delete partition`, `fdisk`, `mkfs`, `rm -rf`, `erase`, `factory reset`
   - Firmware/power actions: `save & exit`, `bios`, `flash`, `shutdown`, `reboot`, `reset alarm`
   - Risky hotkeys: `CTRL+ALT+DEL`, `ALT+F4`

### 3.5 Hardware vs. Software Diagnostic Probe (`agent/diagnostics.py`)
Executes a deterministic out-of-band probe sequence against `hardware-bridge`:
1. Check `GET /frame` for `signal_status`:
   - `"no_signal"` -> verdict: `no_video_signal`
   - `"black_screen"` -> verdict: `black_screen_no_output`
2. Send `POST /hid/action` with a harmless mouse `click` (or `move`) at `(probe_x, probe_y)` with `verify_reaction: true`.
3. Optionally send a harmless keyboard probe (`key_press: "TAB"` or `"ESC"`) with `verify_reaction: true`.
4. Verdict matrix:
   - `mouse_probe_reacted == True` -> **`hardware_input_fault`** (*"OS/UI responded to virtual USB HID injection; if physical touchscreen/mouse is unresponsive, the hardware digitizer/input device is faulty."*)
   - `mouse_probe_reacted == False and keyboard_probe_reacted == True` -> **`pointer_or_focus_blocked`** (*"Keyboard HID produced UI reaction while pointer click did not; OS is alive."*)
   - `mouse_probe_reacted == False and keyboard_probe_reacted == False` -> **`os_frozen`** (*"Target screen has active video signal but did not react to out-of-band USB mouse or keyboard injection; OS or application is frozen."*)

---

## 4. Web Dashboard (`ai-brain/static/index.html`)
High-density, zero-scroll, pro-grade hardware telemetry and KVM engineering console using **Tailwind CSS (CDN)** and **dependency-free Vanilla JS** (instant load, zero build step).

### 4.1 Visual System (Anti-Slop Rules)
- **Strict Constraints:** No purple/blue gradients, no glassmorphism/blur cards, `border-radius` strictly `2px`–`4px`, no decorative illustrations, no marketing fluff.
- **Palette (Obsidian & Industrial Amber):**
  - Background: `#09090B` (deep matte black), Surface panels: `#111114`, Borders: `1px solid #27272A`.
  - Primary Accent: Signal Amber (`#F59E0B`) for active states and primary actions.
  - Semantic Status Colors: Emerald (`#10B981`) for LIVE/HEALTHY, Crimson (`#EF4444`) for FAULT/NO SIGNAL/ESTOP, Cyan (`#06B6D4`) for HID/SERIAL traffic.
- **Typography:** `Inter` for UI labels; `JetBrains Mono` for coordinates, keystrokes, resolution metrics, timestamps, and AI reasoning logs.

### 4.2 Single-Screen Zero-Scroll Cockpit Layout
1. **Top Telemetry Bar (`48px` height):**
   - Left: `PhantomHID // OOB-CONSOLE` wordmark + live connection pills (`RUST BRIDGE: :9001`, `HDMI SIGNAL: 1280x720@60` / live resolution, `HID TARGET: CONNECTED/SIM`) + Mock Scenario selector (`bios_menu`, `os_desktop`, `hmi_alive`, `hmi_frozen_os`, `no_signal`, `black_screen`).
   - Right: Segmented mode toggle (`[ SIMULATION ]` vs `[ LIVE HARDWARE ]`) and high-contrast red `[ EMERGENCY STOP ]` button.
2. **Main Split Grid (`70% Left / 30% Right`):**
   - **Left Panel — Live Target Viewport:**
     - Edge-to-edge 16:9 dark monitor frame with subtle corner crosshair ticks and live coordinate readout overlay (`CURSOR: X=0000, Y=0000`).
     - Bottom Video Action Strip: Quick-inject physical key buttons (`[ESC]`, `[F2]`, `[F10]`, `[F12]`, `[DEL]`, `[CTRL+ALT+DEL]`, `[ENTER]`) + `[ RUN TOUCH/HID PROBE ]` button.
   - **Right Panel — Agent Control & Diagnostic Stream:**
     - **Top (Goal Execution):** Compact terminal-style command input (`> Enter BIOS/OS objective...`) with `[ EXECUTE ]` and `[ PAUSE ]` buttons.
     - **Middle (Fault Isolation Matrix):** Compact 3-row status table:
       1. `VIDEO_SYNC` (`Signal Present` / `Black Frame` / `No Signal`)
       2. `OS_HEARTBEAT` (`Frame Delta Active` / `Frozen`)
       3. `INPUT_DIGITIZER` (`HID Probe Verified` / `Unverified`)
     - **Bottom (Live Execution Log):** Scrollable monospace terminal stream showing timestamped `[VISION]`, `[THOUGHT]`, and `[HID_TX]` events.
3. **Safety Interlock Modal (Hidden until triggered):**
   - High-contrast industrial warning dialog (amber/black striped top border) that blocks execution when `requires_confirmation: true`, displaying the exact pending destructive keystroke/action and `[ ABORT ]` vs `[ AUTHORIZE ACTION ]` buttons.

---

## 5. Phase 1 Acceptance Criteria
1. `cargo run` in `hardware-bridge/` starts on `localhost:9001` with `GET /health` returning `status: "ok"` in `mock` + `simulation` mode.
2. `uvicorn app.main:app --port 8000` in `ai-brain/` serves the Web Dashboard at `http://127.0.0.1:8000` and streams live mock frames.
3. Switching mock scenario to `hmi_alive` vs. `hmi_frozen_os` and clicking **Run Diagnostic Probe** accurately returns `hardware_input_fault` vs. `os_frozen`.
4. Triggering a destructive action in the Vision-Action loop pauses at `awaiting_confirmation` and only executes after clicking **Approve** (or aborts cleanly on **Reject**).
