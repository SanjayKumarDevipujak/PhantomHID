from pathlib import Path
from typing import Any, Optional

from fastapi import FastAPI, HTTPException, Response
from fastapi.middleware.cors import CORSMiddleware
from fastapi.responses import FileResponse
from fastapi.staticfiles import StaticFiles
from pydantic import BaseModel

from app.bridge_client import BridgeClient
from app.config import settings
from app.loop import AgentController
from core.agent import test_provider_connection
from core.diagnostics import run_hardware_diagnostic

BASE_DIR = Path(__file__).resolve().parent.parent
STATIC_DIR = BASE_DIR / "static"

app = FastAPI(title="PhantomHID AI Brain", version="0.1.0")
app.add_middleware(
    CORSMiddleware,
    allow_origins=["*"],
    allow_methods=["*"],
    allow_headers=["*"],
)

bridge = BridgeClient(settings.phantomhid_bridge_url)
controller = AgentController(bridge)

if STATIC_DIR.exists():
    app.mount("/static", StaticFiles(directory=str(STATIC_DIR)), name="static")


@app.get("/")
async def serve_index() -> FileResponse:
    return FileResponse(str(STATIC_DIR / "index.html"))


@app.get("/api/frame/raw")
async def proxy_frame_raw() -> Response:
    try:
        data = await bridge.get_frame_raw()
        return Response(content=data, media_type="image/jpeg")
    except Exception as exc:
        raise HTTPException(status_code=502, detail=f"Bridge unavailable: {exc}")


@app.get("/api/status")
async def get_status() -> dict[str, Any]:
    bridge_health: dict[str, Any] = {}
    bridge_connected = False
    try:
        bridge_health = await bridge.health()
        bridge_connected = True
    except Exception:
        bridge_connected = False

    return {
        "agent_state": controller.agent_state,
        "goal": controller.goal,
        "step_count": controller.step_count,
        "bridge_connected": bridge_connected,
        "capture_mode": bridge_health.get("capture_mode", "offline"),
        "hid_mode": bridge_health.get("hid_mode", "offline"),
        "signal_status": bridge_health.get("signal_status", "no_signal"),
        "resolution": bridge_health.get("resolution", [0, 0]),
        "mock_scenario": bridge_health.get("mock_scenario", "unknown"),
        "uvc_device": bridge_health.get("uvc_device"),
        "serial_port": bridge_health.get("serial_port"),
        "pending_action": controller.pending_action,
        "last_diagnostic": controller.last_diagnostic,
        "logs": controller.logs[-60:],
        "history": controller.history[-15:],
    }


class StartGoalRequest(BaseModel):
    goal: str
    max_steps: int = 15
    provider: str = "gemini"
    model: Optional[str] = None
    api_key: Optional[str] = None
    base_url: Optional[str] = None


@app.post("/api/goal/start")
async def start_goal(req: StartGoalRequest) -> dict[str, str]:
    await controller.start_goal(
        goal=req.goal,
        max_steps=req.max_steps,
        provider=req.provider,
        model=req.model,
        api_key=req.api_key,
        base_url=req.base_url,
    )
    return {"status": "started"}


@app.post("/api/goal/stop")
async def stop_goal() -> dict[str, str]:
    await controller.stop_goal()
    return {"status": "stopped"}


@app.post("/api/goal/pause")
async def pause_goal() -> dict[str, str]:
    new_state = controller.toggle_pause()
    return {"status": new_state}


class SafetyDecisionRequest(BaseModel):
    approved: bool
    reason: Optional[str] = None


@app.post("/api/safety/decision")
async def safety_decision(req: SafetyDecisionRequest) -> dict[str, Any]:
    controller.resolve_confirmation(req.approved, req.reason)
    return {"status": "resolved", "approved": req.approved}


class ModelTestRequest(BaseModel):
    provider: str
    model: Optional[str] = None
    api_key: Optional[str] = None
    base_url: Optional[str] = None


@app.post("/api/model/test")
async def model_test(req: ModelTestRequest) -> dict[str, Any]:
    try:
        return await test_provider_connection(
            provider=req.provider,
            model=req.model,
            api_key=req.api_key,
            base_url=req.base_url,
        )
    except Exception as exc:
        raise HTTPException(status_code=400, detail=str(exc))


class DiagnosticRunRequest(BaseModel):
    probe_x: int = 500
    probe_y: int = 500
    include_keyboard_probe: bool = True


@app.post("/api/diagnostics/run")
async def diagnostics_run(req: DiagnosticRunRequest) -> dict[str, Any]:
    controller.add_log("SYSTEM", f"Running HID fault-isolation probe at ({req.probe_x},{req.probe_y})...")
    result = await run_hardware_diagnostic(
        bridge=bridge,
        probe_x=req.probe_x,
        probe_y=req.probe_y,
        include_keyboard_probe=req.include_keyboard_probe,
    )
    controller.last_diagnostic = result
    controller.add_log("DIAG", f"Verdict={result.get('verdict')} | {result.get('summary')}")
    return result


class HardwareModeRequest(BaseModel):
    capture_mode: Optional[str] = None
    hid_mode: Optional[str] = None
    mock_scenario: Optional[str] = None


@app.post("/api/hardware/mode")
async def hardware_mode(req: HardwareModeRequest) -> dict[str, Any]:
    res = await bridge.set_mode(
        capture_mode=req.capture_mode,
        hid_mode=req.hid_mode,
        mock_scenario=req.mock_scenario,
    )
    controller.add_log(
        "HARDWARE",
        f"Mode updated: capture={res.get('capture_mode')} hid={res.get('hid_mode')} scenario={res.get('mock_scenario')}",
    )
    return res


class ManualHidRequest(BaseModel):
    action: str
    x: Optional[int] = None
    y: Optional[int] = None
    key: Optional[str] = None
    text: Optional[str] = None


@app.post("/api/hardware/hid")
async def manual_hid(req: ManualHidRequest) -> dict[str, Any]:
    if req.action in ("click", "move") and req.x is not None and req.y is not None:
        res = await bridge.send_hid_mouse(x=req.x, y=req.y, action=req.action)
    elif req.key or req.text:
        res = await bridge.send_hid_key(key=req.key, text=req.text)
    else:
        res = await bridge.send_hid_action(req.model_dump())
    controller.add_log(
        "HID_TX",
        f"Manual {req.action} key={req.key} xy=({req.x},{req.y}) | diff={res.get('frame_diff_score')} reacted={res.get('screen_reacted')}",
    )
    return res
