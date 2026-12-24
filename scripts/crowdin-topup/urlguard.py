import re
# One source of truth for the URL/path/slug rule.
# Inline tokens to protect: http(s) URLs; absolute /paths; relative word/seg paths where a segment has a hyphen (slug).
URLRE=re.compile(r'(https?://[^\s)]+|/[a-z0-9]+(?:-[a-z0-9]+)*(?:/[a-z0-9]+(?:-[a-z0-9]+)*)*|(?<![\w/])[a-z0-9]+/[a-z0-9]+(?:-[a-z0-9]+)+(?:/[a-z0-9-]+)*)')
IDENT=re.compile(r'(_url\b|_link\b|url[-_]?title|\burl$|_slug\b|slug$|\.path\b|_path\b|path\.segment|segment)',re.I)
def is_slugpath(t):
    t=t.strip()
    return bool(re.match(r'^[a-z0-9]+(?:[-/][a-z0-9]+)+$',t)) and '/' in t and '-' in t  # e.g. blog/the-value-of-nym
def is_url_text(t):
    if not isinstance(t,str):return False
    t=t.strip()
    if re.match(r'^https?://',t):return True
    if re.match(r'^[\w-]+(\.[\w-]+)+(/\S*)?$',t) and ' ' not in t:return True   # domain or domain/path
    if re.match(r'^/[\w\-/]+$',t):return True                                    # absolute path
    if is_slugpath(t):return True                                               # relative slug path
    return False
def is_bareslug(t):
    return isinstance(t,str) and bool(re.match(r'^[a-z0-9]+(-[a-z0-9]+)+$',t.strip()))
def whole_url(m):
    """True => string is itself a URL/path/slug; must NOT be translated at all."""
    t=m.get('text')
    # an identifier like *_link also names visible link labels ("notification settings"): only a single
    # lowercase token (a slug or path segment) is taken as a URL on the identifier's word
    if IDENT.search((m.get('identifier') or '')+" "+(m.get('key') or '')) and isinstance(t,str) \
            and re.match(r'^[a-z0-9][a-z0-9._/-]*$',t.strip()):return True
    return is_url_text(t) or is_bareslug(t)
def xesc(s):
    """Escape XML metachars so tag_handling=xml never 400s on raw < & > in text/context."""
    return s.replace('&','&amp;').replace('<','&lt;').replace('>','&gt;') if isinstance(s,str) else s
def xunesc(s):
    return s.replace('&lt;','<').replace('&gt;','>').replace('&amp;','&') if isinstance(s,str) else s
def protect(text):
    """Escape XML metachars, then wrap inline URLs so DeepL (tag_handling=xml, ignore_tags=x) leaves them verbatim.
       Our <x>..</x> tags become the ONLY real markup; every other < & > is a safe entity."""
    return URLRE.sub(lambda m:f"<x>{m.group(0)}</x>",xesc(text))
def unprotect(text):
    return xunesc(text.replace("<x>","").replace("</x>",""))
def enf_safe(s,ENF):
    """Apply term-map enforcement ONLY outside URL tokens (so brand terms don't mangle slugs)."""
    parts=URLRE.split(s)
    out=[]
    for i,part in enumerate(parts):
        if i%2==1:out.append(part)          # URL token: untouched
        else:
            for p,r in ENF:part=re.sub(p,r,part,flags=re.I)
            out.append(part)
    return "".join(out)
def has_inline_url(text):
    return bool(URLRE.search(text)) if isinstance(text,str) else False
