# SPDX-License-Identifier: GPL-3.0-or-later
"""python3 test_route.py: the launcher's own sender (its Rust test `the_whole_route`) sends to a stand-in for GitHub on 127.0.0.1, then
intake.py takes what arrived. Needs cargo."""
import os
import pathlib
import subprocess
import tempfile
import unittest
import zipfile

import intake
from fake_github import FakeGitHub

LAUNCHER = pathlib.Path(__file__).resolve().parents[2] / "launcher" / "src-tauri"


class Route(unittest.TestCase):
    def test_from_the_launcher_to_the_issue(self):
        hub = FakeGitHub()
        env = {k: v for k, v in os.environ.items() if k != "NXRT_FS_SAVE_DIR"} | {"REPORT_ROUTE_API": hub.url}
        subprocess.run(["cargo", "test", "-q", "the_whole_route", "--", "--ignored"], cwd=LAUNCHER, env=env, check=True)
        self.assertEqual(len(hub.issues), 3)
        os.environ |= {"GITHUB_API_URL": hub.url, "GITHUB_REPOSITORY": "test/reports", "GITHUB_TOKEN": "test-token", "LOGS_URL": "https://example.invalid/logs"}
        with tempfile.TemporaryDirectory() as temp:
            folder = pathlib.Path(temp) / "logs"
            intake.prepare(folder, patience=0)
            intake.finish(folder)
            first, crash, again = (hub.issues[n] for n in sorted(hub.issues))
            with zipfile.ZipFile(folder / f"report-{first['number']}.zip") as kept:
                self.assertEqual(sorted(kept.namelist()), ["logs/pkp.log", "logs/pkp_crash.txt", "screenshot.jpg", "system.txt"])
                self.assertIn(b"[lines left out here]", kept.read("logs/pkp.log"))
        self.assertIn("\U0001F600", first["body"])
        self.assertIn('E fs: "quoted" ```error``` @someone', first["body"])
        self.assertNotIn("Crash:", first["title"], "a crash report left from before does not make a line about something else a crash")
        self.assertEqual((crash["title"], crash["state"], again["state"]), ("Crash: it crashed", "open", "closed"))
        self.assertIn("**Reported 2 times**", crash["body"])
        self.assertEqual([c["body"] for c in hub.comments.values()], [f"The same crash again: #{again['number']}"])
        hub.close()


if __name__ == "__main__":
    unittest.main()
