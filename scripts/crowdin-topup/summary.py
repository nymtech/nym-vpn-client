#!/usr/bin/env python3
"""Markdown summary of a run (for $GITHUB_STEP_SUMMARY): per language, what was found, reviewed, held and written."""
import glob
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import DRY, IN, OUT, js, langs


def row(L):
    pv = js(os.path.join(IN, f"preview_{L}.json"), {})
    if not pv:
        return f"| {L} | not prepared | | | | |"
    todo = f"{len(pv.get('meta', {}))} texts, {len(js(os.path.join(IN, f'plural_{L}.json'), {}).get('strings', {}))} plurals, " \
           f"{len(js(os.path.join(IN, f'qa_{L}.json'), {}))} to check, {len(js(os.path.join(IN, f'sweep_{L}.json'), {}))} glossary changes"
    if DRY:
        d = js(os.path.join(OUT, f"dryrun_{L}.json"), {})
        return f"| {L} | {todo} | dry run | | | {d.get('system_words', '')} words of rules |"
    f = js(os.path.join(OUT, f"flags_{L}.json"), {})
    held = js(os.path.join(OUT, f"held_{L}.json"), [])
    w = js(os.path.join(OUT, f"write_{L}.json"), {})
    u = js(os.path.join(OUT, f"usage_{L}.json"), {})
    c = w.get("counts", {})
    written = sum(v for k, v in c.items() if k.endswith(("_written", "_corrected", "_updated", "_kept", "copied")))
    problems = {k: v for k, v in c.items() if k.startswith(("held", "failed", "changed_meanwhile", "no_review"))}
    return (f"| {L} | {todo} | {len(f.get('flags', []))} flags, {len(f.get('pass2_corrections', []))} QA corrections | "
            f"{len(held)} | {written} {problems or ''} | ${u.get('usd', '')} |")


def main():
    mode = "DRY RUN: read Crowdin only, no DeepL, no model, no writes" if DRY else "LIVE"
    print(f"## Crowdin top-up (765011): {mode}\n")
    print("| lang | found | reviewer | held for a person | written | cost |\n|---|---|---|---|---|---|")
    for L in langs():
        print(row(L))
    if not DRY:
        print("\nHeld items and proofreader flags are in the `crowdin-topup` artifact (out/held_<lang>.json, "
              "out/flags_<lang>.json). New translations carry the Crowdin label mt-unreviewed-<lang>.")
    if not glob.glob(os.path.join(IN, "flags_*.json")):
        print("\nNo inputs found: prepare.py did not run.")


if __name__ == "__main__":
    main()
