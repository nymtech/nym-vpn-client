"""Code guards for the CI translation reviewer (2026-12-17).

The bake-off (bakeoff-1216/BAKEOFF-RESULT.md) showed three things prompt rules can't be trusted with:
  A. Existing human text must come back byte-for-byte unless the reviewer gives a reason for a change.
     Whitespace-only edits (e.g. NBSP -> space, the ru plural case) are never a reason.
  B. Split-string fragments can't be blanked or have words moved between sibling segments
     (the fa onboarding26 case: pass 2 moved words across segments and blanked others to " ").
  C. A gate failure goes back to the reviewer once; if it still fails it is HELD for a human, never force-passed.

Everything here is pure (no network), so it is tested offline in test_guards.py.
"""
import re
import unicodedata

# ---------- gates (item-level, same checks as validate_reviewed.py + validate_extra.py) ----------
PH2 = lambda s: sorted(re.findall(r'\{\{?[^}]*\}?\}', s or ""))
PCT = lambda s: sorted(re.findall(r'%(?:\d+\$)?(?:lld|[sd@])', s or ""))
TAG = lambda s: re.findall(r'</?[A-Za-z0-9][A-Za-z0-9_]*\s*/?>', s or "")
# Identity translations that are correct (product/protocol names, the DNS pill...). Never gate a correct
# identical-to-source translation: add to this list rather than force a translation.
LINKS = lambda s: sorted(re.findall(r'\]\((https?://[^)\s]+)\)', s or ""))
EMOJI = lambda s: sorted(re.findall(r'[\U0001F300-\U0001FAFF\u2600-\u27BF]', s or ""))
EQ_OK = {"Code", "Adaptive", "Auto", "QR", "OK", "DNS", "QUIC", "TLS", "SSH", "Exit IP", "Bridge",
         "%d app", "%d apps", "%lld app", "%lld apps", "dVPN", "AmneziaWG"}
BRANDS = ["NymVPN", "Nym", "WireGuard", "AmneziaWG", "dVPN", "zk-nym", "Google Play", "Apple ID", "Sentry",
          "Stripe", "QUIC", "TLS", "SSH", "DNS", "VPN", "legal@nym.com"]


def gate(section, src, t):
    """Return a list of gate codes for one item (empty = passes)."""
    if not isinstance(t, str) or not t.strip():
        return ["EMPTY"] if (src or "").strip() else []
    bad = []
    if PH2(src) != PH2(t): bad.append("PLACEHOLDER")
    if PCT(src) != PCT(t): bad.append("PERCENT")
    if TAG(src) != TAG(t): bad.append("TAG")
    if src.count("\n") != t.count("\n") or src.count("\\n") != t.count("\\n"): bad.append("NEWLINE")
    if section == "pairs":  # validate_reviewed.py: edge whitespace must match the source exactly
        if (src[:1].isspace(), src[-1:].isspace()) != (t[:1].isspace(), t[-1:].isspace()): bad.append("EDGE_SPACE")
    elif t != t.strip() and src == src.strip():  # validate_extra.py: no edge whitespace the source doesn't have
        bad.append("EDGE_SPACE")
    if t.strip() == src.strip() and src.strip() not in EQ_OK: bad.append("UNTRANSLATED")
    if "&amp;" in src and "&amp;" not in t: bad.append("ENTITY")
    # app formatting (rule book §7)
    if src.count("**") != t.count("**"): bad.append("BOLD")
    if LINKS(src) != LINKS(t): bad.append("LINK_URL")
    if src.count("\u2028") != t.count("\u2028"): bad.append("LINE_SEP")
    if src.lstrip().startswith("•") != t.lstrip().startswith("•") or src.count("•") != t.count("•"): bad.append("BULLET")
    if EMOJI(src) != EMOJI(t): bad.append("EMOJI")
    if "…" in src and "..." in t and "…" not in t: bad.append("ELLIPSIS")
    if section == "pairs":
        bad += [f"BRAND:{b}" for b in BRANDS if b in src and b not in t]
    return bad


# ---------- guard A: human text ----------
def _ws_norm(s):
    s = unicodedata.normalize("NFC", s or "")
    return re.sub(r"\s+", " ", s.replace(" ", " ").replace(" ", " ").replace("​", "")).strip()


def guard_human(existing, proposed, reason):
    """Decide the text for an item that already has a human translation.
    Returns (text, note) where note is None when nothing was overridden."""
    if existing is None or proposed == existing:
        return proposed, None
    if _ws_norm(existing) == _ws_norm(proposed):
        return existing, "restored: whitespace-only change to human text"
    if not (reason or "").strip():
        return existing, "restored: change to human text without a reason"
    return proposed, None


# ---------- guard B: split-string fragments ----------
def group_of(identifier):
    """Sibling group of a string key: its identifier minus the last dotted segment
    (onboarding26.mixnet.hops / onboarding26.mixnet.noise -> onboarding26.mixnet)."""
    if not identifier or "." not in identifier:
        return None
    return identifier.rsplit(".", 1)[0]


def guard_cross_segment(corrections, ident_of):
    """corrections: list of dicts with 'section' and 'id' (one pass's edits).
    Edits touching 2+ siblings of one group are treated as a cross-segment move: all of them are rejected.
    Returns (kept, rejected)."""
    groups = {}
    for c in corrections:
        g = group_of(ident_of(c["section"], c["id"]))
        if g: groups.setdefault(g, []).append(c)
    multi = {id(c) for cs in groups.values() if len(cs) > 1 for c in cs}
    return [c for c in corrections if id(c) not in multi], [c for c in corrections if id(c) in multi]


# ---------- guard C: gate, retry once, hold ----------
def gate_all(texts, srcs):
    """texts/srcs: {(section, id): str}. Returns {(section, id): [codes]} for failures only."""
    return {k: g for k in srcs for g in [gate(k[0], srcs[k], texts.get(k))] if g}


def gate_retry_hold(texts, srcs, retry_fn):
    """Gate everything; send failures to retry_fn once ({key: codes} -> {key: new_text});
    re-gate; anything still failing is removed from texts and returned as held.
    Returns (texts, held) where held = {key: {"codes": [...], "text": last_text}}."""
    fails = gate_all(texts, srcs)
    if fails:
        fixed = retry_fn(fails) or {}
        for k, t in fixed.items():
            if k in fails: texts[k] = t
        fails = gate_all(texts, srcs)
    held = {k: {"codes": c, "text": texts.pop(k, None)} for k, c in fails.items()}
    return texts, held
