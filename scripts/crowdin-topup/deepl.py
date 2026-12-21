"""DeepL drafts with a glossary built from the Crowdin glossary for this run only (created at start, deleted at end).
Only concepts whose note says 'DeepL: yes' go in; keep-Latin concepts map term to itself."""
import json
import os
import time
import urllib.error
import urllib.parse
import urllib.request

from common import GLOSSARY, pageall
from urlguard import protect, unprotect, xesc

DLMAP = {"fr": "FR", "es-ES": "ES", "ar": "AR", "de": "DE", "it": "IT", "ja": "JA", "ru": "RU", "tr": "TR", "uk": "UK",
         "zh-CN": "ZH-HANS", "zh-TW": "ZH-HANT", "zh-HK": "ZH-HANT", "vi": "VI", "pt-BR": "PT-BR", "id": "ID",
         "fa": "FA", "bn": "BN", "hi": "HI"}
# The apps' live register (rule book rule 13). Not set = DeepL default.
FORMALITY = {"JA": "prefer_more", "DE": "prefer_less", "FR": "prefer_more", "ES": "prefer_less", "IT": "prefer_less",
             "PT-BR": "prefer_less", "RU": "prefer_less"}
GROUPS = {"Nym": {"ar": "ar", "de": "de", "es-ES": "es", "fr": "fr", "id": "id", "it": "it", "ja": "ja", "pt-BR": "pt",
                  "ru": "ru", "tr": "tr", "uk": "uk", "vi": "vi", "zh-CN": "zh"},
          "Nym zh-HK": {"zh-HK": "zh"}, "Nym zh-TW": {"zh-TW": "zh"}}


def _dl(path, method="GET", body=None, form=None):
    hdr = {"Authorization": "DeepL-Auth-Key " + os.environ["DEEPL_AUTH_KEY"]}
    if body is not None:
        data = json.dumps(body).encode(); hdr["Content-Type"] = "application/json"
    else:
        data = urllib.parse.urlencode(form).encode() if form is not None else None
    for i in range(6):
        r = urllib.request.Request("https://api.deepl.com" + path, data=data, method=method, headers=hdr)
        try:
            raw = urllib.request.urlopen(r, timeout=120).read()
            return json.loads(raw) if raw else {}
        except urllib.error.HTTPError as e:
            if e.code == 456:
                raise RuntimeError("DeepL quota exhausted")
            if e.code in (429, 500, 502, 503, 504, 529):
                time.sleep(3 + 3 * i); continue
            raise RuntimeError(f"DeepL {method} {path} -> {e.code} {e.read().decode()[:300]}")
        except urllib.error.URLError:
            time.sleep(3 + 3 * i)
    raise RuntimeError(f"DeepL {method} {path}: retries exhausted")


def build_glossaries():
    """{lang: glossary_id}. Raises if a glossary can't be built: no translating without it."""
    concepts = {c["id"]: c for c in pageall(f"/glossaries/{GLOSSARY}/concepts")}
    ok = {cid for cid, c in concepts.items() if "DeepL: yes" in (c.get("note") or "")}
    by = {}
    for t in pageall(f"/glossaries/{GLOSSARY}/terms"):
        if t["conceptId"] in ok:
            by.setdefault(t["conceptId"], {})[t["languageId"]] = t["text"].strip()
    clean = lambda s: " ".join(s.replace("\t", " ").split())
    out = {}
    try:
        _build(GROUPS, by, concepts, clean, out)
    except Exception:
        delete_glossaries(out)
        raise
    return out


def _build(GROUPS, by, concepts, clean, out):
    for name, group in GROUPS.items():
        dicts = []
        for L, tgt in group.items():
            seen, rows = set(), []
            for cid, m in by.items():
                src = clean(m.get("en", ""))
                if not src or src in seen:
                    continue
                dst = src if concepts[cid].get("translatable") is False else clean(m.get(L, ""))
                if dst:
                    seen.add(src); rows.append(f"{src}\t{dst}")
            dicts.append({"source_lang": "en", "target_lang": tgt, "entries": "\n".join(rows), "entries_format": "tsv"})
        g = _dl("/v3/glossaries", "POST", {"name": f"{name} (Crowdin {GLOSSARY}) CI {time.strftime('%Y-%m-%d %H:%M')}",
                                            "dictionaries": dicts})
        for L in group:
            out[L] = g["glossary_id"]


def delete_glossaries(ids):
    for gid in set(ids.values()):
        try:
            _dl(f"/v3/glossaries/{gid}", "DELETE")
        except RuntimeError as e:
            print(f"warning: could not delete DeepL glossary {gid}: {e}")


def translate(texts, L, context="", glossary_id=None):
    """Drafts for texts (same order). Markup is protected so DeepL leaves it alone."""
    DL = DLMAP[L]
    form = [("source_lang", "EN"), ("target_lang", DL), ("preserve_formatting", "1"),
            ("tag_handling", "xml"), ("ignore_tags", "x")]
    if DL in FORMALITY:
        form.append(("formality", FORMALITY[DL]))
    if glossary_id:
        form.append(("glossary_id", glossary_id))
    if context:
        form.append(("context", xesc(context)))
    form += [("text", protect(t)) for t in texts]
    d = _dl("/v2/translate", "POST", form=form)
    return [unprotect(t["text"]) for t in d["translations"]]
