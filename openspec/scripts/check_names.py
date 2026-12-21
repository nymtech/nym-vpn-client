#!/usr/bin/env python3
"""Enforce the spec-directory naming convention from openspec/config.yaml.

OpenSpec keeps specs in a flat namespace (specs/<id>/spec.md) and its CLI
validates structure only. This repo groups specs by concern through their id
(apps-<platform>-<name> / core-<name>); the rule is declared once, as a regex,
in config.yaml under `spec_naming.pattern`. This checker reads that regex and
fails when any spec directory name does not match it.

No third-party deps (no PyYAML): it extracts the single `pattern:` scalar under
the `spec_naming:` block with a targeted line scan. If config.yaml can't be read
or the key is absent, it falls back to DEFAULT_PATTERN and says so.

Usage:
  check_names.py check    # exit 0 clean, exit 2 on a non-conforming name (hook)
  check_names.py report   # list every spec id with PASS/FAIL
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve()
OPENSPEC = HERE.parent.parent            # openspec/
SPECS = OPENSPEC / "specs"
CONFIG = OPENSPEC / "config.yaml"

DEFAULT_PATTERN = r"^(apps|core)-[a-z0-9]+(-[a-z0-9]+)*$"


def load_pattern() -> tuple[str, str]:
    """Return (regex, source). `source` is 'config.yaml' or 'built-in default'."""
    try:
        lines = CONFIG.read_text(encoding="utf-8").splitlines()
    except OSError:
        return DEFAULT_PATTERN, "built-in default"

    in_block = False
    for line in lines:
        stripped = line.strip()
        if stripped.startswith("#") or not stripped:
            continue
        # top-level key (column 0, no leading space) closes the block
        if not line[:1].isspace():
            in_block = stripped.startswith("spec_naming:")
            continue
        if in_block and stripped.startswith("pattern:"):
            val = stripped[len("pattern:"):].strip()
            if (len(val) >= 2) and val[0] in "'\"" and val[-1] == val[0]:
                val = val[1:-1]
            if val:
                return val, "config.yaml"
    return DEFAULT_PATTERN, "built-in default"


def spec_ids() -> list[str]:
    return sorted(p.parent.name for p in SPECS.glob("*/spec.md"))


def evaluate() -> tuple[list[str], list[str], str, str]:
    pattern, source = load_pattern()
    try:
        rx = re.compile(pattern)
    except re.error as e:
        print(
            f"spec name check: FAIL (spec_naming.pattern is not a valid regex: "
            f"{e})",
            file=sys.stderr,
        )
        sys.exit(2)
    ids = spec_ids()
    good = [i for i in ids if rx.match(i)]
    bad = [i for i in ids if not rx.match(i)]
    return good, bad, pattern, source


def cmd_check() -> int:
    good, bad, pattern, source = evaluate()
    if bad:
        print("spec name check: FAIL", file=sys.stderr)
        for i in bad:
            print(f"  - openspec/specs/{i}/ does not match {pattern}", file=sys.stderr)
        print(
            f"\nRule ({source}): {pattern}\n"
            "Fix: rename the spec directory to a conforming id "
            "(apps-<platform>-<name> or core-<name>). Valid platforms: "
            "tauri, apple, android, windows.",
            file=sys.stderr,
        )
        return 2
    print(
        f"spec name check: PASS ({len(good)} spec ids match {pattern} "
        f"[{source}])"
    )
    return 0


def cmd_report() -> int:
    good, bad, pattern, source = evaluate()
    print(f"pattern [{source}]: {pattern}")
    for i in good:
        print(f"  PASS  {i}")
    for i in bad:
        print(f"  FAIL  {i}")
    print(f"{len(good)} pass, {len(bad)} fail")
    return 0


def main() -> int:
    cmd = sys.argv[1] if len(sys.argv) > 1 else "check"
    if cmd == "check":
        return cmd_check()
    if cmd == "report":
        return cmd_report()
    print(f"unknown command: {cmd} (use check | report)", file=sys.stderr)
    return 64


if __name__ == "__main__":
    raise SystemExit(main())
