from typing import Any

from app.bridge_client import BridgeClient


async def run_hardware_diagnostic(
    bridge: BridgeClient,
    probe_x: int = 500,
    probe_y: int = 500,
    include_keyboard_probe: bool = True,
) -> dict[str, Any]:
    return await bridge.run_diagnostic_probe(
        probe_x=probe_x,
        probe_y=probe_y,
        include_keyboard_probe=include_keyboard_probe,
    )
