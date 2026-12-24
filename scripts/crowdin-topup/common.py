"""Shared settings and Crowdin helpers for the release-cut translation top-up (NymVPN apps, Crowdin 765011).

Environment:
  CROWDIN_TOKEN       Crowdin API token (writes and approvals are attributed to its account)
  DEEPL_AUTH_KEY      DeepL Pro key (Pro endpoint)
  ANTHROPIC_API_KEY   reviewer model key; ANTHROPIC_WORKSPACE_ID only for org-scoped keys
  TOPUP_WORK          working folder for inputs/outputs (default: ./work next to this file)
  TOPUP_LANGS         comma-separated languages (default: all project languages below)
  TOPUP_DRY_RUN=1     read Crowdin only: no DeepL, no model, no writes
"""
import json
import os
import time
import urllib.error
import urllib.parse
import urllib.request

PID = 765011
GLOSSARY = 566170
NYMINFRA = 16895507  # old automation account: its unapproved suggestions are re-translated, never kept
BASE = "https://api.crowdin.com/api/v2"
LANGS = "ar bn de es-ES fa fr hi id it ja pt-BR ru tr uk vi zh-CN zh-TW zh-HK".split()

HERE = os.path.dirname(os.path.abspath(__file__))
WORK = os.environ.get("TOPUP_WORK", os.path.join(HERE, "work"))
IN, OUT = os.path.join(WORK, "in"), os.path.join(WORK, "out")
DRY = os.environ.get("TOPUP_DRY_RUN") == "1"


def langs():
    v = os.environ.get("TOPUP_LANGS", "").strip()
    return v.split(",") if v else list(LANGS)


def api(method, path, body=None, tries=6):
    """(json, None) on success, (error text, status) on a client error; retries 429/5xx and network errors."""
    if DRY and method != "GET":
        raise RuntimeError(f"dry run: refusing {method} {path}")
    for i in range(tries):
        data = json.dumps(body).encode() if body is not None else None
        r = urllib.request.Request(BASE + path, data=data, method=method,
                                   headers={"Authorization": "Bearer " + os.environ["CROWDIN_TOKEN"],
                                            "Content-Type": "application/json"})
        try:
            resp = urllib.request.urlopen(r, timeout=90)
            raw = resp.read()
            return (json.loads(raw) if raw else {}), None
        except urllib.error.HTTPError as e:
            if e.code in (429, 500, 502, 503, 504):
                time.sleep(2 + i * 3)
                continue
            return e.read().decode()[:300], e.code
        except Exception:
            time.sleep(2 + i)
    return None, 0


def pageall(path, **q):
    out, off = [], 0
    while True:
        d, err = api("GET", f"{path}?" + urllib.parse.urlencode(dict(q, limit=500, offset=off)))
        if err is not None or not isinstance(d, dict):
            raise RuntimeError(f"GET {path} failed: {err} {str(d)[:200]}")
        rows = [x["data"] for x in d.get("data", [])]
        out += rows
        if len(rows) < 500:
            return out
        off += 500


def uid(t):
    u = t.get("user")
    return u.get("id") if isinstance(u, dict) else u


def translatable(m):
    return bool(m) and not (m.get("isHidden") or m.get("isDuplicate")) and isinstance(m.get("text"), (str, dict))


def is_plural(m):
    t = m.get("text")
    return isinstance(t, dict) and any(k in t for k in ("zero", "one", "two", "few", "many", "other"))


def rd(p):
    with open(p, encoding="utf-8") as f:
        return f.read()


def js(p, default=None):
    if default is not None and not os.path.exists(p):
        return default
    with open(p, encoding="utf-8") as f:
        return json.load(f)


def dump(obj, p):
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p, "w", encoding="utf-8") as f:
        json.dump(obj, f, ensure_ascii=False, indent=1)


def held_from_reviewer(L, section):
    """Ids the reviewer held for a person (out/held_<L>.json). Never written, whatever the reviewed files say."""
    h = js(os.path.join(OUT, f"held_{L}.json"), [])
    if section == "pairs":
        return {x["source"] for x in h if x["section"] == "pairs"}
    if section == "plurals":
        return {x["id"].rsplit(":", 1)[0] for x in h if x["section"] == "plurals"}
    return {str(x["id"]) for x in h if x["section"] == section}
