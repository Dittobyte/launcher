# Launcher notices

The Dittobyte launcher (0.27.0 and later) reads this file from the `main` branch and shows what is below. Edit it here on GitHub and
commit: players see the change within about 15 minutes while the launcher is open, or at its next start. No release is needed.

<!--
HOW TO ADD A NOTICE. Copy this block below the comment and change it:

## Co-op servers are down
- where: co-op
- kind: important

The relay is being repaired. Solo is not affected.

### de
title: Die Co-op-Server sind nicht erreichbar

Das Relay wird repariert. Solo ist nicht betroffen.

The heading is the title. Then the options, one per line, then an empty line, then the text (Markdown; links only to github.com).

- where     needed. One or more, with commas: everywhere, games (the start page), recompia, solo, co-op, link play, zonith, crest
- kind      info (default), warning or important (red)
- versions  only for some launcher versions, for example  <0.27.1   or   >=0.27.0 <0.28.0
- from      first day, for example 2027-01-05 (days count in UTC)
- until     last day, for example 2027-01-08. It then disappears by itself.
- close     yes (default) or no. A closed notice comes back when you change its text.
- buttons   logs (Save logs), report (Report a problem), discord (Join Discord)
- show      no hides the notice without deleting it
- id        only to replace a notice built into the launcher. There is one: coop-beta

Translations are optional: "### de" and so on (es ja fr it de pt-BR ko zh-CN zh-TW id). Without one, players read the English text.

After a commit, a green tick next to it means the launcher can read the file. A red cross says what is wrong.
-->

## Co-op is still in beta.
- id: coop-beta
- where: co-op
- kind: warning
- close: no
- buttons: logs, report

Things can go wrong, and a co-op world can lose progress. Your single-player saves are not changed: co-op worlds are kept apart, and a world made from a save uses a copy. If something goes wrong, save the logs and attach them to your report.
