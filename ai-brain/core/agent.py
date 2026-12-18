import json
import os
from typing import Any, Literal, Optional

import litellm
from pydantic import BaseModel, Field

litellm.suppress_debug_info = True

PROVIDER_DEFAULT_MODELS: dict[str, str] = {
    "gemini": "gemini/gemini-2.5-flash",
    "anthropic": "claude-sonnet-4-20250514",
    "openai": "gpt-4o-mini",
    "ollama": "ollama/qwen2.5-vl",
}

SYSTEM_PROMPT = """You are PhantomHID, an out-of-band hardware AI operator controlling a target computer or industrial HMI exclusively through HDMI video frames and USB HID (keyboard + absolute mouse).
Coordinates are normalized 0..1000 for both X and Y (top-left is 0,0; bottom-right is 1000,1000).

Return ONLY a valid JSON object matching this exact schema:
{
  "observation": "Concise description of what is currently on screen",
  "reasoning": "Why this next action advances the user goal",
  "goal_achieved": false,
  "action": "click | double_click | right_click | move | type | key_press | hotkey | diagnose | wait | none",
  "x": 500,
  "y": 500,
  "text": null,
  "key": null,
  "requires_confirmation": false,
  "confirmation_reason": null
}

Use "action": "diagnose" when the user asks why a touchscreen/HMI/OS is unresponsive, frozen, or wants to isolate a hardware input fault vs. an OS/software freeze.
Safety rule: Set "requires_confirmation": true before any destructive or high-impact action (formatting disks, deleting partitions, saving & exiting BIOS, flashing firmware, rebooting, shutting down, or resetting industrial alarms).
"""


class VisionActionPlan(BaseModel):
    observation: str
    reasoning: str
    goal_achieved: bool = False
    action: Literal[
        "click",
        "double_click",
        "right_click",
        "move",
        "type",
        "key_press",
        "hotkey",
        "diagnose",
        "wait",
        "none",
    ] = "none"
    x: Optional[int] = Field(default=None, ge=0, le=1000)
    y: Optional[int] = Field(default=None, ge=0, le=1000)
    text: Optional[str] = None
    key: Optional[str] = None
    requires_confirmation: bool = False
    confirmation_reason: Optional[str] = None


def resolve_model_and_kwargs(
    provider: str,
    model: Optional[str] = None,
    api_key: Optional[str] = None,
    base_url: Optional[str] = None,
) -> tuple[str, dict[str, Any]]:
    prov = (provider or "gemini").lower().strip()
    resolved_model = (model or "").strip() or PROVIDER_DEFAULT_MODELS.get(prov, "gemini/gemini-2.5-flash")

    if prov == "ollama" and not resolved_model.startswith("ollama/"):
        resolved_model = f"ollama/{resolved_model}"
    elif prov == "gemini" and not resolved_model.startswith("gemini/"):
        resolved_model = f"gemini/{resolved_model}"

    kwargs: dict[str, Any] = {}
    if prov == "ollama":
        kwargs["api_base"] = (base_url or os.getenv("OLLAMA_API_BASE") or "http://localhost:11434").rstrip("/")
    elif api_key and api_key.strip():
        kwargs["api_key"] = api_key.strip()

    return resolved_model, kwargs


async def decide_next_action(
    image_base64: str,
    goal: str,
    history: list[dict[str, Any]],
    provider: str = "gemini",
    model: Optional[str] = None,
    api_key: Optional[str] = None,
    base_url: Optional[str] = None,
) -> VisionActionPlan:
    resolved_model, kwargs = resolve_model_and_kwargs(provider, model, api_key, base_url)
    recent_history = history[-6:]
    user_text = (
        f"OBJECTIVE: {goal}\n"
        f"RECENT STEPS: {json.dumps(recent_history)}\n"
        "Inspect the target screen image and respond with ONLY the JSON action object."
    )

    messages = [
        {"role": "system", "content": SYSTEM_PROMPT},
        {
            "role": "user",
            "content": [
                {"type": "text", "text": user_text},
                {
                    "type": "image_url",
                    "image_url": {"url": f"data:image/jpeg;base64,{image_base64}"},
                },
            ],
        },
    ]

    response = await litellm.acompletion(
        model=resolved_model,
        messages=messages,
        temperature=0.1,
        max_tokens=512,
        **kwargs,
    )
    raw = response.choices[0].message.content or "{}"
    cleaned = _extract_json(raw)
    return VisionActionPlan.model_validate(json.loads(cleaned))


async def test_provider_connection(
    provider: str,
    model: Optional[str] = None,
    api_key: Optional[str] = None,
    base_url: Optional[str] = None,
) -> dict[str, Any]:
    resolved_model, kwargs = resolve_model_and_kwargs(provider, model, api_key, base_url)
    response = await litellm.acompletion(
        model=resolved_model,
        messages=[{"role": "user", "content": "Reply with OK"}],
        max_tokens=16,
        temperature=0.0,
        **kwargs,
    )
    reply = (response.choices[0].message.content or "").strip()
    return {
        "ok": True,
        "provider": provider,
        "model": resolved_model,
        "reply": reply,
    }


def _extract_json(raw: str) -> str:
    text = raw.strip()
    if text.startswith("```"):
        lines = text.splitlines()
        if lines and lines[0].startswith("```"):
            lines = lines[1:]
        if lines and lines[-1].strip().startswith("```"):
            lines = lines[:-1]
        text = "\n".join(lines).strip()
    start = text.find("{")
    end = text.rfind("}")
    if start != -1 and end != -1 and end >= start:
        return text[start : end + 1]
    return text
