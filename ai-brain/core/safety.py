from core.agent import VisionActionPlan

DESTRUCTIVE_KEYWORDS = (
    "format",
    "wipe",
    "delete partition",
    "erase",
    "fdisk",
    "mkfs",
    "rm -rf",
    "factory reset",
    "save & exit",
    "save configuration",
    "flash",
    "reboot",
    "shutdown",
    "reset alarm",
)

RISKY_KEYS = {"F10", "CTRL+ALT+DEL", "ALT+F4"}


def evaluate_safety(plan: VisionActionPlan) -> tuple[bool, str | None]:
    """Two-layer safety guardrail: honors LLM flag AND enforces deterministic keyword/key rules."""
    if plan.requires_confirmation:
        return True, plan.confirmation_reason or "Model flagged action as requiring operator confirmation."

    haystack = " ".join(
        filter(None, [plan.observation, plan.reasoning, plan.text, plan.key])
    ).lower()

    for kw in DESTRUCTIVE_KEYWORDS:
        if kw in haystack:
            return True, f"Safety Interlock triggered by destructive keyword: '{kw}'"

    if plan.key and plan.key.upper().strip() in RISKY_KEYS:
        return True, f"Safety Interlock triggered by high-impact keystroke: '{plan.key.upper()}'"

    return False, None
