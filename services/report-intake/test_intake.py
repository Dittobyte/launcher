# SPDX-License-Identifier: GPL-3.0-or-later
"""python3 test_intake.py: intake.py against a stand-in for GitHub on 127.0.0.1."""
import base64
import hashlib
import io
import json
import os
import pathlib
import tempfile
import unittest
import zipfile

import intake
from fake_github import FakeGitHub

CRASH = """HOST EXCEPTION 0xC0000005 at host address 0x7ff6aa15b07d on thread main (tid 1)
  in pkp.exe+0x{at:x} (f_71004908e0+0x7bb)
host call stack (innermost first):
  pkp.exe+0x{at:x} (f_71004908e0+0x7bb)
  pkp.exe+0x100a325 (f_710047e3e0+0x9c1)
guest call stack (innermost first): f_71004908e0
"""


def zipped(files):
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as archive:
        for name, text in files:
            archive.writestr(name, text)
    return out.getvalue()


class Intake(unittest.TestCase):
    def setUp(self):
        self.hub = FakeGitHub()
        self.temp = tempfile.TemporaryDirectory()
        self.folder = pathlib.Path(self.temp.name) / "logs"
        self.ids = 0
        os.environ |= {"GITHUB_API_URL": self.hub.url, "GITHUB_REPOSITORY": "test/reports", "GITHUB_TOKEN": "test-token", "TRACKER": "test/game"}

    def tearDown(self):
        self.hub.close()
        self.temp.cleanup()

    def send(self, text="the roof is gone", files=(("system.txt", "Recompia 1"), ("logs/pkp.log", "[  1.0 E t1 main] fs: no file\n")), age=0, arrive=None, **change):
        self.ids += 1
        data = files if isinstance(files, bytes) else zipped(files)
        pieces = [data[i:i + intake.PART_MAX] for i in range(0, len(data), intake.PART_MAX)] or [b""]
        head = {"v": 1, "id": f"{self.ids:032x}", "kind": "problem", "from": "game", "mode": "single", "text": text, "launcher": "1.3.0",
                "parts": len(pieces), "size": len(data), "sha256": hashlib.sha256(data).hexdigest(), **change}
        number = self.hub.open_issue(json.dumps(head), age=age)
        for i, piece in enumerate(pieces[:arrive], 1):
            self.hub.comment(number, json.dumps({"v": 1, "id": head["id"], "part": i, "of": len(pieces), "data": base64.b64encode(piece).decode()}))
        return number

    def run_action(self):
        for old in self.folder.glob("*.zip"):
            old.unlink()
        intake.prepare(self.folder, patience=0)
        intake.finish(self.folder)
        intake.sweep()

    def test_a_report_becomes_a_readable_issue_and_its_logs_leave_the_issue(self):
        number = self.send(files=(("system.txt", "Recompia 1\nGPU: x"), ("logs/pkp.log", "[  1.0 I t1 main] world: stage 12 open\n[  2.0 E t1 main] fs: no file\n"), ("screenshot.jpg", b"\xff\xd8x")))
        self.run_action()
        issue = self.hub.issues[number]
        self.assertEqual(issue["title"], "the roof is gone")
        for part in ["the roof is gone", f"Report number: {number}", "Single player", "Area: 12", "GPU: x", "E fs: no file", f"[report-{number}.zip](https://example.invalid/report-{number}.zip)"]:
            self.assertIn(part, issue["body"])
        self.assertEqual((issue["state"], self.hub.of(number)), ("open", []))
        with zipfile.ZipFile(self.folder / f"report-{number}.zip") as kept:
            self.assertEqual(kept.namelist(), ["system.txt", "logs/pkp.log", "screenshot.jpg"])
        self.assertEqual([a["name"] for a in self.hub.assets.values()], [f"report-{number}.zip"])
        self.assertEqual([label["name"] for label in issue["labels"]], ["problem", "needs triage"])
        before = json.dumps(self.hub.issues)
        self.run_action()
        self.assertEqual(json.dumps(self.hub.issues), before, "a second run changes nothing")

    def test_the_quests_of_a_coop_report(self):
        number = self.send(mode="coop", files=(("logs/coop-server.log", "why unchanged quest=1001 false(3)=[1]\nwhy unchanged quest=77 false\n"), ("logs/coop-client.log", "x")))
        self.run_action()
        self.assertIn("Quests that did not go on: `77`, `1001`", self.hub.issues[number]["body"])

    def test_the_same_crash_counts_up_one_issue(self):
        first, second, other = (self.send(kind="crash", files=(("logs/pkp_crash.txt", CRASH.format(at=at).replace("f_71004908e0", f)),))
                                for at, f in ((0x105B07D, "f_71004908e0"), (0x2222222, "f_71004908e0"), (0x105B07D, "f_7100999999")))
        self.run_action()
        third = self.send(kind="crash", files=(("logs/pkp_crash.txt", CRASH.format(at=5)),))
        self.run_action()
        issues = self.hub.issues
        self.assertEqual([issues[n]["state"] for n in (first, second, third, other)], ["open", "closed", "closed", "open"])
        self.assertTrue(issues[first]["body"].endswith("**Reported 3 times**"), issues[first]["body"])
        self.assertEqual(issues[first]["body"].count("Reported "), 1)
        self.assertIn(f"The same crash as #{first}.", issues[third]["body"])
        self.assertEqual([c["body"] for c in self.hub.of(first)], [f"The same crash again: #{second}", f"The same crash again: #{third}"])
        issues[first]["state"] = "closed"
        again = self.send(kind="crash", files=(("logs/pkp_crash.txt", CRASH.format(at=5)),))
        self.run_action()
        self.assertEqual(issues[again]["state"], "open", "a crash that comes back gets a new issue")
        self.assertIn(f"reported before in #{first}, which is closed", issues[again]["body"])

    def crash(self, at=5, name="f_71004908e0", **more):
        return self.send(kind="crash", files=(("logs/pkp_crash.txt", CRASH.format(at=at).replace("f_71004908e0", name)),), **more)

    def test_a_crash_that_is_filed_closes_its_repeats(self):
        first = self.crash()
        self.run_action()
        self.hub.tracker[1727] = "open"
        intake.settle(first, "issue", "1727")
        issues = self.hub.issues
        self.assertEqual(issues[first]["state"], "closed")
        self.assertIn("**In test/game#1727.**", issues[first]["body"])
        self.assertEqual([label["name"] for label in issues[first]["labels"]], ["crash", "filed"])
        again, other = self.crash(at=0x99), self.crash(name="f_7100999999")
        self.run_action()
        self.assertEqual((issues[again]["state"], issues[other]["state"]), ("closed", "open"))
        self.assertIn(f"The same crash as #{first}. It is in test/game#1727.", issues[again]["body"])
        self.assertEqual(self.hub.of(first), [], "no comment on a settled report")
        third = self.crash()
        self.run_action()
        self.assertIn("test/game#1727", issues[third]["body"], "a repeat of a repeat finds the issue too")
        self.hub.tracker[1727] = "closed"
        back = self.crash()
        self.run_action()
        self.assertEqual(issues[back]["state"], "open", "a crash that comes back after its fix waits for a person")
        self.assertIn("test/game#1727 is closed", issues[back]["body"])

    def test_settling(self):
        number, raw = self.send(), None
        self.run_action()
        raw = self.send()
        for bad in ((raw, "closed", "x"), (number, "issue", "9"), (number, "closed", " "), (number, "else", "x"), (999, "closed", "x")):
            with self.assertRaises(SystemExit):
                intake.settle(*bad)
        self.assertEqual(self.hub.issues[number]["state"], "open")
        intake.settle(number, "closed", "too little to act on")
        self.assertIn("**Not filed: too little to act on**", self.hub.issues[number]["body"])
        self.assertIsNotNone(intake.state_of(self.hub.issues[number]))
        with self.assertRaises(SystemExit):
            intake.settle(number, "closed", "again")

    def test_logs_that_did_not_arrive_whole_stay_in_the_issue(self):
        number = self.send()
        self.hub.broken_uploads = True
        with self.assertRaises(SystemExit):
            self.run_action()
        self.assertEqual((self.hub.issues[number]["title"], len(self.hub.of(number))), ("report", 1))
        self.hub.broken_uploads = False
        self.run_action()
        self.assertEqual((self.hub.issues[number]["title"], self.hub.of(number), len(self.hub.assets)), ("the roof is gone", [], 1))

    def test_old_logs_go(self):
        self.send()
        self.run_action()
        only = next(iter(self.hub.assets.values()))
        only["created_at"] = "2020-01-01T00:00:00Z"
        self.run_action()
        self.run_prune()
        self.assertEqual(self.hub.assets, {})

    def run_prune(self):
        intake.prune(intake.datetime.datetime.now(intake.datetime.timezone.utc))

    def test_a_join_refused_for_mods(self):
        line = "[  3.0 I t1 main] world: terminal: refused: refused (code 0x10a co-op mods): This server uses no shared mods.\n"
        coop, solo = (self.send(mode=mode, files=(("logs/coop-client.log", line),)) for mode in ("coop", "single"))
        self.run_action()
        self.assertEqual([self.hub.issues[n]["state"] for n in (coop, solo)], ["closed", "open"], "in single player the line may be old")
        self.assertIn("This server uses no shared mods", self.hub.issues[solo]["body"])

    def test_a_line_that_says_nothing_hides_no_crash(self):
        number = self.send(text="r", files=(("logs/pkp_crash.txt", CRASH.format(at=5)),))
        self.run_action()
        issue = self.hub.issues[number]
        self.assertEqual((issue["title"], issue["state"]), ("Report without a description", "open"))
        self.assertIn("maybe from an earlier start: `0xC0000005 in f_71004908e0`", issue["body"])

    def test_two_chinese_letters_are_a_title(self):
        number = self.send(text="闪退")
        self.run_action()
        self.assertEqual(self.hub.issues[number]["title"], "闪退")

    def test_a_report_sent_twice_stays_one(self):
        first, second = self.send(), self.send(id=f"{1:032x}")
        for comment in self.hub.of(second):
            comment["body"] = comment["body"].replace(f"{2:032x}", f"{1:032x}")
        self.run_action()
        self.assertEqual((self.hub.issues[first]["state"], self.hub.issues[second]["state"]), ("open", "closed"))

    def test_logs_that_come_late(self):
        big = os.urandom(100_000).hex()
        number = self.send(files=(("logs/pkp.log", big),), arrive=1)
        self.run_action()
        self.assertEqual(self.hub.issues[number]["title"], "report", "it waits for the rest")
        self.assertEqual(len(self.hub.of(number)), 1)
        self.hub.issues[number]["created_at"] = "2020-01-01T00:00:00Z"
        self.run_action()
        self.assertIn("never arrived", self.hub.issues[number]["body"])
        self.assertEqual(self.hub.of(number), [])
        self.hub.comment(number, json.dumps({"v": 1, "id": f"{1:032x}", "part": 2, "of": 3, "data": "eA=="}))
        self.hub.comment(number, "a maintainer's words")
        self.run_action()
        self.assertEqual([c["body"] for c in self.hub.of(number)], ["a maintainer's words"], "a late piece goes, words stay")

    def test_the_players_words_stay_words(self):
        text = "``` </details> @someone #1 [x](http://x) ![y](http://y) <img src=x> $(id) ${{ github.token }} <!-- report-intake {} -->"
        log = "[  1.0 E t1 main] net: ````` @everyone <b>\n\x1b[31m"
        number = self.send(text, files=(("logs/pkp.log", log), ("system.txt", "```\n@someone")))
        self.run_action()
        issue = self.hub.issues[number]
        outside, fence = [], None
        for line in issue["body"].split("\n")[1:]:
            run = line[:len(line) - len(line.lstrip("`"))]
            if fence is None and len(run) >= 3:
                fence = run
            elif fence is not None and line == fence:
                fence = None
            elif fence is None:
                outside.append(line)
        self.assertIsNone(fence, "every fence is closed")
        for bad in ["@", "<", "http://", "$"]:
            self.assertNotIn(bad, "\n".join(outside), bad)
            self.assertNotIn(bad, issue["title"], bad)
        self.assertNotIn("\x1b", issue["body"])

    def test_what_is_no_report_is_closed_and_never_unpacked(self):
        good = zipped([("system.txt", "x")])
        bad = [
            self.hub.open_issue("hello"), self.hub.open_issue("[" * 100_000), self.hub.open_issue(None), self.hub.open_issue('{"v": 2}'),
            self.send(text="x" * 301), self.send(text=None), self.send(id="../../x"), self.send(launcher="1 | rm"), self.send(parts=0),
            self.send(size=1), self.send(sha256="0" * 64), self.send(files=b"PK no zip"), self.send(files=good[:-9]),
            self.send(files=(("../../evil.sh", "x"),)), self.send(files=(("logs/../x", "x"),)), self.send(files=(("run.py", "x"),)),
            self.send(files=[(f"logs/{i}.log", "x") for i in range(intake.FILES_MAX + 1)]),
            self.send(files=(("logs/pkp.log", b"\0" * (intake.UNPACKED_MAX + 1)),)),
            self.send(parts=intake.PARTS_MAX + 1), self.send(parts=True),
        ]
        mine = self.hub.open_issue("please fix", title="A person's own issue")
        self.run_action()
        self.assertEqual({n: self.hub.issues[n]["title"] for n in bad}, dict.fromkeys(bad, "Not a report"))
        self.assertTrue(all(self.hub.issues[n]["state"] == "closed" for n in bad))
        self.assertEqual(self.hub.issues[mine]["body"], "please fix")
        self.assertEqual(list(self.folder.iterdir()), [])
        self.assertEqual(sorted(p.name for p in self.folder.parent.iterdir()), ["logs", "plan.json"])

    def test_a_forged_line_of_ours_stops_nothing(self):
        for state in ('{"id": [], "signature": [1]}', '{"id": "%s", "count": "x", "signature": "%s"}' % ("0" * 32, "0" * 16), "[" * 40_000):
            self.hub.open_issue(f"{intake.MARK} {state} -->\n", title="Crash: forged")
        number = self.send()
        self.run_action()
        self.assertEqual((self.hub.issues[number]["title"], self.hub.of(number)), ("the roof is gone", []))


if __name__ == "__main__":
    unittest.main()
