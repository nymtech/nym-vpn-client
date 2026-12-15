#!/usr/bin/env python3
"""(b) Author consumer app-store copy by DERIVING from the component CHANGELOG `[Unreleased]`.

This is the chain step: instead of querying PRs again, it reads the `[Unreleased]` bullets that
author_changelog.py just wrote, so the store copy can't contradict the changelog and reuses its
user-facing/ranking/routing decisions. The store stage still REWRITES for consumer voice + length.

    Android store copy  <-  nym-vpn-android + nym-vpn-core  [Unreleased]
    Apple store copy    <-  nym-vpn-apple   + nym-vpn-core  [Unreleased]

Writes one bullet per line to out/android.en.txt and out/apple.en.txt (translate.py renders the
per-locale fastlane files from these).

Env: ANTHROPIC_API_KEY (required unless --no-llm), ANTHROPIC_MODEL (optional).
Flags: --dry-run (print, write nothing) · --no-llm (pass the raw changelog bullets through, for a
plumbing smoke test only — not real store copy).
"""
import glob
import json
import os
import re
import sys
import urllib.error
import urllib.request

ROOT = os.environ.get("GITHUB_WORKSPACE", os.getcwd())
MODEL = os.environ.get("ANTHROPIC_MODEL", "claude-opus-4-8")
HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "out")


def load_style():
    """The committed house style/terminology, loaded into the store-copy prompt."""
    try:
        return open(os.path.join(HERE, "style.md"), encoding="utf-8").read().strip()
    except OSError:
        return ""


STYLE = load_style()

STORE_SOURCES = {
    "android": ["nym-vpn-android/CHANGELOG.md", "nym-vpn-core/CHANGELOG.md"],
    "apple":   ["nym-vpn-apple/CHANGELOG.md", "nym-vpn-core/CHANGELOG.md"],
}

# Store copy ships to two MOBILE stores only. NymVPN's macOS and desktop apps have NO store (direct
# download / in-app updater), so a macOS/Linux/Windows-only changelog entry must never reach store
# copy — and the `nym-vpn-apple` + `nym-vpn-core` changelogs carry plenty of them. Scope each store's
# bullets to the platform it actually ships on; untagged entries are cross-platform and kept.
STORE_PLATFORMS = {
    "android": {"android"},
    "apple":   {"ios", "ipados"},   # the iOS App Store + TestFlight; macOS has no store
}
# `cli` = the `nym-vpnc` command-line tool, which ships with the desktop daemon only.
PLATFORM_TOKENS = {
    "ios", "ipados", "macos", "android", "linux", "windows", "tvos", "watchos", "desktop", "cli",
}

SYSTEM = """You write app-store "What's new" release notes for the NymVPN apps, from the \
developer changelog entries of the changes going into this release.

Rules:
- Input is the technical changelog bullets. Your job is to SELECT and REWRITE the user-facing \
ones as app-store copy — not to copy them. Drop anything internal (engine refactors, deps, CI, \
build, test).
- Rank by user impact: new features first, then notable fixes, then minor improvements.
- Plain, benefit-oriented language. No developer wording, no PR links, no platform prefixes like \
"[Android]" or "macOS:", no markdown, no bullet characters.
- Each list is for that store ONLY: android = Google Play (Android); apple = the iOS App Store and \
TestFlight (iOS). NymVPN's macOS and desktop apps have NO store, so for apple DROP anything specific \
to macOS or the desktop even when it isn't tagged; likewise never put another platform's items in a list.
- Android (Google Play): keep very tight — aim <= 320 characters total, about 5 short lines — it \
must survive ~60% translation expansion under the 500-char limit.
- Apple (iOS App Store / TestFlight): more room (about 7 lines max), still concise.
- Return ONLY JSON, no prose or code fences: {"android": ["line", ...], "apple": ["line", ...]}"""

SHORTEN = """You shorten Google Play "What's new" lines for the NymVPN Android app so the list fits \
the store's 500-character limit once translated.

Rules:
- Keep EVERY line, in the same order. Never drop a line, merge two lines or add anything new.
- Shorten each line by cutting clauses and secondary detail; keep what the user gets.
- Keep the plain, benefit-oriented voice and the product terms as they are.
- Return ONLY JSON, no prose or code fences: {"android": ["line", ...]}"""


def _section_body(text, header_regex):
    m = re.search(rf"{header_regex}\n(.*?)(?=\n## \[|\Z)", text, re.S)
    return m.group(1) if m else ""


def _bullets(body):
    out = []
    for line in body.splitlines():
        line = line.strip()
        if line.startswith("- "):
            s = line[2:]
            # strip the trailing PR link: the tidy "([#123](url))" form, or the legacy bare "(url)"
            s = re.sub(r"\s*\(\[#\d+\]\(https?://\S+?\)\)\s*$", "", s)
            s = re.sub(r"\s*\(https?://\S+\)\s*$", "", s)
            out.append(s.strip())
    return out


def unreleased_bullets(path, allow_fallback):
    """Bullets for the release being prepared.

    Reads `[Unreleased]` first. If it is empty, the fallback is only safe at the FINAL release, where
    `add-changelog-release` has just moved this release's bullets into the newest `## [version] - date`
    section — so `allow_fallback` must be passed only then. At a beta (no stamp) there is no section
    for the current release, so falling back would grab the PREVIOUS release's copy; betas pass
    `allow_fallback=False` and get an empty result instead.

    The fallback regex matches the DATED header (`## [ver] - date`). The old `## \\[\\d[^\\]]*\\]`
    required `]` immediately before the newline, so it never matched a dated section and silently ran
    on to an ancient UNDATED one (e.g. `## [2.8.0]`) — the bug this replaces. Empty results are loud,
    never silent."""
    with open(os.path.join(ROOT, path), encoding="utf-8") as f:
        text = f.read()
    bullets = _bullets(_section_body(text, r"## \[Unreleased\]"))
    if bullets:
        return bullets
    if not allow_fallback:
        return []
    fb = _bullets(_section_body(text, r"## \[\d[^\]]*\][^\n]*"))  # newest dated section
    if fb:
        print(f"::notice::{path}: [Unreleased] empty; using the latest stamped release section")
    else:
        print(f"::warning::{path}: no [Unreleased] bullets and no stamped release section — "
              f"store copy for this component will be empty")
    return fb


def _platform_tag(bullet):
    """Platforms a changelog bullet is scoped to, or an empty set for a cross-platform entry.

    Recognises a leading bracket tag (`[macOS]`, `[Linux, macOS]`) or an inline `Platform:` prefix
    (`macOS: ...`). A leading word that isn't a known platform (e.g. `Note:`) is not a tag, so the
    bullet counts as cross-platform."""
    b = bullet.lstrip()
    m = re.match(r"\[([^\]]+)\]", b)
    if m:
        return {t.strip().lower() for t in m.group(1).split(",")} & PLATFORM_TOKENS
    m = re.match(r"([A-Za-z]+(?:\s*,\s*[A-Za-z]+)*):\s", b)  # legacy `iOS:` / `iOS, macOS:` prefix
    if m:
        names = {t.strip().lower() for t in m.group(1).split(",")}
        if names <= PLATFORM_TOKENS:
            return names
    return set()


def gather(allow_fallback):
    # Keep cross-platform entries (no tag) and those that ship on this store's platform; drop entries
    # scoped only to platforms this store doesn't ship (e.g. macOS/Linux/Windows out of Apple).
    out = {}
    for store, paths in STORE_SOURCES.items():
        ships = STORE_PLATFORMS[store]
        bullets = {b for p in paths for b in unreleased_bullets(p, allow_fallback)}
        out[store] = sorted(b for b in bullets if not _platform_tag(b) or _platform_tag(b) & ships)
    return out


def api_error_detail(e):
    """'HTTP 400 <type>: <message>' from an Anthropic API error response. urllib's own str(e) is only
    'Bad Request', which hides the cause (e.g. an exhausted credit balance)."""
    try:
        err = json.loads(e.read().decode("utf-8", "replace")).get("error") or {}
        detail = ": ".join(p for p in (err.get("type"), err.get("message")) if p)
    except (ValueError, AttributeError, OSError):
        detail = ""
    return f"HTTP {e.code} {detail or e.reason}"[:300]


def call_anthropic(sources, system=SYSTEM, user=None):
    if user is None:
        user = ("Changelog entries for this release:\n"
                f"Android (android + core):\n- " + "\n- ".join(sources["android"]) +
                "\n\nApple (apple + core):\n- " + "\n- ".join(sources["apple"]))
    body = {
        "model": MODEL, "max_tokens": 1500,
        "system": system + (f"\n\n{STYLE}" if STYLE else ""),
        "messages": [{"role": "user", "content": user}],
    }
    headers = {"x-api-key": os.environ["ANTHROPIC_API_KEY"],
               "anthropic-version": "2023-06-01", "content-type": "application/json"}
    ws = os.environ.get("ANTHROPIC_WORKSPACE_ID")  # needed only for org-scoped keys
    if ws:
        headers["anthropic-workspace-id"] = ws
    req = urllib.request.Request(
        "https://api.anthropic.com/v1/messages",
        data=json.dumps(body).encode("utf-8"), headers=headers)
    try:
        with urllib.request.urlopen(req, timeout=120) as resp:
            data = json.load(resp)
    except urllib.error.HTTPError as e:
        sys.exit(f"Anthropic API call failed: {api_error_detail(e)}")
    text = "".join(b.get("text", "") for b in data["content"])
    s, e = text.find("{"), text.rfind("}")
    if s < 0 or e < 0:
        sys.exit(f"Could not parse JSON from model:\n{text}")
    return json.loads(text[s:e + 1])


def shorten_android(lines, budget):
    """The same Android lines, rewritten to total at most `budget` characters. Called by
    translate.py's auto-fit when a translation runs over Play's limit."""
    user = (f"Shorten these {len(lines)} lines to at most {budget} characters in total "
            f"(now {sum(map(len, lines))}):\n- " + "\n- ".join(lines))
    out = call_anthropic(None, system=SHORTEN, user=user).get("android")
    # a string or dict would iterate into chars/keys and could pass translate.py's line-count check
    if not isinstance(out, list) or not all(isinstance(l, str) for l in out):
        raise ValueError(f'model reply "android" is not a list of lines: {out!r:.200}')
    items = [l.strip() for l in out if l.strip()]
    # a line break inside an item splits it in two in android.en.txt and the store note
    if any("\n" in l or "\r" in l for l in items):
        raise ValueError(f'model reply "android" has a line break inside a line: {items!r:.200}')
    return items


def main():
    dry = "--dry-run" in sys.argv
    no_llm = "--no-llm" in sys.argv
    # --final (or STORE_NOTES_FINAL=1): this is the final release, where [Unreleased] has been
    # stamped, so fall back to the newest dated section. Betas must NOT pass it (see unreleased_bullets).
    allow_fallback = "--final" in sys.argv or os.environ.get("STORE_NOTES_FINAL") == "1"
    # Clear prior store copy up front (not in dry-run) so a later skip/failure can't leave STALE
    # notes for a consumer (e.g. the TestFlight step) to pick up.
    if not dry:
        os.makedirs(OUT, exist_ok=True)
        for old in glob.glob(os.path.join(OUT, "*.en.txt")):
            os.remove(old)
    sources = gather(allow_fallback)
    print("changelog bullets → " +
          ", ".join(f"{s}:{len(v)}" for s, v in sources.items()))
    if no_llm:
        copy = sources
    elif any(sources.values()):
        copy = call_anthropic(sources)
    else:
        copy = {}
    # A store whose filtered bullets are empty gets NO copy — never let the model invent copy with no
    # source support (an iOS-less release must not yield an Apple note). This makes the empty case
    # independent of model behaviour; the workflow's own -s guard only catches an empty file, not a
    # hallucinated one.
    for store, bullets in sources.items():
        if not bullets:
            copy[store] = []
    for store in ("android", "apple"):
        lines = [l.strip() for l in copy.get(store, []) if l.strip()]
        if dry or no_llm:
            print(f"\n----- {store}.en.txt -----\n" + "\n".join(lines))
        if not dry:
            with open(os.path.join(OUT, f"{store}.en.txt"), "w", encoding="utf-8") as f:
                f.write("\n".join(lines))
            print(f"{store}: {len(lines)} lines -> out/{store}.en.txt")


if __name__ == "__main__":
    main()
