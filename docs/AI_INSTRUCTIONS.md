# AI Assistant Instructions for PhantomHID

Follow these rules strictly in every session:

1. **Read Context First:** At the start of every session, read `docs/ARCHITECTURE.md`, `docs/PROGRESS.md`, and `docs/BUGS.md` before proposing or writing any code.
2. **Respect API Contracts:** Never change HTTP/WebSocket endpoints, ports (`:9001` for Rust `hardware-bridge`, `:8000` for Python `ai-brain`), or JSON request/response schemas without updating `docs/ARCHITECTURE.md` first.
3. **Update Progress:** After completing any task or milestone, immediately update the checkboxes in `docs/PROGRESS.md`.
4. **Log Bugs:** Whenever you encounter and resolve a compiler, dependency, or runtime error, log it in `docs/BUGS.md` with the exact error, root cause, and fix.
5. **No Hallucinated Files or Symbols:** Only reference files, endpoints, crates, and packages that actually exist in the repository or have been explicitly verified.
6. **Safety Guardrail Invariant:** Never bypass or weaken the `requires_confirmation` safety pause in `ai-brain`. Destructive actions (formatting drives, deleting partitions, saving BIOS changes, rebooting/shutting down) must always require explicit operator approval.
7. **Keep Hardware/Simulation Parity:** Both `hardware-bridge` and `ai-brain` must remain runnable in Mock/Simulation mode without physical capture or HID hardware attached.
