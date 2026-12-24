#!/usr/bin/env python3
"""Glossary-change sweep (2026-12-17): carry translators' glossary corrections into live strings.

Compares the live Crowdin glossary 566170 with the state saved at the last run. For every term a translator changed
(old rendering -> new) it finds approved strings in that language whose English source uses the concept and whose
translation still contains the old rendering. Those become `qa` items for the reviewer (sweep_<L>.json, same shape as
qa_<L>.json plus a `glossary_change` field): the reviewer updates a string only where it uses the term in that sense,
and the guards (human text kept unless a reason is given) still apply. Newly added terms are reported only.

Read-only: nothing is written to Crowdin here. The writer approves + labels what the reviewer changes.

Usage:
  CROWDIN_TOKEN=... glossary_sweep.py <pid> <lang,lang,...> [--save-state]
    needs snap_<pid>_<L>.json (approved strings; prepare.py) in IN
    --save-state: record the live glossary as the new baseline (state/glossary_566170.json; commit it when it changes)
  First run (no state file): saves the baseline and sweeps nothing.
"""
import json, os, re, sys, urllib.request

API = "https://api.crowdin.com/api/v2"
GLOSSARY = 566170
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from common import IN  # noqa: E402
SNAPDIR = IN
STATE = os.environ.get("GLOSSARY_STATE", os.path.join(HERE, "state", f"glossary_{GLOSSARY}.json"))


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


def live_state():
    """{conceptId: {"en": [...], "langs": {L: [texts]}, "short": bool}}"""
    concepts = {c["id"]: c for c in pageall(f"/glossaries/{GLOSSARY}/concepts")}
    st = {}
    for t in pageall(f"/glossaries/{GLOSSARY}/terms"):
        c = st.setdefault(str(t["conceptId"]), {"en": [], "langs": {}, "short": False})
        if t["languageId"] == "en": c["en"].append(t["text"])
        else: c["langs"].setdefault(t["languageId"], []).append(t["text"])
    for cid, c in st.items():
        note = (concepts.get(int(cid)) or {}).get("note") or ""
        c["short"] = "short UI word" in note  # On/Off/Next...: match whole labels only
    return st


def diff(old, new, L):
    """Changes for language L: [(cid, en_terms, short, removed, added)]."""
    out = []
    for cid, c in new.items():
        o = set((old.get(cid) or {}).get("langs", {}).get(L, []))
        n = set(c["langs"].get(L, []))
        if o != n and c["en"]:
            out.append((cid, c["en"], c["short"], sorted(o - n), sorted(n - o)))
    return out


def uses_concept(src, en_terms, short):
    s = src.strip()
    for e in en_terms:
        if short:
            if re.sub(r"[.:…!]+$", "", s).lower() == e.lower(): return True
        elif re.search(r"(?<![A-Za-z])" + re.escape(e) + r"(?![A-Za-z])", src, re.I):
            return True
    return False


def sweep(snap, changes):
    """Returns (qa_items, added_report)."""
    qa, added = {}, []
    for cid, en, short, removed, new_terms in changes:
        if not removed:  # a term was added where there was none: report, don't touch strings
            added.append({"concept": cid, "en": en, "new": new_terms}); continue
        for sid, v in snap.items():
            t = v["text"]
            if not uses_concept(v["src"], en, short): continue
            # a new term that contains the removed one (Protokoll -> Transportprotokoll) is not a use of the old one
            t_old = t
            for n in new_terms:
                if any(r and r.lower() in n.lower() for r in removed):
                    t_old = re.sub(re.escape(n), " ", t_old, flags=re.I)
            hit = [r for r in removed if r and r.lower() in t_old.lower()]
            if not hit: continue
            # already uses the new term, outside the removed one (Nachweis inside Berechtigungsnachweis is no proof)
            rest = t_old
            for r in hit:
                rest = re.sub(re.escape(r), " ", rest, flags=re.I)
            if any(n.lower() in rest.lower() for n in new_terms): continue
            item = qa.setdefault(sid, {"src": v["src"], "existing": t, "author": "", "identifier": v.get("identifier"),
                                       "context": "", "glossary_change": []})
            item["glossary_change"].append({"en": en[0], "old": hit[0], "new": new_terms[0] if new_terms else None})
    return qa, added


def main(pid, langs, save):
    new = live_state()
    if not os.path.exists(STATE):
        os.makedirs(os.path.dirname(STATE), exist_ok=True)
        json.dump(new, open(STATE, "w"), ensure_ascii=False)
        print(f"no previous state: baseline saved ({len(new)} concepts); nothing to sweep"); return
    old = json.load(open(STATE))
    for L in langs:
        changes = diff(old, new, L)
        snap_p = os.path.join(SNAPDIR, f"snap_{pid}_{L}.json")
        if changes and not os.path.exists(snap_p): raise SystemExit(f"missing {snap_p}")
        qa, added = sweep(json.load(open(snap_p)) if changes else {}, changes)
        json.dump(qa, open(os.path.join(IN, f"sweep_{L}.json"), "w"), ensure_ascii=False, indent=1)
        print(f"{L}: {len(changes)} glossary changes, {len(qa)} strings to review, {len(added)} new terms (report only)")
        for a in added: print(f"   new term: {a['en'][0]} -> {a['new']}")
    if save:
        # advance the baseline only for the languages swept here: other languages keep their pending changes
        merged = {}
        for cid, c in new.items():
            o = old.get(cid) or {}
            lg = {k: v for k, v in (o.get("langs") or {}).items() if k not in langs}
            lg.update({k: v for k, v in c["langs"].items() if k in langs})
            merged[cid] = dict(c, langs=lg)
        json.dump(merged, open(STATE, "w"), ensure_ascii=False); print(f"state saved for {', '.join(langs)}")


if __name__ == "__main__":
    a = [x for x in sys.argv[1:] if not x.startswith("--")]
    main(a[0], a[1].split(","), "--save-state" in sys.argv)
