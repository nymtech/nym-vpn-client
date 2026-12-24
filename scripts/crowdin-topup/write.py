#!/usr/bin/env python3
"""Write the reviewer's output to Crowdin 765011 (create + approve), per language.

  pairs    out/reviewed_<L>.json        {English source: translation} -> every string with that source (in/preview_<L>.json)
  copy     in/preview_<L>.json "copy"   whole-URL strings: the source is the translation
  plurals  out/plural_reviewed_<L>.json {sid: {category: text}}: a string is written whole or not at all
  qa       out/qa_reviewed_<L>.json     {sid: text}: unchanged human text is approved as it is; a correction is a new
                                         approved translation; sweep items (already approved) are written only if changed

Never written: anything in out/held_<L>.json, anything that fails a gate here (the same gates as the reviewer), and a
string a person changed or approved after prepare.py read it: each string's live state is re-read just before its write.
A plural that fails part-way is rolled back (this run's approvals and new translations for it are deleted). New translations get the label mt-unreviewed-<L> (proofreader queue)
and, if TOPUP_LABEL is set, that run label too. Report: out/write_<L>.json. Refuses to run with TOPUP_DRY_RUN=1.
"""
import collections
import datetime
import os
import sys
import threading
import urllib.parse
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import DRY, IN, NYMINFRA, OUT, PID, api, dump, held_from_reviewer, js, langs, pageall, uid
from guards import gate

WORKERS = 8
labels = {}


def label_id(title):
    if title not in labels:
        d, err = api("POST", f"/projects/{PID}/labels", {"title": title})
        if err is not None:
            raise RuntimeError(f"could not create label {title}: {err} {d}")
        labels[title] = d["data"]["id"]
    return labels[title]


def create(sid, L, text, category=None):
    """Translation id for text on sid (new, or the identical suggestion already there)."""
    body = {"stringId": sid, "languageId": L, "text": text}
    if category:
        body["pluralCategoryName"] = category
    d, err = api("POST", f"/projects/{PID}/translations", body)
    if err is None:
        return d["data"]["id"]
    if err == 400 and "uplicate" in str(d):
        rows = pageall(f"/projects/{PID}/translations", stringId=sid, languageId=L)
        return next((r["id"] for r in rows if r["text"] == text and r.get("pluralCategoryName") == category), None)
    return None


def approve(tid):
    """Approval id, or None if it failed."""
    d, err = api("POST", f"/projects/{PID}/approvals", {"translationId": tid})
    return d["data"]["id"] if err is None else None


def fresh(sid, L):
    """The string's live translations and the ids of the approved ones, read just before a write."""
    rows = pageall(f"/projects/{PID}/translations", stringId=sid, languageId=L)
    ap = {a["translationId"] for a in pageall(f"/projects/{PID}/approvals", stringId=sid, languageId=L)}
    return rows, ap


def touched_since(rows, read_at):
    """True if a person added a translation after prepare.py read the string (approved or not)."""
    def after(r):
        made = r.get("createdAt")
        return not made or datetime.datetime.fromisoformat(made.replace("Z", "+00:00")).timestamp() >= read_at
    return any(uid(r) != NYMINFRA and after(r) for r in rows)


def write_lang(L):
    res, lock, created, events = collections.Counter(), threading.Lock(), set(), []

    def note(kind, sid, detail=""):
        with lock:
            res[kind] += 1
            events.append([kind, sid, detail])

    def put(sid, text, src, section, category=None, kept_tid=None):
        """Gate, create (unless kept_tid), approve. Returns True if written."""
        codes = gate(section, src, text)
        if codes:
            note("held_gate", sid, ",".join(codes)); return False
        tid = kept_tid or create(sid, L, text, category)
        if not tid:
            note("failed_create", sid); return False
        if not kept_tid:
            with lock:
                created.add(sid)  # labelled even if the approval fails: it is machine text for the proofreaders
        if not approve(tid):
            note("failed_approve", sid); return False
        return True

    # ---- pairs + copy ----
    P = js(os.path.join(IN, f"preview_{L}.json"))
    R = js(os.path.join(OUT, f"reviewed_{L}.json"), {})
    read_at = P["read_at"]
    held = held_from_reviewer(L, "pairs")
    tasks = []
    for src, rows in P["meta"].items():
        if src in held:
            for r in rows: note("held_reviewer", r[0])
            continue
        if src not in R:
            for r in rows: note("no_review", r[0])
            continue
        tasks += [(r[0], R[src], src) for r in rows]
    copy = P.get("copy", [])

    def run_pair(t):
        sid, text, src = t
        rows, ap = fresh(sid, L)
        if ap:
            note("approved_meanwhile", sid); return
        if any(uid(r) != NYMINFRA for r in rows):  # a person translated it since prepare.py: that is QA's next run
            note("changed_meanwhile", sid); return
        if put(sid, text, src, "pairs"):
            note("pair_written", sid)

    with ThreadPoolExecutor(WORKERS) as ex:
        list(ex.map(run_pair, tasks))
    if copy:
        strings = {s["id"]: s for s in pageall(f"/projects/{PID}/strings")}
        for sid in copy:
            src = strings.get(sid, {}).get("text")
            if not isinstance(src, str):
                continue
            rows, ap = fresh(sid, L)
            if ap or any(uid(r) != NYMINFRA for r in rows):
                note("changed_meanwhile", sid); continue
            tid = create(sid, L, src)
            if not tid:
                note("failed_create", sid); continue
            created.add(sid)
            if approve(tid):
                note("url_copied", sid)
            else:
                note("failed_approve", sid)

    # ---- plurals: whole string or nothing ----
    PL = js(os.path.join(IN, f"plural_{L}.json"))
    PR = js(os.path.join(OUT, f"plural_reviewed_{L}.json"), {})
    for sid in held_from_reviewer(L, "plurals"):
        PR.pop(sid, None); note("held_reviewer", sid)
    for sid, cats in PR.items():
        s = int(sid)
        srcs = PL["strings"][sid]["src"]
        if set(cats) != set(PL["categories"]):
            note("held_incomplete_plural", s, ",".join(sorted(set(PL["categories"]) - set(cats)))); continue
        bad = {c: gate("plurals", srcs.get(c) or srcs["other"], t) for c, t in cats.items()}
        if any(bad.values()):
            note("held_gate", s, str({c: b for c, b in bad.items() if b})); continue
        rows, ap = fresh(s, L)
        # a person approved different text for a category since prepare.py: leave the whole plural to them
        was = {c: e["text"] for c, e in PL["strings"][sid].get("existing", {}).items() if e.get("approved")}
        now = {r.get("pluralCategoryName"): r["text"] for r in rows if r["id"] in ap}
        if any(was.get(c) != t and cats.get(c) != t for c, t in now.items()):
            note("approved_meanwhile", s); continue
        if touched_since(rows, read_at):
            note("changed_meanwhile", s); continue
        done, new_tids, new_aids, failed = [], [], [], None
        for c, text in cats.items():
            same = [r for r in rows if r.get("pluralCategoryName") == c and r["text"] == text]
            if any(r["id"] in ap for r in same):
                done.append(("plural_already", c)); continue
            tid = same[0]["id"] if same else create(s, L, text, c)
            if not tid:
                failed = ("failed_create", c); break
            if not same:
                new_tids.append(tid)
            aid = approve(tid)
            if not aid:
                failed = ("failed_approve", c); break
            new_aids.append(aid)
            done.append(("plural_kept" if same else "plural_written", c))
        if failed:
            # whole or nothing: undo this run's approvals and new translations for the string
            # (every deletion is attempted, even if an earlier one failed)
            undo = [f"approvals/{a}" for a in new_aids] + [f"translations/{t}" for t in new_tids]
            undone = all([api("DELETE", f"/projects/{PID}/{u}")[1] is None for u in undo])
            note(failed[0], s, failed[1])
            note("rolled_back_plural" if undone else "failed_rollback", s)
            if not undone:
                created.add(s)  # what is left is machine text: label it
            continue
        for kind, c in done:
            note(kind, s, c)
        if new_tids:
            created.add(s)

    # ---- qa: human work checked; sweep items ----
    Q = js(os.path.join(IN, f"qa_{L}.json"), {})
    SW = js(os.path.join(IN, f"sweep_{L}.json"), {})
    QR = js(os.path.join(OUT, f"qa_reviewed_{L}.json"), {})
    hq = held_from_reviewer(L, "qa")

    def run_qa(item):
        sid, text = item
        if sid in hq:
            note("held_reviewer", sid); return
        s = int(sid)
        rows, ap = fresh(s, L)
        if touched_since(rows, read_at):
            note("changed_meanwhile", s); return
        if sid in Q:
            q = Q[sid]
            if ap:
                note("approved_meanwhile", s); return
            if not any(r["id"] == q["tid"] and r["text"] == q["existing"] for r in rows):
                note("changed_meanwhile", s); return
            kept = text == q["existing"] and q.get("provider") != "tm"
            if put(s, text, q["src"], "qa", kept_tid=q["tid"] if kept else None):
                note("qa_kept" if text == q["existing"] else "qa_corrected", s)
        elif sid in SW:
            v = SW[sid]
            if text == v["existing"]:
                note("sweep_kept", s); return
            if {r["text"] for r in rows if r["id"] in ap} != {v["existing"]}:
                note("changed_meanwhile", s); return
            if put(s, text, v["src"], "qa"):
                note("sweep_updated", s, str(v.get("glossary_change")))
        else:
            note("unknown_id", sid)

    with ThreadPoolExecutor(WORKERS) as ex:
        list(ex.map(run_qa, QR.items()))

    # ---- labels ----
    ids, unlabelled = sorted(created), {}
    for title in [f"mt-unreviewed-{L}"] + ([os.environ["TOPUP_LABEL"]] if os.environ.get("TOPUP_LABEL") else []):
        if ids:
            lid = label_id(title)
            for i in range(0, len(ids), 100):
                chunk = ids[i:i + 100]
                d, err = api("POST", f"/projects/{PID}/labels/{lid}/strings", {"stringIds": chunk})
                if err is not None:
                    unlabelled.setdefault(title, []).extend(chunk)
                    note("failed_label", None, f"{title}: {err} {str(d)[:120]}")
    dump({"lang": L, "counts": dict(res), "labelled": len(ids), "unlabelled": unlabelled, "events": events},
         os.path.join(OUT, f"write_{L}.json"))
    print(f"[{L}] WRITE {dict(res)} labelled={len(ids)} unlabelled={ {k: len(v) for k, v in unlabelled.items()} }", flush=True)
    return res


def main():
    if DRY:
        sys.exit("TOPUP_DRY_RUN=1: write.py does not run in a dry run")
    labels.update({r["title"]: r["id"] for r in pageall(f"/projects/{PID}/labels")})
    failed = []
    for L in langs():
        if not os.path.exists(os.path.join(OUT, f"flags_{L}.json")):
            print(f"[{L}] skipped: no reviewer output", flush=True); failed.append(L); continue
        res = write_lang(L)
        if res["failed_create"] or res["failed_approve"] or res["failed_label"] or res["failed_rollback"]:
            failed.append(L)
    if failed:
        sys.exit(f"write incomplete for: {', '.join(failed)}")


if __name__ == "__main__":
    main()
