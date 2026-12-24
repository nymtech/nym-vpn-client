#!/usr/bin/env python3
"""Offline tests: no API key, no network. Cases are real failures from the 2026-12-16 reviewer bake-off.
Run: python3 scripts/crowdin-topup/tests/test_topup.py"""
import importlib
import json
import os
import shutil
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
PKG = os.path.dirname(HERE)
FIX = os.path.join(HERE, "fixtures")
sys.path.insert(0, PKG)
from guards import gate, guard_human, guard_cross_segment, gate_retry_hold, group_of  # noqa: E402


def fresh(work, dry=False):
    """Reload common + reviewer against a temp work folder."""
    os.environ["TOPUP_WORK"] = work
    os.environ["TOPUP_DRY_RUN"] = "1" if dry else "0"
    import common
    importlib.reload(common)
    import reviewer
    return importlib.reload(reviewer)


class Gates(unittest.TestCase):
    def test_blank_fragment_fails(self):
        self.assertIn("EMPTY", gate("qa", "Post-quantum", " "))

    def test_edge_space_pairs(self):
        self.assertIn("EDGE_SPACE", gate("pairs", "Connect ", "Verbinden"))

    def test_placeholder_and_brand(self):
        self.assertIn("PLACEHOLDER", gate("pairs", "Hi {name}", "Hallo"))
        self.assertIn("BRAND:NymVPN", gate("pairs", "Open NymVPN", "Öffne die App"))

    def test_app_formatting(self):
        self.assertIn("BOLD", gate("pairs", "**Note:** read", "Hinweis: lesen"))
        self.assertIn("LINK_URL", gate("pairs", "See [terms](https://nym.com/terms)", "Siehe [AGB](https://nym.com/de/terms)"))
        self.assertIn("LINE_SEP", gate("pairs", "A B", "A B"))
        self.assertIn("BULLET", gate("pairs", "• One", "Eins"))
        self.assertIn("EMOJI", gate("pairs", "Done 🎉", "Fertig"))
        self.assertIn("ELLIPSIS", gate("pairs", "Loading…", "Laden..."))

    def test_identity_allowed(self):
        self.assertEqual(gate("pairs", "DNS", "DNS"), [])


class HumanText(unittest.TestCase):
    def test_nbsp_only_change_restored(self):
        t, note = guard_human("1 приложение", "1 приложение", "")
        self.assertEqual(t, "1 приложение"); self.assertTrue(note)

    def test_change_without_reason_restored(self):
        t, note = guard_human("alt", "neu", "")
        self.assertEqual(t, "alt"); self.assertTrue(note)

    def test_change_with_reason_kept(self):
        self.assertEqual(guard_human("alt", "neu", "wrong meaning")[0], "neu")


class CrossSegment(unittest.TestCase):
    def test_split_strings_rejected(self):
        c = [{"section": "qa", "id": "1", "text": "a b"}, {"section": "qa", "id": "2", "text": " "}]
        ident = {("qa", "1"): "onboarding26.title1", ("qa", "2"): "onboarding26.title2"}
        kept, rejected = guard_cross_segment(c, lambda s, i: ident.get((s, i)))
        self.assertEqual(kept, []); self.assertEqual(len(rejected), 2)

    def test_group_of(self):
        self.assertEqual(group_of("onboarding26.title1"), group_of("onboarding26.title2"))


class RetryHold(unittest.TestCase):
    def test_still_failing_is_held_not_written(self):
        texts, held = gate_retry_hold({("pairs", "p1"): "Hallo"}, {("pairs", "p1"): "Hi {name}"}, lambda f: {})
        self.assertEqual(texts, {}); self.assertIn(("pairs", "p1"), held)

    def test_fixed_on_retry(self):
        texts, held = gate_retry_hold({("pairs", "p1"): "Hallo"}, {("pairs", "p1"): "Hi {name}"},
                                      lambda f: {("pairs", "p1"): "Hallo {name}"})
        self.assertEqual(held, {}); self.assertEqual(texts[("pairs", "p1")], "Hallo {name}")


class Pipeline(unittest.TestCase):
    """reviewer.main('fa') on trimmed bake-off inputs, model stubbed."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        inp = os.path.join(self.tmp, "in")
        shutil.copytree(FIX, inp)
        json.dump([], open(os.path.join(inp, "glossary_fa.json"), "w"))

    def tearDown(self):
        shutil.rmtree(self.tmp)
        os.environ.pop("TOPUP_DRY_RUN", None)

    def test_guards_wired(self):
        reviewer = fresh(self.tmp)
        P, PL, Q, srcs, items, plur, qa = reviewer.build("fa")
        broken = plur[0]["id"]; broken_sid = broken.rsplit(":", 1)[0]
        victim = next(i for i in Q if i not in ("597558", "597556", "597584", "597588"))
        calls = []

        def fake_run(messages, schema, rows, usage):
            calls.append(list(schema["properties"]))
            if "pairs" in schema["properties"]:
                return {"pairs": [{"id": it["id"], "text": it["deepl_draft"] or it["source"]} for it in items],
                        "plurals": [{"id": it["id"], "text": "" if it["id"] == broken else it["source"] + " fa",
                                     "changed_reason": ""} for it in plur],
                        "qa": [{"id": it["id"], "text": it["existing"], "changed_reason": ""} for it in qa], "flags": []}
            if "corrections" in schema["properties"]:  # the real bake-off cross-segment move + a reasonless edit
                return {"corrections": [
                    {"section": "qa", "id": "597558", "text": "امنیت پساکوانتومی", "reason": "join"},
                    {"section": "qa", "id": "597556", "text": " ", "reason": "join"},
                    {"section": "qa", "id": victim, "text": "متن دیگر", "reason": ""}]}
            return {"fixes": []}

        reviewer.run = fake_run
        reviewer.main("fa")
        out = os.path.join(self.tmp, "out")
        q = json.load(open(os.path.join(out, "qa_reviewed_fa.json")))
        # the cross-segment pass-2 edit is rejected and both fragments are held for a person, not approved
        held = {(h["section"], h["id"]): h for h in json.load(open(os.path.join(out, "held_fa.json")))}
        for i in ("597558", "597556"):
            self.assertNotIn(i, q)
            self.assertEqual(held[("qa", i)]["codes"], ["CROSS_SEGMENT_PASS2"])
        self.assertEqual(q[victim], Q[victim]["existing"])
        self.assertLessEqual(calls.count(["fixes"]), 1)
        pr = json.load(open(os.path.join(out, "plural_reviewed_fa.json")))
        self.assertNotIn(broken_sid, pr)  # whole plural string held

        # the writer's view of the same held file
        import common
        self.assertIn(broken_sid, common.held_from_reviewer("fa", "plurals"))

    def test_dry_run_calls_no_model(self):
        reviewer = fresh(self.tmp, dry=True)
        reviewer.run = lambda *a, **k: self.fail("model called in a dry run")
        reviewer.main("fa")
        d = json.load(open(os.path.join(self.tmp, "out", "dryrun_fa.json")))
        self.assertEqual(d["qa"], 16); self.assertGreater(d["system_words"], 3000)

    def test_dry_run_refuses_writes(self):
        fresh(self.tmp, dry=True)
        import common
        with self.assertRaises(RuntimeError):
            common.api("POST", "/projects/765011/translations", {})
        import write
        importlib.reload(write)
        with self.assertRaises(SystemExit):
            write.main()


class Sweep(unittest.TestCase):
    def setUp(self):
        import glossary_sweep as g
        self.g = g
        self.old = {"1": {"en": ["Kill switch"], "langs": {"de": ["Killswitch"]}, "short": False},
                    "3": {"en": ["Next"], "langs": {}, "short": True}}
        self.new = {"1": {"en": ["Kill switch"], "langs": {"de": ["Kill-Switch"]}, "short": False},
                    "3": {"en": ["Next"], "langs": {"de": ["Weiter"]}, "short": True}}
        self.snap = {"10": {"src": "Turn on the kill switch", "text": "Killswitch einschalten", "identifier": "a.b"},
                     "11": {"src": "Kill switch", "text": "Kill-Switch", "identifier": "a.c"},
                     "13": {"src": "Next", "text": "Nächste", "identifier": "a.e"}}

    def test_changed_term_found_added_term_reported(self):
        qa, added = self.g.sweep(self.snap, self.g.diff(self.old, self.new, "de"))
        self.assertEqual(sorted(qa), ["10"])
        self.assertEqual([a["en"][0] for a in added], ["Next"])

    def test_short_labels_match_whole_label_only(self):
        self.assertTrue(self.g.uses_concept("Off", ["Off"], True))
        self.assertFalse(self.g.uses_concept("Turn off the VPN", ["Off"], True))


class Prompt(unittest.TestCase):
    def test_rulebook_and_kb_loaded(self):
        reviewer = fresh(tempfile.mkdtemp())
        for must in ("=== RULE BOOK", "## 6. UI text", "## 7.", "گزارش‌های اشکال‌زدایی", "汽車", "=== NYM LOCALIZATION KB"):
            self.assertIn(must, reviewer.SYSTEM)

    @unittest.skipUnless(os.environ.get("NYM_AI_DIR"), "set NYM_AI_DIR to a nym-ai checkout to compare the shared copies")
    def test_matches_shared_copies(self):
        ref = os.path.join(os.environ["NYM_AI_DIR"], ".claude/skills/nym-crowdin-translate/references")
        for local, shared in (("RULEBOOK.md", "nym-translation-rulebook.md"), ("KB.md", "nym-localization-kb.md")):
            self.assertEqual(open(os.path.join(PKG, local)).read(), open(os.path.join(ref, shared)).read(), local)



class ReviewFixes(unittest.TestCase):
    def test_edge_space_and_brands_in_every_section(self):
        self.assertIn("EDGE_SPACE", gate("qa", " security", "Sicherheit"))
        self.assertIn("EDGE_SPACE", gate("plurals", "%d apps ", "%d Apps"))
        self.assertIn("BRAND:Nym", gate("qa", "connect Nym support.", "kontaktiere den Support."))

    def test_link_label_is_not_a_url(self):
        from urlguard import whole_url
        self.assertFalse(whole_url({"identifier": "node_families_description_link", "text": "notification settings"}))
        self.assertTrue(whole_url({"identifier": "pricing_slug", "text": "pricing"}))
        self.assertTrue(whole_url({"identifier": "x", "text": "https://nym.com/pricing"}))

    def test_sweep_new_term_inside_removed_term(self):
        import glossary_sweep as g
        snap = {"1": {"src": "Your credential", "text": "Dein Berechtigungsnachweis"}}
        qa, _ = g.sweep(snap, [("c", ["credential"], False, ["Berechtigungsnachweis"], ["Nachweis"])])
        self.assertIn("1", qa)
        snap = {"1": {"src": "Your credential", "text": "Dein Nachweis"}}
        qa, _ = g.sweep(snap, [("c", ["credential"], False, ["Berechtigungsnachweis"], ["Nachweis"])])
        self.assertNotIn("1", qa)

    def test_sweep_removed_term_inside_new_term(self):
        import glossary_sweep as g
        change = [("c", ["transport"], False, ["Protokoll"], ["Transportprotokoll"])]
        snap = {"1": {"src": "Bridge transport", "text": "Transportprotokoll"},
                "2": {"src": "Bridge transport", "text": "Bridge-Protokoll"}}
        self.assertEqual(sorted(g.sweep(snap, change)[0]), ["2"])


class Writer(unittest.TestCase):
    """write.py against a fake Crowdin."""
    OLD, NEW = "2026-01-01T00:00:00+00:00", "2026-01-03T00:00:00+00:00"
    READ_AT = 1767312000  # 2026-01-02

    def run_writer(self, rows, approved=None, fail=lambda m, p, b: False, plurals=None, qa=None, qa_out=None):
        import tempfile
        from unittest import mock
        import write
        tmp = tempfile.mkdtemp(); files = {
            "preview_de": {"meta": {}, "copy": [], "read_at": self.READ_AT},
            "plural_de": {"categories": ["one", "other"], "strings": {
                k: {"src": {"one": "%d app", "other": "%d apps"}, "existing": {}} for k in (plurals or {})}},
            "plural_reviewed_de": plurals or {}, "qa_de": qa or {}, "qa_reviewed_de": qa_out or {}, "held_de": []}
        for n, d in files.items():
            with open(os.path.join(tmp, n + ".json"), "w") as f: json.dump(d, f)
        log, ids = [], iter(range(1000, 2000))

        def pageall(path, **q):
            if path.endswith("/translations"): return rows.get(q["stringId"], [])
            return [{"translationId": t} for t in (approved or {}).get(q["stringId"], [])]

        def api(method, path, body=None):
            log.append((method, path.split("765011/")[1]))
            return ("no", 500) if fail(method, path, body) else ({"data": {"id": next(ids)}}, None)
        with mock.patch.multiple(write, IN=tmp, OUT=tmp, pageall=pageall, api=api,
                                 held_from_reviewer=lambda L, s: set()):
            return write.write_lang("de"), log

    def row(self, i, text, when, **k):
        return dict({"id": i, "text": text, "user": {"id": 999}, "createdAt": when}, **k)

    def test_newer_human_suggestion_is_left_alone(self):
        q = {"5": {"src": "Settings", "existing": "Einstellungen", "tid": 50}}
        old = self.row(50, "Einstellungen", self.OLD)
        res, log = self.run_writer({5: [old]}, qa=q, qa_out={"5": "Einstellungen"})
        self.assertEqual(res["qa_kept"], 1)
        res, log = self.run_writer({5: [old, self.row(51, "Optionen", self.NEW)]}, qa=q, qa_out={"5": "Einstellungen"})
        self.assertEqual((res["changed_meanwhile"], log), (1, []))

    def test_plural_with_newer_human_suggestion_is_skipped(self):
        res, log = self.run_writer({3: [self.row(30, "%d Programme", self.NEW, pluralCategoryName="other")]},
                                   plurals={"3": {"one": "%d App", "other": "%d Apps"}})
        self.assertEqual((res["changed_meanwhile"], log), (1, []))

    def test_rollback_attempts_every_deletion(self):
        def fail(m, p, b):
            return (m == "POST" and (b or {}).get("pluralCategoryName") == "other") or (m == "DELETE" and "approvals" in p)
        res, log = self.run_writer({}, plurals={"3": {"one": "%d App", "other": "%d Apps"}}, fail=fail)
        self.assertEqual(res["failed_rollback"], 1)
        self.assertEqual([p.split("/")[0] for m, p in log if m == "DELETE"], ["approvals", "translations"])


if __name__ == "__main__":
    unittest.main(verbosity=1)
