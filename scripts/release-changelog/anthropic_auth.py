"""Anthropic sign-in for the changelog scripts.

In GitHub Actions, with `permissions: id-token: write` and ANTHROPIC_FEDERATION_RULE_ID set, the job signs in by
workload identity federation: GitHub's identity token is exchanged for a short-lived Anthropic token, so no API key
is stored. Otherwise (local runs, or a workflow whose rule id isn't set yet) ANTHROPIC_API_KEY is used.

Env (federation): ANTHROPIC_FEDERATION_RULE_ID, ANTHROPIC_ORGANIZATION_ID, ANTHROPIC_SERVICE_ACCOUNT_ID (optional),
ANTHROPIC_WORKSPACE_ID (optional; the token is tied to that workspace).
"""
import json
import os
import time
import urllib.error
import urllib.parse
import urllib.request

AUDIENCE = "https://api.anthropic.com"
_cached = {"token": None, "expires": 0.0}


class AuthError(RuntimeError):
    pass


def federated():
    return bool(os.environ.get("ANTHROPIC_FEDERATION_RULE_ID"))


def configured():
    return federated() or bool(os.environ.get("ANTHROPIC_API_KEY"))


def _post_json(url, body=None, headers=None):
    data = json.dumps(body).encode("utf-8") if body is not None else None
    req = urllib.request.Request(url, data=data, headers={"content-type": "application/json", **(headers or {})})
    with urllib.request.urlopen(req, timeout=30) as resp:
        return json.load(resp)


def _federated_token():
    if _cached["token"] and time.time() < _cached["expires"] - 60:
        return _cached["token"]
    url, req_token = os.environ.get("ACTIONS_ID_TOKEN_REQUEST_URL"), os.environ.get("ACTIONS_ID_TOKEN_REQUEST_TOKEN")
    if not url or not req_token:
        raise AuthError("no GitHub identity token: the job needs `permissions: id-token: write`")
    if not os.environ.get("ANTHROPIC_ORGANIZATION_ID"):
        raise AuthError("ANTHROPIC_ORGANIZATION_ID is not set")
    sep = "&" if "?" in url else "?"
    try:
        jwt = _post_json(f"{url}{sep}audience={urllib.parse.quote(AUDIENCE, safe='')}",
                         headers={"Authorization": f"Bearer {req_token}"})["value"]
        body = {"grant_type": "urn:ietf:params:oauth:grant-type:jwt-bearer", "assertion": jwt,
                "federation_rule_id": os.environ["ANTHROPIC_FEDERATION_RULE_ID"],
                "organization_id": os.environ["ANTHROPIC_ORGANIZATION_ID"]}
        for field, env in (("service_account_id", "ANTHROPIC_SERVICE_ACCOUNT_ID"),
                           ("workspace_id", "ANTHROPIC_WORKSPACE_ID")):
            if os.environ.get(env):
                body[field] = os.environ[env]
        got = _post_json(f"{AUDIENCE}/v1/oauth/token", body)
    except urllib.error.HTTPError as e:
        try:
            err = json.loads(e.read().decode("utf-8", "replace")).get("error") or {}
        except (ValueError, AttributeError, OSError):
            err = {}
        raise AuthError(f"federated sign-in failed: HTTP {e.code} {err.get('message') or e.reason}"[:300]) from e
    except (urllib.error.URLError, TimeoutError, KeyError, ValueError) as e:
        raise AuthError(f"federated sign-in failed: {e}"[:300]) from e
    _cached["token"] = got["access_token"]
    _cached["expires"] = time.time() + float(got.get("expires_in") or 600)
    return _cached["token"]


def headers():
    """Headers for POST /v1/messages. Raises AuthError if no sign-in is possible."""
    base = {"anthropic-version": "2023-06-01", "content-type": "application/json"}
    if federated():
        return {**base, "authorization": f"Bearer {_federated_token()}"}
    if os.environ.get("ANTHROPIC_API_KEY"):
        return {**base, "x-api-key": os.environ["ANTHROPIC_API_KEY"]}
    raise AuthError("no Anthropic sign-in: set ANTHROPIC_FEDERATION_RULE_ID (CI) or ANTHROPIC_API_KEY")
