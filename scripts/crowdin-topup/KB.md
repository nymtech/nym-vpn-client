# Nym Localization Knowledge Base (v2)

> Canonical reference for the `nym-crowdin-translate` skill. **v2 built 2026-07-31** from the Nym Style Guide, whitepaper + docs terminology, and the **full multilingual corpus — all locales × 3 projects** (nym.com 34k, NymVPN apps 3.3k, Help Center 5.2k strings; up to 18 locales). Term behaviour is now corpus-measured, not inferred. The full corpus-analysis evidence is held by the localization owner (Comms) and is not bundled here.
> Confidence tags: ◆ authoritative (Style Guide / corpus-proven ≥94% keep across all locales) · ◈ strong (corpus, some locales) · ◇ provisional (small sample / needs human ruling).
>
> **Cross-locale rule of thumb (v2):** brands hold Latin ~99–100% in **Latin-script locales** (fr, de, it, pt-BR, es, cs, hu, tr, vi). The **transliterating cluster — Persian, Russian, Ukrainian, Hindi, Bengali, Chinese Simplified** (± ja/ar) — is where do-not-translate breaks; state the keep-Latin rule most emphatically for them.
>
> **Locked terminology lives in the Crowdin glossary** (shared across Nym's projects; one rendering per term per locale, each concept with its meaning and the wrong sense to avoid). It is canonical: read it at run time, never copy it. Use this KB for the rules and rationale. The 2026-07-31 quality-baseline audit is held by the localization owner.

## A. Do-NOT-translate — keep verbatim in Latin script
Rationale: brand/protocol integrity + App Store exact-match indexing (transliterating breaks keyword indexing — Style Guide). **v2: corpus-measured across all locales** (median keep-rate; min-locale outliers named below).

◆ **Brand / product / protocol (Tier A — proven keep-Latin, median 99–100% all locales):** Nym (100/min98) · NymVPN (100/98) · NymConnect · Nyx (100/89) · mixFetch · Sphinx (100/78 hi) · Outfox · Loopix · zk-nym (100/97) · dVPN (99/88 zh) · WireGuard (100/94) · AmneziaWG (99/97) · Tor (100/99) · Web3 (100/87) · **Bitcoin** · **Ethereum** · **Monero** (new, 100/55 fa) · **Zcash** (new, 100/93 fa) · Privy · Stealth API Connect (feature name).
◆ **Token:** **$NYM** (always `$` prefix; never bare "NYM"; never "coin/currency"); NYM (token, when written without `$`); NYX (governance token). `$NYM` kept Latin even inside translated staking strings.
◆ **Acronyms / tech identifiers (proven keep-Latin):** VPN (100/94) · DNS (100/99) · IP · API (100/71 ar) · DPI · SURB · IPR · SOCKS5 (100/91) · QUIC (100/99) · USDT (100/100, perfect). Rule: keep the acronym Latin, **translate the surrounding noun** (e.g. "IP address" → IP stays, "address" translates; "IP address" phrase keep-rate is only 35% for exactly this reason — that's correct).
◆ **Casing (from Style Guide, keep exact even mid-target):** mixnet (lower) · NymVPN (one word, VPN caps) · zk-nym (lower) · mix nodes (two words, lower) · Wi-Fi · Web3 · Web 2.0 · SOCKS5 · a16z · LatAm.

⚠️ **Tier B — keep-Latin but transliterating locales break it; enforce keep-Latin explicitly + flag:**
- **mixnet** — **coined term → DO-NOT-TRANSLATE (keep Latin OR transliterate phonetically; never render the meaning).** Transliteration preserves the word and is fine (ru микснет · fa میکس‌نت · bn মিক্সনেট · hi मिक्सनेट). The **defect** is translating its *meaning* — `混合网络`/"mixed network" (zh, 431 strings), `змішана мережа` (uk). Chinese has no phonetic norm → keep Latin `mixnet`. ⚠️ **Source-synonym exception:** *"mix network"* is an accepted English synonym for the mixnet; when the **source** says "mix network" (not "mixnet"), translating it descriptively is faithful — judge by the source token (zh: 19 such strings are correct). Applies to the "Mixnet" element of NGM / Mixnet mode too (the descriptive words translate; the token doesn't).
- **Bitcoin** (fa 36 · uk 73 · ru 77 · zh 84) · **Ethereum** (zh 70 · fa 74) · **Wi-Fi** (fa 53 · ru 79) · **zk-nyms** plural (ru 54 · fa 77) · **Monero** (fa 55). Same transliterating cluster (fa/ru/uk/hi/bn/zh). For these locales, keeping Latin is a deliberate instruction, not a default.
- **Ledger** (median 40% kept) is read as the common noun "ledger" and translated; only keep Latin if the hardware-wallet **brand** is meant — flag when ambiguous.

## B. Technical-flag — translate, but with care + a locked rendering
These carry a precise Nym meaning and the corpus shows drift or concept-translation. Pick ONE rendering per locale, log it, reuse it, and flag on first use so the proofreader ratifies it.

| Term | Note for the translator |
|---|---|
| **mixnet / Mixnet mode** | **`mixnet` is do-not-translate (see §A) — keep Latin or transliterate, never render the meaning.** For "Mixnet mode": the "Mixnet" token follows §A, "mode" translates. "Mixnet mode" = app's **Anonymous mode** (dual naming). **Ruled:** localize "mode", keep "Mixnet" in every locale (fr « mode Mixnet », not « Mode privé »). |
| **Noise Generating Mixnet** | Proper product phrase (caps, no hyphen). "Noise" = cover traffic, not signal noise — don't calque literally. |
| **gateway** (entry/exit) | Concept, ~always translated (ar 0/2 kept). Distinguish entry vs exit. Lock a rendering. |
| **node / mix node** | Translated (ar 0/3). "mix node" is a role, not "mixed node". |
| **credential** | ⚠ Nym means the **anonymous zk-nym access token**, NOT a login/username/password. Corpus confirms most locales wrongly use the login sense (de Anmeldeinformationen, ru Учетные данные, tr Kimlik Bilgileri). **fa is the model rendering:** گواهی‌ اتصالِ ناشناس (anonymous-connection certificate) — mirror that intent per locale. |
| **zero-knowledge (zk)** | Translated ~always (ar 1/6 kept). Two senses (cryptographic vs architectural) — keep the intended one. |
| **hop / 2-hop / 5-hop** | Translated. Keep the number. In published copy use the branded mode names, not "2-hop/5-hop" (Style Guide). |
| **relay / cover traffic / packet mixing / metadata / unlinkability / unobservability / anonymity set** | Load-bearing concept words; translate accurately and consistently, never as filler. |
| **wallet** | Drifts (ar translated ~13/29). Lock one term (crypto wallet sense). |
| **subscription / plan** | Drifts. Note: in zh existing approved strings, "plans" was rendered as 订阅 (subscription) — mirror the established locale choice. |
| **Fast mode / Anonymous mode** | UI/marketing mode names. Keep consistent with the app's own strings for that locale. (Docs call these dVPN mode / Mixnet mode — same things; match the string's register.) |
| **token / staking / delegation / bonding / validator** | Tokenomics terms; translate consistently. "$NYM token" keeps `$NYM` Latin. |

## C. Pattern rules (deterministic — apply every time)
◆ **Keys / identifiers** (dotted `a.b.c`, `snake_case`, no spaces): target = source **verbatim** (Nym convention; keys are "translated" to themselves).
◆ **URLs, paths, slugs, link targets:** copied over **identical** — translate only the *visible* link text, never the target. nym.com internal links are relative (`/blog/<slug>`); leave the slug English. Corpus: URLs preserved 98.65%.
◆ ⚠️ **Never localize `paths.*` / URL-segment strings** — localized segments cause nym.com redirect loops (recurring P0). v2 corpus caught real localized slugs (e.g. vi `/blog/tinh-chinh-mixnet` for `/blog/mixnet-tuning`) — flag any slug that isn't verbatim English. These are hidden in Crowdin; if exposed, leave English + flag.
◆ **Placeholders `{var}` / `%s` / `%1$s` / `{{var}}`** and **ICU** `{count, plural/select, …}`: preserve variables + keywords + `#` exactly; translate only the branch text (and use the target's own plural categories, e.g. Arabic `one/two/few/many/other`). ⚠️ **v2 corpus measured a real defect: 208 strings drop/alter a placeholder** (~11% of all placeholder-bearing target cells, ~14% of non-empty translations) — this is the **#1 scripted self-check** in the skill: fail any string whose placeholder set differs from source.
◆ **Inline markup / markdown:** preserve `<tag>…</tag>` and `[text](target)` structure exactly; a missing `[` or flipped arrow breaks the link (seen in ar Features Page). Translate visible text only.
◆ **CMS render-hint labels are literal** — do not translate the label itself: `Quote:`, `Definition: [Term]`, `[Image: …]`. Translate the content, keep the label.
◆ **Char-limit ceilings** (hard): metatitle ≤65 (incl. `| Nym`), meta description ≤160. Target languages expand (DE +10–30%, HI/BN +30–50%, FA +20–35%) or shrink (ZH-Hans −50–70%) — budget accordingly.
◆ **Titles/headings = sentence case** (cap first word + proper nouns).

## D. Per-locale conventions
◆ **Punctuation overrides English house style — do NOT Anglicize** (Style Guide): Russian/Turkish use en-dash (not em-dash); Russian puts periods *outside* quotes; German quotes `„ "`; French `« »` (with spaces); Chinese Traditional `「 」`; Chinese Simplified full-width `，。：！？（）`, enumeration comma `、`.
◈ **Formality register (lock per locale):** zh-Hans → formal **您** (existing approved style); Arabic → formal register. Decide + record for each new locale (tu/vous, du/Sie, etc.).
◆ **App Store China (zh-Hans only):** avoid `翻墙`, `科学上网`, `审查`, `激进`; use legitimate-use alternatives (`加速器`, `网游`, `出国`, `跨境`). Not a constraint for zh-Hant.
◇ **Code-switching:** English tech terms often outrank transliterations in HI/AR/RU search — keep common tech terms Latin where natural.

## E. Voice & tone (match register in-language)
Principled, technically credible, human — "a privacy activist with a PhD." Confident, direct, no corporate buzzwords, no overclaims ("100% private", "unbreakable"), no hype ("revolutionary", "seamless"). Mission-driven; respects the reader. Use precise words: *privacy* (metadata) ≠ *security* ≠ *anonymous* (strongest — mixnet only).

## F. Core terminology glossary (English — for accurate concept translation)
(Background only. Per-locale renderings and rulings are in the Crowdin glossary, which wins on any conflict.)
(From whitepaper + docs; keep the concept, not the math.)
- **mixnet** — routes traffic through multiple relays, reordering + delaying packets so no observer links sender↔receiver.
- **Noise Generating Mixnet** — Nym's mixnet framed as constantly emitting dummy ("noise"=cover) packets to hide real activity.
- **mix node** — a node in a middle mixing layer; strips one encryption layer, adds a random delay, forwards; can't link input to output.
- **gateway (entry/exit)** — edge node; entry sees user IP not content, exit sees destination not user.
- **Sphinx packet** — fixed-size (2048-byte) encrypted packet; each hop decrypts only its own routing layer.
- **cover traffic** — constant dummy packets so observers can't tell when real communication happens (unobservability).
- **zk-nym** — zero-knowledge anonymous credential proving paid access without revealing identity; unlinkable, re-randomizable.
- **credential** — cryptographic token proving a right (paid access); here the zk-nym, NOT a login.
- **dVPN (decentralized VPN)** — a VPN run by many independent operators; no single party can log all traffic.
- **Fast mode** = dVPN mode (2-hop, WireGuard). **Anonymous mode** = Mixnet mode (5-hop, mixing + cover traffic).
- **hop** — one relay step. **relay** — a forwarding node (covers gateways + mix nodes).
- **validator** — Nyx-blockchain node operator in consensus / credential-signing quorum.
- **NYM token** — native token; bonded by operators, used for staking/rewards. **staking** — locking NYM to back a node + earn. **delegation** — staking toward someone else's node.
- **metadata** — the who/when/how-often/how-much around communication; Nym protects it even when content is encrypted.
- **unlinkability** — two actions can't be tied to one user. **unobservability** — can't even tell a user is communicating. **anonymity set** — the group one is indistinguishable from.
- **SURB** — single-use reply block: one-time anonymous return address. **WireGuard/AmneziaWG** — the VPN protocol / its censorship-resistant fork (keep Latin).

## G. Audit-confirmed anti-patterns (all-locale audit, 2026-07-31)
Real defects found across the live corpus (2026-07-31 all-locale audit; full reports held by the localization owner). Treat these as the "never do this" list for round-1 translation and as the proofreader's global checklist.
- **Never translate a placeholder's variable NAME.** Real breakage found: uk `{claimed}`→`{заявлена}`, `{{version}}`→`{{версія}}`; hi `{seconds}`→`{सेकंड}`; bn `{{{appName}}`. Translate visible text only; the app substitutes on the English token name.
- **The "NYM → New York" MT artifact** — the token `NYM` mistranslated as the city (ar/fa نيويورك). Classic MT tell; grep for it.
- **Brand mistranslation, not just transliteration** — Tor→洋葱网络 (zh), WireGuard→"Wirex" (es), Privy→プライベート/"privacidade"/"конфіденційне" (ja/pt/uk), Web3→Інтернет3 (uk), QUIC→ЦІНКА (uk), Coconut→नारियल "the fruit" (hi). Keep brands Latin (§A).
- **`credential` → login sense** in almost every locale (should be the zk-nym token; fa's گواهی‌ اتصالِ ناشناس is the model).
- **Localized blog slugs / identifiers** — tr localized **365** blog slugs (`/blog/what-is-telegram`→`/blog/telegram-nedir`); ru `/mixnet`; vi schema.org IDs (`ImageObject`,`WebSite`). Article slugs + schema identifiers stay English. *(Help-center locale path `/hc/en-us`→`/hc/<lang>` is the intended exception.)*
- **Translating a coined term's *meaning*** — `mixnet`→`混合网络` "mixed network" (zh, 431 strings), `mixnet`→`змішана мережа` (uk). Coined terms keep Latin or transliterate; never render the meaning (§A). **Source-token check:** if the source says *"mix network"* (an accepted synonym), the descriptive translation is faithful — the defect is only when the source says *"mixnet"*. QA must key off the **source** token, not the target string (zh: 431 defect vs 19 correct).
- **Register/formality drift within one locale** — de du/Sie, es tú/usted, pt o/a NymVPN gender. Lock one register per locale and hold it.
- **Wrong-string / English-left in changelogs & UI clusters** — whole strings mapped to the wrong source or left English (checkout/payment UI recurs in tr/pt/vi).
- **Per-locale audit scores (baseline):** strongest ru 83 · vi 81 · tr 77; weakest **ja 47 (largely MT, re-translate)**, it 57, ar 60, bn 62, uk 63. cs/hu/el ≈ untranslated backlog.

## Gaps / to refine
- ✅ **Full corpus done (v2, 2026-07-31):** all locales × 3 projects analyzed. Do-not-translate list, transliteration cluster, mixnet drift, and placeholder defect rate are now corpus-proven.
- NymVPN **litepaper** not yet mined (page is client-rendered — fetch via Chrome `get_page_text`).
- ✅ **Crowdin glossary seeded (2026-12-16):** core Nym, technology, brand and UI concepts imported from approved strings in every locale, with wrong-sense notes; translators confirm or correct it there.
- Still needed from the localization owner: **target-language list + proofreader per language**, whether **screenshots/in-context** exist, per-string **max-length** data. (The fr "Mode privé" question is ruled: « mode Mixnet ».)
- Per-locale **formality register** still set for only zh-Hans (您) + ar (formal); the rest is asked of each locale's translators.
