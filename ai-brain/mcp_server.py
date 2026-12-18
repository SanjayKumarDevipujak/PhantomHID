import base64
import os
from typing import Optional

import httpx
try:
    from mcp.server.mcpserver import Image, MCPServer as FastMCP
except ImportError:
    from mcp.server.fastmcp import FastMCP, Image

BRIDGE_URL = os.getenv("PHANTOMHID_BRIDGE_URL", "http://127.0.0.1:9001").rstrip("/")

mcp = FastMCP("PhantomHID")


@mcp.tool()
async def capture_target_screen() -> Image:
    """Capture the current HDMI or mock target screen frame from the PhantomHID Rust hardware bridge."""
    async with httpx.AsyncClient(timeout=5.0) as client:
        resp = await client.get(f"{BRIDGE_URL}/frame")
        resp.raise_for_status()
        payload = resp.json()
    raw_jpeg = base64.b64decode(payload["image_base64"])
    return Image(data=raw_jpeg, format="jpeg")


@mcp.tool()
async def press_hid_key(
    key: Optional[str] = None,
    text: Optional[str] = None,
) -> dict:
    """Send a BIOS/OS keystroke (e.g., F2, F10, F12, ESC, ENTER, UP, DOWN, LEFT, RIGHT, TAB, CTRL+ALT+DEL) or text string via USB HID."""
    async with httpx.AsyncClient(timeout=6.0) as client:
        resp = await client.post(
            f"{BRIDGE_URL}/hid/key",
            json={"key": key, "text": text, "verify_reaction": True},
        )
        resp.raise_for_status()
        return resp.json()


@mcp.tool()
async def click_hid_coordinate(
    x: int,
    y: int,
    button: str = "left",
) -> dict:
    """Send an absolute USB mouse click at normalized coordinates (x: 0..1000, y: 0..1000)."""
    async with httpx.AsyncClient(timeout=6.0) as client:
        resp = await client.post(
            f"{BRIDGE_URL}/hid/mouse",
            json={"x": x, "y": y, "action": "click", "button": button, "verify_reaction": True},
        )
        resp.raise_for_status()
        return resp.json()


@mcp.tool()
async def diagnose_hardware_health(
    probe_x: int = 500,
    probe_y: int = 500,
) -> dict:
    """Run an out-of-band HID + frame-delta probe to isolate hardware digitizer faults from OS freezes or HDMI signal loss."""
    async with httpx.AsyncClient(timeout=10.0) as client:
        resp = await client.post(
            f"{BRIDGE_URL}/diagnostics/probe",
            json={"probe_x": probe_x, "probe_y": probe_y, "include_keyboard_probe": True},
        )
        resp.raise_for_status()
        return resp.json()


if __name__ == "__main__":
    mcp.run()
