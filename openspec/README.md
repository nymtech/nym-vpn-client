# OpenSpec specifications

This folder holds the [OpenSpec](https://github.com/Fission-AI/OpenSpec) specifications of NymVPN: the core Rust libraries and the daemon, and the apps for each platform.

| Path | Content |
|---|---|
| `specs/<spec>/spec.md` | One specification for each domain. A `## Purpose` section, then `## Requirements` with `### Requirement:` blocks and their `#### Scenario:` blocks, and optionally `## Decisions` with `### Decision:` blocks |
| `specs/INDEX.md` | The specifications grouped by concern, with a link to each requirement. Generated, never edited by hand |
| `config.yaml` | The context that the OpenSpec tools give to agents, and the spec naming rule |
| `ids.lock.json` | The highest number given in each id sequence, and the number and title of the last item numbered in each sequence |
| `scripts/` | The checks and tools below |

## Spec names

A spec folder is named `apps-<platform>-<name>` for an app on one platform (`tauri`, `apple`, `android`, `windows`), `apps-<name>` for an app concern on several platforms, and `core-<name>` for a shared library or a cross-cutting domain. `config.yaml` holds the rule as a pattern.

## Ids

Each requirement, scenario and decision title starts with its id:

```md
### Requirement: NYM-VPN-REQ-00480 — A single custom URL scheme is registered on every platform, with verified App Links on Android
#### Scenario: NYM-VPN-SCE-NNNNN — <title>
### Decision: NYM-VPN-DEC-NNNNN — <title>
```

An id is a prefix (`NYM-VPN-REQ`, `NYM-VPN-SCE` or `NYM-VPN-DEC`) and five digits, then a space, an em dash and a space, then the title. The three sequences are separate. Other tools address an item by its id, so the rules keep it stable:

| Rule | Detail |
|---|---|
| A number is given once | `scripts/check_ids.py assign` gives the next number above `ids.lock.json` and raises the lock. Never pick a number by hand. `assign` also writes the number and title of the last item it numbered (`REQ_last`, `SCE_last`, `DEC_last`), so two PRs that take the same numbers conflict in git unless their last numbered items have the same title |
| A number is never reused | A removed item retires its number. Gaps in a sequence are normal |
| A requirement keeps its number for the same subject | A reworded requirement, or one moved to another spec, keeps its number. A requirement whose subject changes is a removal and an addition, with a new number |
| A scenario keeps its number for the same case | A scenario whose case changes is a removal and an addition |
| Numbers are unique across all specs | Not only within one spec |

## Implementation lines

A requirement names the code that implements it, one line for each symbol, as `<symbol>::<file path>`:

```md
- **Implementation**: `Constants.appUrlScheme::nym-vpn-apple/ServicesMutual/Sources/Constants/Constants.swift`
```

When the code moves or is renamed, update the line in the same change. A requirement whose line names no existing code cannot be checked against the code.

## Change a specification

| Task | Steps |
|---|---|
| Add a requirement or scenario | Write the block with no id: `### Requirement: <title>`. Run `python3 openspec/scripts/check_ids.py assign`, then `python3 openspec/scripts/gen_index.py write`. Commit the spec, `ids.lock.json` and `INDEX.md` |
| Reword a requirement | Edit the text. Keep the id |
| Remove a requirement or scenario | Delete the block. Its number is retired. Run `gen_index.py write` |
| Resolve a conflict in `ids.lock.json` | Another PR numbered new items. Merge `develop` and keep develop's `ids.lock.json`. Remove the ids from your new headings, run `assign`, then `gen_index.py write` |
| Split a requirement | Keep the id on the part that keeps the subject. Write the other parts with no id and run `assign`. Move each scenario to the block whose claim it tests |

Each requirement states one claim: one condition and the behaviour it requires. Several MUST clauses that describe one action are one claim. Rationale belongs in a `### Decision:` block, not in the requirement.

## Checks

| Command | Fails on |
|---|---|
| `python3 openspec/scripts/check_ids.py check` | An item with no id or a malformed one, a number used twice, or a number above `ids.lock.json` |
| `python3 openspec/scripts/check_names.py check` | A spec folder name that does not match the naming rule |
| `python3 openspec/scripts/gen_index.py check` | An `INDEX.md` that does not match the specs |

The `ci-openspec` workflow runs the three checks on each pull request that changes `openspec/`. `scripts/hook_posttooluse.py` runs the same checks for an agent after each edit to a spec, and regenerates `INDEX.md`.

## Push to codex

codex is the archive that collects the specifications of each Nym repository. The push writes four paths into a codex checkout:

| Path in codex | Content |
|---|---|
| `openspec/nym-vpn-client/specs/` | Each `specs/<spec>/spec.md` as it is |
| `records/nym-vpn-client/openspec.jsonl` | One record for each requirement, with the id `nym-vpn-client/openspec/<number>`, for example `nym-vpn-client/openspec/NYM-VPN-REQ-00480` |
| `specifications/nym-vpn-client/` | A copy of `docs/specs/`, the specifications tree in the codex taxonomy (`codex/taxonomy/` in codex). The push checks it first, and `ci-openspec` checks it on each PR (`pnpm exec retrieval-openspec specs check --repo nym-vpn-client --root ../..` in `.github/indexer`) |
| `snippets/nym-vpn-client/manifest.json` | The repository name, its GitHub URL and its enforced list from `.nym-codex/manifest.json`, and the commit of HEAD |

The workflow `cd-codex-push` pushes on each merge to `develop` that changes `openspec/specs/`, `docs/specs/`, the manifest or the indexer package. It runs two commands in `.github/indexer`:

| Step | Command | What it does |
|---|---|---|
| Write | `pnpm run codex-push <absolute path of a codex checkout>` | Writes the four paths into a checkout of codex `main` |
| Publish | `pnpm exec retrieval-openspec publish --target <codex checkout> --repo nym-vpn-client` | Stops when this repository is not on the codex public list, or when codex holds a commit of it that is not an ancestor of HEAD. Otherwise it commits the four paths, pushes the branch `push/nym-vpn-client/<commit>`, waits for the codex checks, fast-forwards codex `main` and deletes the branch |

The workflow reads the secret `CODEX_PUSH_TOKEN`, which can write to codex and read its Actions runs. A push branch may change only the paths that `nym-vpn-client` owns in codex. To push again by hand, run the workflow from `develop` with a dispatch.

The push refuses uncommitted changes to `openspec/specs/`, `docs/specs/` or `.nym-codex/manifest.json`, and writes nothing when a requirement has no id or shares one, or when `docs/specs/` breaks the taxonomy. codex builds the records again from the specifications and fails when they differ. The `retrieval-openspec` command comes from the `@nymproject/retrieval-indexer` package, and its README describes the records.
