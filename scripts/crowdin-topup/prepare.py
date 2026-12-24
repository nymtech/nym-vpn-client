#!/usr/bin/env python3
"""Read Crowdin and write the reviewer's inputs for each language (read-only; DeepL only for drafts):
  in/snap_765011_<L>.json  approved strings {sid: {src, identifier, text}}  (lookup corpus + glossary sweep)
  in/preview_<L>.json      untranslated text strings + DeepL drafts {pairs, held, meta, copy}
  in/qa_<L>.json           unapproved human translations to check {sid: {src, existing, author, provider, tid, ...}}
  in/plural_<L>.json       plural strings not fully approved {categories, strings}
  in/flags_<L>.json        what this run won't touch (ICU strings) and why
Usage: prepare.py   (languages from TOPUP_LANGS; TOPUP_DRY_RUN=1 skips DeepL: drafts are left empty)"""
import os
import re
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import DRY, IN, NYMINFRA, PID, api, dump, is_plural, langs, pageall, translatable, uid
from urlguard import enf_safe, whole_url

PH = lambda s: sorted(re.findall(r"\{[^}]*\}", s or ""))
PCT = lambda s: sorted(re.findall(r"%(?:\d+\$)?(?:lld|[sd@])", s or ""))
TAGRE = re.compile(r"</?[A-Za-z0-9][A-Za-z0-9_]*\s*/?>")
# Casing DeepL tends to break; enforced on drafts only (the reviewer still checks the result).
CASING = {"de": [(r"\be-?cash\b", "E-Cash"), (r"\bMixnet\b", "Mixnet")], "fr": [(r"\be-?cash\b", "e-cash"), (r"\bMixnet\b", "Mixnet")],
          "es-ES": [(r"\be-?cash\b", "eCash")], "pt-BR": [(r"\be-?cash\b", "e-cash")],
          "it": [(r"\be-?cash\b", "e-cash"), (r"\bMixnet\b", "Mixnet")], "ja": [(r"\bMixnet\b", "Mixnet"), (r"\be-?cash\b", "e-cash")]}
BATCH = 40


def repair_tags(src, out):
    so, to = TAGRE.findall(src), TAGRE.findall(out)
    if so == to:
        return out
    if len(so) == len(to):
        it = iter(so)
        return TAGRE.sub(lambda m: next(it), out)
    return None


def draft_ok(src, out):
    return out is not None and PH(src) == PH(out) and PCT(src) == PCT(out)


def prepare(L, S, glossary_ids):
    read_at = time.time()  # write.py skips strings a person touched after this
    T = {t["stringId"]: t for t in pageall(f"/projects/{PID}/languages/{L}/translations")}
    A = {a["stringId"] for a in pageall(f"/projects/{PID}/approvals", languageId=L)}

    dump({str(sid): {"src": S[sid]["text"], "identifier": S[sid].get("identifier"), "text": T[sid]["text"]}
          for sid in A if sid in S and sid in T and isinstance(S[sid].get("text"), str) and isinstance(T[sid].get("text"), str)},
         os.path.join(IN, f"snap_{PID}_{L}.json"))

    untr = [sid for sid, m in S.items() if sid not in T and translatable(m)]
    stale = [sid for sid in T if sid not in A and uid(T[sid]) == NYMINFRA and translatable(S.get(sid))]
    # The writer token may be a person's: their unapproved work is human work like anyone's. The pipeline never
    # leaves its own writes unapproved (held items aren't written), so no author is treated as 'ours'.
    human = [sid for sid in T if sid not in A and uid(T[sid]) != NYMINFRA and translatable(S.get(sid))]
    cand = sorted(set(untr) | set(stale))
    copy = [s for s in cand if whole_url(S[s]) and isinstance(S[s]["text"], str) and S[s]["text"].strip()]
    icu = [s for s in cand + human if S[s].get("isIcu")]
    # every plural, partly approved ones included: the completeness check below skips the fully approved
    plural = sorted({s for s in cand + human if is_plural(S[s])} |
                    {s for s, m in S.items() if is_plural(m) and translatable(m)})
    text = [s for s in cand if s not in copy and s not in icu and s not in plural and isinstance(S[s]["text"], str) and S[s]["text"].strip()]

    # pairs: one draft per unique source text
    uniq = sorted({S[s]["text"] for s in text})
    corpus = [T[s]["text"] for s in A if s in T and isinstance(T[s].get("text"), str) and uid(T[s]) != NYMINFRA]
    context = " ".join(corpus[:150])[:2400]
    pairs, held = {}, []
    if not DRY:
        from deepl import translate
        for i in range(0, len(uniq), BATCH):
            chunk = uniq[i:i + BATCH]
            for src, out in zip(chunk, translate(chunk, L, context, glossary_ids.get(L))):
                out = enf_safe(out, CASING.get(L, []))
                out = repair_tags(src, out) if draft_ok(src, out) else None
                if out is None:
                    held.append(src)
                else:
                    pairs[src] = out
    else:
        held = uniq  # no drafts in a dry run: the reviewer translates from the source
    meta = {}
    for s in text:
        meta.setdefault(S[s]["text"], []).append([s, S[s].get("identifier"), S[s].get("fileId"), (S[s].get("context") or "")[:200]])
    dump({"lang": L, "pairs": pairs, "held": held, "meta": meta, "copy": copy, "read_at": read_at}, os.path.join(IN, f"preview_{L}.json"))

    # unapproved human work: QA it (keep unless definitely wrong)
    qa = {}
    for s in human:
        if s in icu or s in plural or not isinstance(S[s]["text"], str) or not isinstance(T[s].get("text"), str):
            continue
        qa[str(s)] = {"src": S[s]["text"], "existing": T[s]["text"], "author": uid(T[s]), "provider": T[s].get("provider"),
                      "tid": T[s].get("translationId"), "identifier": S[s].get("identifier"), "file": S[s].get("fileId"),
                      "context": (S[s].get("context") or "")[:300]}
    dump(qa, os.path.join(IN, f"qa_{L}.json"))

    # plurals: every category the language needs, existing approved text kept
    cats = api("GET", f"/languages/{L}")[0]["data"]["pluralCategoryNames"]
    pl = {}
    for s in plural:
        if S[s].get("isIcu"):
            continue
        rows = pageall(f"/projects/{PID}/translations", stringId=s, languageId=L)
        ap = {a["translationId"] for a in pageall(f"/projects/{PID}/approvals", stringId=s, languageId=L)}
        existing = {}
        for r in sorted(rows, key=lambda r: r["id"] in ap):  # approved rows last, so they win
            c = r.get("pluralCategoryName")
            if c:
                existing[c] = {"text": r["text"], "approved": r["id"] in ap}
        if set(existing) >= set(cats) and all(existing[c]["approved"] for c in cats):
            continue
        pl[str(s)] = {"identifier": S[s].get("identifier"), "src": S[s]["text"], "existing": existing}
    dump({"lang": L, "categories": cats, "strings": pl}, os.path.join(IN, f"plural_{L}.json"))

    dump({"icu_not_handled": [[s, S[s].get("identifier")] for s in icu]}, os.path.join(IN, f"flags_{L}.json"))
    print(f"[{L}] approved={len(A)} untranslated={len(untr)} stale={len(stale)} -> text={len(text)} (unique {len(uniq)}, "
          f"drafted {len(pairs)}, no draft {len(held)}) copy={len(copy)} plural={len(pl)} icu={len(icu)} | human to QA={len(qa)}",
          flush=True)


def main():
    S = {m["id"]: m for m in pageall(f"/projects/{PID}/strings")}
    glossary_ids = {}
    if not DRY:
        from deepl import build_glossaries, delete_glossaries
        glossary_ids = build_glossaries()
    try:
        for L in langs():
            prepare(L, S, glossary_ids)
    finally:
        if glossary_ids:
            delete_glossaries(glossary_ids)


if __name__ == "__main__":
    main()
