# Report intake

"Report a bug" in the launcher and in the game (F1) needs no server. As with the mod ratings, the launcher opens an issue with a token
from its build, and a script (`intake.py`) does the rest:

1. The launcher opens an issue titled `report` with the player's line, and adds the logs as one to four comments. It keeps a report it
   cannot send and tries again for 14 days. The issue's number is the player's report number.
2. `intake.py` checks everything, attaches the logs to a release of the reports repository for 90 days (a real file, linked from the issue),
   deletes the comments that carried them, and writes the issue a person reads: the player's line, versions, system, single player or co-op, area, quests that did not
   go on, the last errors.
3. It closes what is known: a crash that has an open report, a crash whose report was filed as a Recompia issue that is still open (with the
   link), a report sent twice, and a co-op join the server refused because of shared mods. Everything else gets the label **needs triage**.
4. A person files or closes the rest: `intake.py settle <report> issue <n>` or `intake.py settle <report> closed "<reason>"`. This closes the
   report with a link to the issue, and later reports of the same crash then close by themselves. Do not judge a report by its line alone:
   one that said only "error" held a clear crash. The public issue gets facts from the logs; the player's words and logs stay private.

`.github/workflows/report-intake.yml` of **this** repository runs it every 20 minutes. It is here because Actions are free in a public
repository; in the private reports repository they count against the organisation's budget. Its log shows report numbers only.

Without the two build values below nothing is sent: the launcher saves the logs and opens the issue form, and F1 opens the settings.

## Going live

1. **Repository.** Create a **private** repository for the reports, for example `Dittobyte/reports`, with issues on and one file in it.
2. **Intake token.** Create a fine-grained personal access token (Settings > Developer settings). Resource owner: the owner of the reports
   repository. Repository access: only that repository. Permissions: **Issues: Read and write** and **Contents: Read and write** (the
   releases with the logs). Add it to this repository as the secret `REPORT_INTAKE_TOKEN`. It never goes into a build. Without it the
   workflow does nothing.
3. **By hand.** The same works from a PC with `gh`, in `services/report-intake`:

   ```sh
   export GITHUB_TOKEN=$(gh auth token) GITHUB_REPOSITORY=Dittobyte/reports GITHUB_API_URL=https://api.github.com
   python3 -I intake.py prepare work/logs && python3 -I intake.py finish work/logs
   ```

4. **Launcher token.** A second fine-grained token for the same repository with **Issues: Read and write** and nothing else (GitHub adds
   Metadata: Read). Note its end date: when it ends, players go back to the issue form until a build has a new one.
5. **Build values.** In the launcher repository add the secret `REPORT_TOKEN` and the variable `REPORT_REPO` (`owner/name`). In
   `.github/workflows/release.yml`, add below the line with `RECOMPIA_RATINGS_TOKEN`:

   ```yaml
      # both empty: such a build saves the logs and opens the issue form instead of sending
      RECOMPIA_REPORT_REPO: ${{ vars.REPORT_REPO }}
      RECOMPIA_REPORT_TOKEN: ${{ secrets.REPORT_TOKEN }}
   ```

6. **Mail.** Watch the repository for issues with care: GitHub also mails the comments that carry the logs, and deleting a comment does not
   take back a mail.
7. **Try it.** Send one report from the finished build. The issue should be rewritten within a few minutes and have no comments left.
8. **Changelog.** The first release that can send says so: "**Report a bug** now sends the report for you, with the logs. No GitHub account is
   needed. In the game press **F1**. Nothing is sent unless you press **Send**."

## What the token means

The token is masked in the launcher, not secret: anyone can take it out of the file. GitHub has no right that only opens issues. Whoever has
the token can therefore also **read, change and close** the issues of the reports repository. It cannot read the kept logs (that needs the
right Contents) or any other repository. This is why

- the repository is only for reports, and is private;
- the logs have the personal parts taken out before they leave the PC (`logbundle.rs`, `logbundle_people.rs`), to the standard of a file
  players attach to a public issue, and stay in the issue only until the intake has run;
- a report's text is treated as hostile everywhere here.

If the token is misused, delete it on GitHub: the launchers then use the issue form. To take a new one, change the secret and release.

## Limits

GitHub allows an account about 500 new issues and comments an hour, for all players together; a report uses two to five. Launchers wait and
try again when the limit is reached.

## Tests

`python3 test_intake.py` runs the script against a stand-in for GitHub on this PC. `python3 test_route.py` has the launcher's own code send to
it first (needs cargo). Neither uses the network.
