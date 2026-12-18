import asyncio
from datetime import datetime, timezone
from typing import Any, Optional

from app.bridge_client import BridgeClient
from core.agent import VisionActionPlan, decide_next_action
from core.safety import evaluate_safety


def _ts() -> str:
    return datetime.now(timezone.utc).strftime("%H:%M:%S.%f")[:-3]


class AgentController:
    def __init__(self, bridge: BridgeClient) -> None:
        self.bridge = bridge
        self.agent_state: str = "idle"
        self.goal: Optional[str] = None
        self.step_count: int = 0
        self.max_steps: int = 15
        self.pending_action: Optional[dict[str, Any]] = None
        self.last_diagnostic: Optional[dict[str, Any]] = None
        self.logs: list[dict[str, Any]] = []
        self.history: list[dict[str, Any]] = []
        self._task: Optional[asyncio.Task[None]] = None
        self._confirm_event: Optional[asyncio.Event] = None
        self._confirm_approved: bool = False
        self._paused: bool = False

    def add_log(self, tag: str, message: str) -> None:
        self.logs.append({"ts": _ts(), "tag": tag, "message": message})
        if len(self.logs) > 200:
            self.logs = self.logs[-200:]

    async def start_goal(
        self,
        goal: str,
        max_steps: int = 15,
        provider: str = "gemini",
        model: Optional[str] = None,
        api_key: Optional[str] = None,
        base_url: Optional[str] = None,
    ) -> None:
        await self.stop_goal()
        self.goal = goal
        self.max_steps = max_steps
        self.step_count = 0
        self.history = []
        self.pending_action = None
        self._paused = False
        self.agent_state = "running"
        self.add_log("SYSTEM", f"Objective started [{provider}]: {goal}")
        self._task = asyncio.create_task(
            self._run_loop(provider=provider, model=model, api_key=api_key, base_url=base_url)
        )

    async def stop_goal(self) -> None:
        self._paused = False
        if self._confirm_event and not self._confirm_event.is_set():
            self._confirm_approved = False
            self._confirm_event.set()
        if self._task and not self._task.done():
            self._task.cancel()
            try:
                await self._task
            except asyncio.CancelledError:
                pass
        self._task = None
        self.pending_action = None
        if self.agent_state in ("running", "awaiting_confirmation", "paused", "diagnosing"):
            self.agent_state = "stopped"
        self.add_log("SAFETY", "E-STOP engaged: all autonomous execution halted.")

    def toggle_pause(self) -> str:
        if self.agent_state == "running":
            self._paused = True
            self.agent_state = "paused"
            self.add_log("SYSTEM", "Loop paused by operator.")
        elif self.agent_state == "paused":
            self._paused = False
            self.agent_state = "running"
            self.add_log("SYSTEM", "Loop resumed.")
        return self.agent_state

    def resolve_confirmation(self, approved: bool, reason: Optional[str] = None) -> None:
        if self._confirm_event and not self._confirm_event.is_set():
            self._confirm_approved = approved
            state_str = "AUTHORIZED" if approved else "ABORTED"
            self.add_log("SAFETY", f"Interlock {state_str}: {reason or 'Operator decision'}")
            self._confirm_event.set()

    async def _run_loop(
        self,
        provider: str,
        model: Optional[str],
        api_key: Optional[str],
        base_url: Optional[str],
    ) -> None:
        try:
            while self.step_count < self.max_steps:
                while self._paused:
                    await asyncio.sleep(0.3)

                self.step_count += 1
                frame = await self.bridge.get_frame()
                signal_status = frame.get("signal_status", "unknown")
                self.add_log(
                    "VISION",
                    f"Step {self.step_count}/{self.max_steps} | signal={signal_status} | luma={frame.get('mean_luma', 0):.1f}",
                )

                if signal_status != "active":
                    self.agent_state = "error"
                    self.add_log("FAULT", f"Target video fault detected: {signal_status}")
                    return

                plan: VisionActionPlan = await decide_next_action(
                    image_base64=frame["image_base64"],
                    goal=self.goal or "",
                    history=self.history,
                    provider=provider,
                    model=model,
                    api_key=api_key,
                    base_url=base_url,
                )
                self.add_log("THOUGHT", f"{plan.observation} -> {plan.reasoning}")

                if plan.goal_achieved or plan.action == "none":
                    self.agent_state = "completed"
                    self.add_log("SYSTEM", "Objective completed.")
                    return

                if plan.action == "wait":
                    await asyncio.sleep(1.0)
                    continue

                if plan.action == "diagnose":
                    self.agent_state = "diagnosing"
                    diag = await self.bridge.run_diagnostic_probe(
                        probe_x=plan.x or 500,
                        probe_y=plan.y or 500,
                        include_keyboard_probe=True,
                    )
                    self.last_diagnostic = diag
                    self.add_log("DIAG", f"Verdict={diag.get('verdict')} | {diag.get('summary')}")
                    self.history.append(
                        {
                            "step": self.step_count,
                            "action": "diagnose",
                            "diagnostic_verdict": diag.get("verdict"),
                            "diagnostic_summary": diag.get("summary"),
                        }
                    )
                    self.agent_state = "running"
                    await asyncio.sleep(0.3)
                    continue

                requires_conf, conf_reason = evaluate_safety(plan)
                if requires_conf:
                    self.agent_state = "awaiting_confirmation"
                    self.pending_action = {
                        "action": plan.action,
                        "x": plan.x,
                        "y": plan.y,
                        "text": plan.text,
                        "key": plan.key,
                        "reason": conf_reason,
                        "reasoning": plan.reasoning,
                    }
                    self.add_log("SAFETY", f"INTERLOCK PAUSE: {conf_reason}")
                    self._confirm_event = asyncio.Event()
                    await self._confirm_event.wait()
                    self.pending_action = None
                    if not self._confirm_approved:
                        self.agent_state = "stopped"
                        return
                    self.agent_state = "running"

                hid_payload = {
                    "action": plan.action,
                    "x": plan.x,
                    "y": plan.y,
                    "button": "left",
                    "key": plan.key,
                    "text": plan.text,
                    "verify_reaction": True,
                    "settle_ms": 300,
                }
                res = await self.bridge.send_hid_action(hid_payload)
                self.add_log(
                    "HID_TX",
                    f"{plan.action} xy=({plan.x},{plan.y}) key={plan.key} text={plan.text} | diff={res.get('frame_diff_score')} reacted={res.get('screen_reacted')}",
                )
                self.history.append(
                    {
                        "step": self.step_count,
                        "action": plan.action,
                        "x": plan.x,
                        "y": plan.y,
                        "key": plan.key,
                        "text": plan.text,
                        "reacted": res.get("screen_reacted"),
                    }
                )
                await asyncio.sleep(0.4)

            self.agent_state = "completed"
            self.add_log("SYSTEM", "Reached max_steps limit.")
        except asyncio.CancelledError:
            raise
        except Exception as exc:
            self.agent_state = "error"
            self.add_log("ERROR", f"Loop exception: {exc}")
