#!/usr/bin/env python3
"""Generate openspec/specs/INDEX.md: a grouped spec -> requirements index.

Specs are grouped by the naming convention encoded in their directory id
(see openspec/config.yaml -> spec_naming):

    apps                      top group
      - tauri | apple | android | windows   platform sub-group (apps-<plat>-*)
      - shared                              apps-* with no platform segment
    core                      top group (no sub-groups)

Under each group, every spec shows its `## Purpose` paragraph and a list of its
`### Requirement:` headings, each linked to its GitHub heading anchor inside
that spec's spec.md. The index lives at openspec/specs/INDEX.md, so links are
relative: `./<spec-id>/spec.md#<anchor>`.

Usage:
  gen_index.py write     # regenerate INDEX.md (default)
  gen_index.py check     # exit 0 if INDEX.md is current, exit 2 if stale (hook)
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve()
OPENSPEC = HERE.parent.parent            # openspec/
SPECS = OPENSPEC / "specs"
INDEX = SPECS / "INDEX.md"

REQ_MARKER = "### Requirement: "
H1_RE = re.compile(r"^#\s+(.*\S)\s*$")
PURPOSE_RE = re.compile(r"^##\s+Purpose\s*$")
HEADING_RE = re.compile(r"^#{1,6}\s")

# Grouping taxonomy (kept in step with openspec/config.yaml -> spec_naming).
TOP_ORDER = ["apps", "core"]
PLATFORM_ORDER = ["tauri", "apple", "android", "windows"]
SHARED = "shared"          # apps-* with no platform segment
UNGROUPED = "(ungrouped)"  # ids that match no known top group — never silently dropped

# GitHub slug: lowercase, drop anything but word chars / whitespace / hyphen,
# then turn each remaining whitespace character into a single hyphen.
_STRIP_RE = re.compile(r"[^\w\s-]", re.UNICODE)
_SPACE_RE = re.compile(r"\s", re.UNICODE)


def github_anchor(heading_text: str) -> str:
    """Slugify heading text the way GitHub does for in-page anchors.

    Consecutive spaces (e.g. around a removed em-dash) each become a hyphen, so
    `Foo — Bar` -> `foo--bar`. Requirement headings carry a unique NYM-VPN-REQ
    id, so no de-duplication suffix is needed.
    """
    s = heading_text.strip().lower()
    s = _STRIP_RE.sub("", s)
    s = _SPACE_RE.sub("-", s)
    return s


def classify(spec_id: str) -> tuple[str, str | None]:
    """Return (top_group, sub_group) for a spec id from its name prefix."""
    segs = spec_id.split("-")
    top = segs[0]
    if top == "apps":
        if len(segs) >= 2 and segs[1] in PLATFORM_ORDER:
            return "apps", segs[1]
        return "apps", SHARED
    if top == "core":
        return "core", None
    return UNGROUPED, None


def spec_files() -> list[Path]:
    return sorted(SPECS.glob("*/spec.md"), key=lambda p: p.parent.name)


def parse_spec(path: Path) -> tuple[str, str, list[str]]:
    """Return (title, purpose, [requirement heading text, ...]) for one spec.md.

    `purpose` is the first paragraph under the `## Purpose` heading (empty if
    the spec has none).
    """
    title = path.parent.name
    reqs: list[str] = []
    purpose_lines: list[str] = []
    seen_title = False
    in_purpose = False

    for line in path.read_text(encoding="utf-8").splitlines():
        if not seen_title:
            m = H1_RE.match(line)
            if m:
                title = m.group(1)
                seen_title = True
                continue
        if in_purpose:
            if line.strip() == "":
                if purpose_lines:      # blank after text ends the paragraph
                    in_purpose = False
                continue               # skip blanks before the paragraph
            if HEADING_RE.match(line):  # next heading with no paragraph
                in_purpose = False
            else:
                purpose_lines.append(line.strip())
                continue
        if PURPOSE_RE.match(line):
            in_purpose = True
            continue
        if line.startswith(REQ_MARKER):
            reqs.append(line[len(REQ_MARKER):].strip())

    return title, " ".join(purpose_lines).strip(), reqs


def render_spec(f: Path, level: int) -> tuple[str, int]:
    """Render one spec entry at the given heading level. Returns (md, n_reqs)."""
    spec_id = f.parent.name
    _title, purpose, reqs = parse_spec(f)
    rel = f"./{spec_id}/spec.md"
    out = [f"{'#' * level} [{spec_id}]({rel})"]
    if purpose:
        out.append(purpose)
    if reqs:
        items = [
            f"- [{req}]({rel}#{github_anchor('Requirement: ' + req)})"
            for req in reqs
        ]
        out.append("\n".join(items))
    else:
        out.append("_No requirements._")
    return "\n\n".join(out), len(reqs)


def render() -> str:
    # Bucket specs: {top: {sub_or_None: [Path, ...]}}
    buckets: dict[str, dict[str | None, list[Path]]] = {}
    for f in spec_files():
        top, sub = classify(f.parent.name)
        buckets.setdefault(top, {}).setdefault(sub, []).append(f)

    total_specs = 0
    total_reqs = 0
    blocks: list[str] = []

    def sub_key_order(top: str) -> list[str | None]:
        if top == "apps":
            order: list[str | None] = list(PLATFORM_ORDER) + [SHARED]
        else:
            order = [None]
        present = buckets.get(top, {})
        # keep known order, then append any unexpected keys deterministically
        keys = [k for k in order if k in present]
        keys += sorted(
            (k for k in present if k not in order),
            key=lambda k: "" if k is None else str(k),
        )
        return keys

    top_keys = [t for t in TOP_ORDER if t in buckets]
    top_keys += sorted(t for t in buckets if t not in TOP_ORDER)

    # (heading_level, label) recorded for every heading, in document order, so
    # the table of contents mirrors the real anchors exactly.
    toc: list[tuple[int, str]] = []

    for top in top_keys:
        specs_in_top = sum(len(v) for v in buckets[top].values())
        total_specs += specs_in_top
        blocks.append(f"## {top}")
        toc.append((2, top))
        for sub in sub_key_order(top):
            files = sorted(buckets[top][sub], key=lambda p: p.parent.name)
            if sub is None:
                spec_level = 3          # ## top / ### spec
            else:
                blocks.append(f"### {sub}")
                toc.append((3, sub))
                spec_level = 4          # ## top / ### sub / #### spec
            for f in files:
                spec_id = f.parent.name
                md, n = render_spec(f, spec_level)
                total_reqs += n
                blocks.append(md)
                toc.append((spec_level, spec_id))

    header = [
        "<!-- Generated by openspec/scripts/gen_index.py. Do not edit by hand. -->",
        "",
        "# NymVPN Specification Index",
        "",
        f"{total_specs} specs, {total_reqs} requirements, grouped by concern "
        "(see the naming convention in `openspec/config.yaml`). Each link jumps "
        "to the requirement heading inside its spec.",
    ]

    # Table of contents: one nested bullet per heading, linked to its anchor.
    # Indent by heading depth (H2 -> 0, H3 -> 1, H4 -> 2).
    toc_lines = ["", "## Contents", ""]
    for level, label in toc:
        indent = "  " * (level - 2)
        toc_lines.append(f"{indent}- [{label}](#{github_anchor(label)})")

    return (
        "\n".join(header) + "\n"
        + "\n".join(toc_lines) + "\n\n"
        + "\n\n".join(blocks) + "\n"
    )


def cmd_write() -> int:
    INDEX.write_text(render(), encoding="utf-8")
    print(f"wrote {INDEX.relative_to(OPENSPEC.parent)}")
    return 0


def cmd_check() -> int:
    want = render()
    have = INDEX.read_text(encoding="utf-8") if INDEX.exists() else None
    if have == want:
        print(f"index check: PASS ({INDEX.relative_to(OPENSPEC.parent)} is current)")
        return 0
    print(
        f"index check: FAIL ({INDEX.relative_to(OPENSPEC.parent)} is stale)\n"
        "Fix: run `python3 openspec/scripts/gen_index.py write`.",
        file=sys.stderr,
    )
    return 2


def main() -> int:
    cmd = sys.argv[1] if len(sys.argv) > 1 else "write"
    if cmd == "write":
        return cmd_write()
    if cmd == "check":
        return cmd_check()
    print(f"unknown command: {cmd} (use write | check)", file=sys.stderr)
    return 64


if __name__ == "__main__":
    raise SystemExit(main())
