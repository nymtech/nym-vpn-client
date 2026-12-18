#!/usr/bin/env python3
"""Claude Code PostToolUse hook: enforce NYM-VPN spec rules after spec edits.

Reads the tool-call JSON on stdin. If the edited/written file is under
openspec/specs/, runs the id checker and the spec-name checker and, on a
violation, exits 2 so Claude Code feeds the message back to the agent to
self-correct. When both pass, regenerates openspec/specs/INDEX.md so the grouped
requirement index stays current. No-op for other edits.
"""
import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve()
CHECK_IDS = HERE.parent / "check_ids.py"
CHECK_NAMES = HERE.parent / "check_names.py"
GEN_INDEX = HERE.parent / "gen_index.py"


def edited_paths(payload: dict) -> list[str]:
    ti = payload.get("tool_input") or {}
    paths = []
    for key in ("file_path", "path", "notebook_path"):
        if isinstance(ti.get(key), str):
            paths.append(ti[key])
    # MultiEdit-style payloads sometimes carry a list of edits with a shared path
    if isinstance(ti.get("edits"), list) and isinstance(ti.get("file_path"), str):
        paths.append(ti["file_path"])
    return paths


def main() -> int:
    try:
        payload = json.load(sys.stdin)
    except Exception:
        return 0  # never block on a payload we can't parse

    touched_spec = any(
        "openspec/specs/" in p and p.endswith("spec.md")
        for p in edited_paths(payload)
    )
    if not touched_spec:
        return 0

    for checker in (CHECK_IDS, CHECK_NAMES):
        result = subprocess.run(
            [sys.executable, str(checker), "check"],
            capture_output=True,
            text=True,
        )
        if result.returncode != 0:
            sys.stderr.write(result.stdout)
            sys.stderr.write(result.stderr)
            return 2  # exit 2 -> Claude Code returns stderr to the agent

    # Ids and names are clean: keep the grouped index in sync. Never block on this.
    subprocess.run(
        [sys.executable, str(GEN_INDEX), "write"],
        capture_output=True,
        text=True,
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
