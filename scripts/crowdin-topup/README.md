# Crowdin top-up at release cut

When a `release/*` branch is cut, `.github/workflows/crowdin-topup.yml` brings the NymVPN apps' translations
(Crowdin project 765011, 18 languages) up to date: it fills in and approves what passes review, and holds the rest
for a person. One job per language. When every language has finished, it starts `crowdin-android-download`, so the
Android translations PRs include the top-up.

```
prepare.py ─→ fetch_glossary.py ─→ glossary_sweep.py ─→ reviewer.py ─→ write.py ─→ summary.py
 read Crowdin    glossary 566170      translators'          Claude:        create +      job summary
 DeepL drafts    for the reviewer     glossary changes      2 passes,      approve       + artifact
                                      → strings to update   guards, gates
```

## What it touches

- **Untranslated strings** (and old automation suggestions): DeepL draft, then reviewed.
- **Unapproved human translations**: checked, not re-translated. Kept byte-for-byte unless definitely wrong;
  a correction must give its reason.
- **Plurals**: every category the language needs, written whole or not at all.
- **Glossary changes**: when a translator changes a term in the Crowdin glossary, approved strings still using the
  old term are updated where they use it in that sense.
- **Not handled**: ICU strings (listed in `in/flags_<lang>.json`), store descriptions.

**Order at the cut:** when every language is done on a release branch, the workflow starts
`crowdin-android-download` for that branch, so the Android translations PRs (release branch and develop) include
the top-up. `cut-release-branch` no longer starts the download itself, and a manual download on a release branch
refuses until the top-up there has finished (`skip_topup_check` overrides).

## What protects the output

- The reviewer sees the rule book (`RULEBOOK.md`), the Crowdin glossary for its language, the latest batch briefs
  (`briefs/`), the background notes (`KB.md`) and earlier locked renderings (`locked/`). Its one tool searches the
  language's approved strings. It cannot write anywhere.
- `guards.py`, in code: human text is restored unless a reason is given; second-pass edits that span sibling strings
  are rejected; every item passes gates for placeholders, `%` formats, tags, newlines, edge spaces, brands, bold,
  link URLs, line separators, bullets, emoji and ellipses. A failure gets one retry, then is **held**:
  `out/held_<lang>.json`, never written.
- `write.py` re-runs the gates, skips anything a person approved or changed after `prepare.py` read it, and labels
  new translations `mt-unreviewed-<lang>` for the proofreaders (plus `ci-topup-<branch>`).

`RULEBOOK.md` and `KB.md` are copies of the files in the nym-ai `nym-crowdin-translate` skill. Change them there
first; `NYM_AI_DIR=<nym-ai checkout> python3 tests/test_topup.py` checks the copies match.

## Modes and secrets

Every run is a **dry run** unless the repository variable `CROWDIN_TOPUP_LIVE` is `true` (and a manual run's
`dry_run` box is unticked). A dry run reads Crowdin and builds every prompt, with no DeepL call, no model call and
no writes. It reports what a live run would cover.

The reviewer signs in to Anthropic by **workload identity federation**, not an API key: the job asks GitHub for a
short-lived identity token and the SDK exchanges it for an Anthropic token (refreshed during the run). The federation
rule only accepts runs on `release/*` branches of this repository, so a live run started by hand must be started on
the release branch.

| Name | Kind | Used for |
|---|---|---|
| `CROWDIN_TOPUP_TOKEN` | secret | Crowdin account that writes and approves: a personal access token with no expiry (dry runs fall back to `CROWDIN_PERSONAL_TOKEN`) |
| `DEEPL_AUTH_KEY` | secret | DeepL Pro drafts (already used by the store notes) |
| `ANTHROPIC_ORGANIZATION_ID` | variable | Anthropic organization |
| `ANTHROPIC_WIF_RELEASE_RULE_ID` | variable | federation rule for release branches (`fdrl_…`), shared with the changelog workflows |
| `ANTHROPIC_WIF_SERVICE_ACCOUNT_ID` | variable | service account the rule maps to (`svac_…`) |
| `ANTHROPIC_WIF_WORKSPACE_ID` | variable | workspace (`wrkspc_…`), needed if the rule covers more than one |
| `CROWDIN_TOPUP_LIVE` | variable | `true` turns live runs on |

A live run without `CROWDIN_TOPUP_TOKEN` or the rule and organization ids falls back to a dry run, with a warning.

## Run it by hand

Manual runs: **Actions → crowdin-topup → Run workflow** (languages optional). Locally:

```
cd scripts/crowdin-topup
pip install -r requirements.txt
export CROWDIN_TOKEN=… TOPUP_DRY_RUN=1 TOPUP_LANGS=de,fa   # live locally: ANTHROPIC_API_KEY or `ant auth login`
python3 prepare.py && python3 fetch_glossary.py 765011 "$TOPUP_LANGS" && python3 glossary_sweep.py 765011 "$TOPUP_LANGS" && python3 reviewer.py && python3 summary.py
```

Files land in `work/` (ignored by git). Offline tests: `python3 tests/test_topup.py`.

`state/glossary_566170.json` is the glossary baseline the sweep compares against. After a glossary change has gone
through a live run, refresh it with `glossary_sweep.py 765011 <langs> --save-state` and commit it. Until then the
sweep re-checks the same change, which finds nothing once the strings are updated.
