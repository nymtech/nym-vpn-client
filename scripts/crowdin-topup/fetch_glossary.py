#!/usr/bin/env python3
"""Export the Crowdin glossaries assigned to a project into IN/glossary_<L>.json for the reviewer (read-only).
The Nym Glossary 566170 is canonical; the apps glossary 557257 (Auto, NymVPN) is assigned to 765011 too.
Usage: CROWDIN_TOKEN=... fetch_glossary.py <project_id> <lang>[,<lang>...] [<lang> ...]"""
import json, os, sys, urllib.error, urllib.request

API = "https://api.crowdin.com/api/v2"
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import IN  # noqa: E402


def get(path):
    r = urllib.request.Request(API + path, headers={"Authorization": "Bearer " + os.environ["CROWDIN_TOKEN"]})
    return json.load(urllib.request.urlopen(r, timeout=90))


def pageall(path):
    out, off = [], 0
    while True:
        d = get(f"{path}{'&' if '?' in path else '?'}limit=500&offset={off}")["data"]
        out += [x["data"] for x in d]
        if len(d) < 500: return out
        off += 500


def main(pid, langs):
    gids = get(f"/projects/{pid}")["data"]["assignedGlossaries"]
    os.makedirs(IN, exist_ok=True)
    for L in langs:
        rows = []
        for g in gids:
            try:
                concepts = {c["id"]: c for c in pageall(f"/glossaries/{g}/concepts")}
            except urllib.error.HTTPError as e:
                if g == 566170: raise  # the canonical glossary is required
                print(f"  warning: glossary {g} not readable with this token ({e.code}); skipped", file=sys.stderr); continue
            terms = pageall(f"/glossaries/{g}/terms?languageId=en") + pageall(f"/glossaries/{g}/terms?languageId={L}")
            by = {}
            for t in terms:
                by.setdefault(t["conceptId"], {"en": [], "tl": []})["en" if t["languageId"] == "en" else "tl"].append(t["text"])
            for cid, v in by.items():
                if not v["en"]: continue
                c = concepts.get(cid, {})
                rows.append({"glossary": g, "concept": cid, "en": " / ".join(v["en"]), "terms": v["tl"],
                             "definition": c.get("definition") or "", "note": c.get("note") or "",
                             "translatable": c.get("translatable", True)})
        rows.sort(key=lambda r: r["en"].lower())
        json.dump(rows, open(os.path.join(IN, f"glossary_{L}.json"), "w"), ensure_ascii=False, indent=1)
        print(f"{L}: {len(rows)} concepts, {sum(1 for r in rows if r['terms'])} with a {L} term")


if __name__ == "__main__":
    main(sys.argv[1], [L for a in sys.argv[2:] for L in a.split(",") if L])
