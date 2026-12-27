# Report intake

"Report a bug" in the launcher and in the game (F1) needs no server. As with the mod ratings, the launcher opens an issue with a token
from its build, and a GitHub Action in the reports repository does the rest:

1. The launcher opens an issue titled `report` with the player's line, and adds the logs as one to four comments. It keeps a report it
   cannot send and tries again for 14 days. The issue's number is the player's report number.
2. The Action (`workflows/intake.yml`, `intake.py`) checks everything, keeps the logs as an artifact for 90 days, deletes the comments that
   carried them, and writes the issue a person reads: the player's line, versions, system, single player or co-op, area, quests that did not
   go on, the last errors. A crash that already has an open issue adds to its count instead.

Without the two build values below nothing is sent: the launcher saves the logs and opens the issue form, and F1 opens the settings.

## Going live

1. **Repository.** Create a **private** repository for the reports, for example `Dittobyte/reports`, with issues on and nothing else in it.
2. **Files.** Copy `workflows/intake.yml` there as `.github/workflows/intake.yml` and `intake.py` as `scripts/intake.py`, on the default
   branch.
3. **Actions.** Under Settings > Actions > General, allow actions made by GitHub. The workflow asks for the rights it needs by itself. Check
   there too that artifacts may be kept for 90 days.
4. **Token.** Create a fine-grained personal access token (Settings > Developer settings). Resource owner: the owner of the reports
   repository. Repository access: only that repository. Permissions: **Issues: Read and write**, nothing else (GitHub adds Metadata: Read).
   Note its end date: when it ends, players go back to the issue form until a build has a new one.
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
right Actions) or any other repository. This is why

- the repository is only for reports, and is private;
- the logs have the personal parts taken out before they leave the PC (`logbundle.rs`, `logbundle_people.rs`), to the standard of a file
  players attach to a public issue, and stay in the issue only until the Action has run;
- a report's text is treated as hostile everywhere here.

If the token is misused, delete it on GitHub: the launchers then use the issue form. To take a new one, change the secret and release.

## Limits

GitHub allows an account about 500 new issues and comments an hour, for all players together; a report uses two to five. Launchers wait and
try again when the limit is reached. In a private repository every report also uses Actions minutes, and so do the four runs a day.

## Tests

`python3 test_intake.py` runs the script against a stand-in for GitHub on this PC. `python3 test_route.py` has the launcher's own code send to
it first (needs cargo). Neither uses the network.
