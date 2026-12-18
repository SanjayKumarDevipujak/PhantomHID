from typing import Any, Optional
import httpx


class BridgeClient:
    def __init__(self, base_url: str) -> None:
        self.base_url = base_url.rstrip("/")

    async def health(self) -> dict[str, Any]:
        async with httpx.AsyncClient(timeout=3.0) as client:
            r = await client.get(f"{self.base_url}/health")
            r.raise_for_status()
            return r.json()

    async def get_devices(self) -> dict[str, Any]:
        async with httpx.AsyncClient(timeout=4.0) as client:
            r = await client.get(f"{self.base_url}/hardware/devices")
            r.raise_for_status()
            return r.json()

    async def get_frame(self) -> dict[str, Any]:
        async with httpx.AsyncClient(timeout=5.0) as client:
            r = await client.get(f"{self.base_url}/frame")
            r.raise_for_status()
            return r.json()

    async def get_frame_raw(self) -> bytes:
        async with httpx.AsyncClient(timeout=5.0) as client:
            r = await client.get(f"{self.base_url}/frame/raw")
            r.raise_for_status()
            return r.content

    async def send_hid_action(self, payload: dict[str, Any]) -> dict[str, Any]:
        async with httpx.AsyncClient(timeout=6.0) as client:
            r = await client.post(f"{self.base_url}/hid/action", json=payload)
            r.raise_for_status()
            return r.json()

    async def send_hid_key(
        self,
        key: Optional[str] = None,
        text: Optional[str] = None,
        verify_reaction: bool = True,
    ) -> dict[str, Any]:
        async with httpx.AsyncClient(timeout=6.0) as client:
            r = await client.post(
                f"{self.base_url}/hid/key",
                json={"key": key, "text": text, "verify_reaction": verify_reaction},
            )
            r.raise_for_status()
            return r.json()

    async def send_hid_mouse(
        self,
        x: int,
        y: int,
        action: str = "click",
        button: str = "left",
        verify_reaction: bool = True,
    ) -> dict[str, Any]:
        async with httpx.AsyncClient(timeout=6.0) as client:
            r = await client.post(
                f"{self.base_url}/hid/mouse",
                json={
                    "x": x,
                    "y": y,
                    "action": action,
                    "button": button,
                    "verify_reaction": verify_reaction,
                },
            )
            r.raise_for_status()
            return r.json()

    async def run_diagnostic_probe(
        self,
        probe_x: int = 500,
        probe_y: int = 500,
        include_keyboard_probe: bool = True,
    ) -> dict[str, Any]:
        async with httpx.AsyncClient(timeout=10.0) as client:
            r = await client.post(
                f"{self.base_url}/diagnostics/probe",
                json={
                    "probe_x": probe_x,
                    "probe_y": probe_y,
                    "include_keyboard_probe": include_keyboard_probe,
                },
            )
            r.raise_for_status()
            return r.json()

    async def set_mode(
        self,
        capture_mode: Optional[str] = None,
        hid_mode: Optional[str] = None,
        mock_scenario: Optional[str] = None,
    ) -> dict[str, Any]:
        payload = {
            k: v
            for k, v in {
                "capture_mode": capture_mode,
                "hid_mode": hid_mode,
                "mock_scenario": mock_scenario,
            }.items()
            if v is not None
        }
        async with httpx.AsyncClient(timeout=5.0) as client:
            r = await client.post(f"{self.base_url}/config/mode", json=payload)
            r.raise_for_status()
            return r.json()
