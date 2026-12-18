# Contributing to PhantomHID

Thank you for helping build **PhantomHID**!

## Development Setup

1. **Read the Architecture & Invariants:**
   - [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) — Folder layout and `:9001` / `:8000` JSON API contracts
   - [`docs/PROGRESS.md`](docs/PROGRESS.md) — Open Phase 2–4 tasks
   - [`docs/AI_INSTRUCTIONS.md`](docs/AI_INSTRUCTIONS.md) — Safety guardrail and simulation parity rules

2. **Run Locally (Simulation Mode):**
   ```bash
   # Terminal 1 (Rust Hardware Bridge)
   cd hardware-bridge && cargo run

   # Terminal 2 (Python AI Brain & KVM Console)
   cd ai-brain && pip install -r requirements.txt
   uvicorn app.main:app --host 127.0.0.1 --port 8000
   ```

## Pull Request Guidelines
- Keep **Simulation Mode** working with zero hardware attached.
- Do **not** weaken or bypass the `requires_confirmation` Safety Interlock in `ai-brain/core/safety.py`.
- If you add or modify an API endpoint, update [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) in the same PR.
- Ensure `cargo check` (`hardware-bridge/`) and `python -m py_compile` (`ai-brain/`) pass before opening a PR.
