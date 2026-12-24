# NymVPN translation rule book (standing rules)

The one maintained file of standing rules for anyone translating or reviewing NymVPN strings in Crowdin: translators, the `nym-crowdin-translate` skill and the translation pipelines. Dated batch briefs add rules for their own batch only. **A new standing ruling goes here the day it's made**, with its date.

The shared copy is `nym-crowdin-translate/references/nym-translation-rulebook.md` in nym-ai. Pipeline copies must match it word for word.

## 1. Who decides what

1. **Word choices come from the Crowdin glossary** (Nym Glossary 566170). It overrides approved strings, earlier runs and your own preference. Where a concept has no term in your language yet, use the established live rendering. *(2026-12-16)*
2. **This rule book comes next**, then approved live strings, then your own judgement.
3. **Language questions belong to the native translators**, not to us. The Arabic, Bengali, Brazilian Portuguese, French, German, Hindi, Persian, Russian and Turkish translators have answered; their answers are in rule 13, the glossary and the locks. Still open: Russian "Mixnet mode" («режим Mixnet» or with «микснет»), and "mixnet" script and "Bridge transport" wording in Spanish, Ukrainian, Vietnamese and Chinese. Japanese, Italian and Indonesian have no translator: go by the glossary and established technical usage. Where a translator exists but hasn't answered, leave the live strings as they are: don't switch them either way. *(2026-12-24)*

## 2. Human translations

4. **Keep existing human text byte-for-byte unless it's definitely wrong.** Definitely wrong means one of these: a meaning error, a glossary violation, or a breach of a rule in this file. Taste never counts, and neither do whitespace-only edits such as NBSP to a space. *(2026-12-14)*
5. **When you correct one, change only the faulty part and give the reason.** The pipeline approves it and labels it for a person to check. *(2026-12-14)*
6. Don't touch a string that already has an approved human translation, except to apply a glossary change.

## 3. Product meaning

7. **Logs must never read as activity or traffic logs.** A no-logs VPN can't have a label that hints it records what people do online. Use the sense of "debug logs" or "app logs".
   - Persian: «گزارش‌های فعالیت» (activity logs) is wrong. Use «گزارش‌های اشکال‌زدایی».
   - Watch for the same slip in every language: "detailed", "activity", "history" or "record" next to "logs". *(2026-11-26)*
8. **"Credential" is the anonymous access credential (a zk-nym), never a login credential.** Use the glossary term; in Persian that's «گواهی اتصال ناشناس». *(2026-12-14)*
9. **"pin" means fixing a choice** (pin a bridge transport or a server). It's never a PIN code. *(2026-11-27)*
10. **"transport" (desktop/Apple) and "protocol" (Android) name the same setting.** Render them consistently. The option labels QUIC, TLS and SSH stay exactly as in the source. *(2026-11-27)*
11. **Mode names: translate "mode" and keep "Mixnet"** (« mode Mixnet », „Mixnet-Modus", «режим Mixnet», "Mixnet 模式"). Never translate its meaning (no 混合网络模式, no « Mode privé »). If the English source says "Anonymous mode", translate it as written. *(2026-12-17)*
12. **"Auto" means automatic**, as in "pick a server for me". It never means a car: 汽車 is wrong. *(2026-11-30)*

## 4. Register

13. **Keep each project's live register. Don't flip the register of existing strings unless the translator has ruled.** *(2026-12-22)*

    | Language | Apps (765011) | nym.com (773696) |
    |---|---|---|
    | French | vous | vous |
    | Russian | вы | вы |
    | German | du | du |
    | Brazilian Portuguese | você | você |
    | Hindi | आप | आप |
    | Turkish | siz | siz |
    | Simplified Chinese | 您 | 您 |
    | Arabic | neutral, modern MSA | neutral, modern MSA |
    | Persian | شما | شما |
    | Bengali | আপনি | আপনি |
    | Japanese | polite | polite |

## 5. Form

14. **Keep these in Latin script, as in the source:** brand and product names (NymVPN, Nym, WireGuard, AmneziaWG, dVPN, zk-nym, Google Play, Apple ID, Firefox, Sentry, Stripe) and protocol names (QUIC, TLS, SSH, DNS, VPN).
15. **A translation identical to the source can be correct.** Examples: DNS, QUIC, OK, QR, Bridge, and "Auto" in some languages. Keep it; don't force a translation to get past a check.
16. **Fragments of a split string are separate strings.** Translate each one on its own, keep its leading and trailing spaces, and never move words from one fragment into another or empty a fragment. If the pieces can't be joined grammatically, flag it for a person.
17. **Placeholders, %-codes, tags and line breaks must match the source exactly.**

## 6. UI text

From Nym's copywriting guide, the parts that apply to app strings. *(2026-12-17)*

18. **Short and direct.** Every word earns its place: no filler, no hedges ("some of", "really", "very"), no synonym pairs, no words the source doesn't need. Make the translation as short as natural phrasing in the language allows; app strings sit in buttons, rows and toasts.
19. **Keep each claim exactly as strong as the source.** "Can't" stays "can't", never "won't" or "doesn't". Don't add "100%", "completely", "the most" or any superlative. Don't weaken a claim either.
20. **Keep the tense honest.** Something the source calls coming, next or for now stays coming, next or for now. Never turn it into something already live.
21. **Keep the precise sense** of anonymous, private, secure, encrypted, zero-knowledge and decentralized. They aren't interchangeable; don't swap one for a nearby word.
22. **Speak to the user directly** ("you"), in the project's register (rule 13). No passive constructions where the source is active.
23. **Labels stay labels.** Buttons, toggles and row titles stay as short as the source: no added full stop or extra words. Use the same words the app uses on its other screens for the same thing (check approved strings).

## 7. App formatting

The apps render these characters, so they must come through intact. Rule 17 and the automatic checks cover placeholders, %-codes, tags and line breaks; these cover the rest. *(2026-12-17)*

24. **Placeholders are copied exactly and never translated:** `{name}`, `{{name}}`, `%1$s`, `%d`, `%@`, `%lld`. Positional ones (`%1$s`, `%2$s`) may move within the sentence to fit word order; the others keep their order.
25. **Line breaks stay exactly as in the source, in number and kind.** A real line break, a literal `\n` and the invisible line separator (U+2028) are different characters for different platforms; keep the same one. Don't add or remove a break to make a line fit.
26. **Markdown stays markdown.** `**bold**` keeps both pairs of asterisks around the translated words that carry the emphasis. In `[link text](https://…)` translate the link text and keep the URL unchanged.
27. **Leading bullets (•), emoji (⚠️, ℹ️) and the `&amp;` entity stay where they are.** Keep an emoji at the start if it's at the start.
28. **Use the language's own punctuation:** its quotation marks (« », „ ", 「 」), spacing before colons and question marks in French, its full stop and comma in Chinese and Japanese. Keep a trailing colon if the source has one, because a value follows it on screen. Keep the single ellipsis character (…), not three dots.
29. **Keep leading and trailing spaces exactly.** A space at the edge of a string usually means it joins another string on screen (rule 16).
