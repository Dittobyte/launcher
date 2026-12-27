# Dittobyte launcher: spec

## What it is

A desktop launcher (Tauri 2, Rust and plain JavaScript) for every Dittobyte game: Recompia (solo and co-op), Zonith and Crest today, more
later. Windows, Linux (also Steam Deck and Legion Go S) and macOS. Players are not technical. Most open it to press Play. Some use only a
controller.

The interface is rebuilt from nothing in the **Marquee** design. The Rust back end and the pure models are kept.

## Main tasks, most frequent first

1. Open the launcher, press Play on a game.
2. Switch to another game.
3. Install an update, then play.
4. Set up a game for the first time from your own game files.
5. Change a setting; switch a mod on or off.
6. Host or join a co-op world.
7. Look after saves: back up, restore, import, edit.
8. Fix a problem: crash report, repair, logs, an older version.

## Structure

- **Top bar** (always): Dittobyte mark, `Games`, one entry per game (icon, name, an orange dot for an update, a percentage while a task
  runs), launcher settings, window buttons. With more than 5 games the entries show icons only and hold installed games.
- **Games**: up to 5 games are tall cards that fill the window (name, status, Play). The last played comes first and is larger; the card in
  focus or under the pointer grows. From 6 games: a cover grid with search and filters (All games, Installed, Updates, Not installed).
  Games the player switched off in Launcher settings > Shown games are left out here, in the top bar, in Find and in the controller's game
  switch; a new game shows by itself.
- **A game**: header with its art and name, then one bar with the tabs on the left and Solo / Co-op, Update and Play on the right. The bar is
  the same on every tab. The header is tall on Overview and slim elsewhere.
- **Sub-pages** open inside a tab, with a back link to it (Versions, Achievements, Save editor, Repair).
- **Launcher settings**: a page of its own, for what is not about one game.

Rules for the flow:
- Nothing pops up at start. Things the launcher wants to ask are lines on Overview that can be dismissed (`notices`).
- A dialog is only for confirming something that cannot be undone.
- A long task never blocks: it shows in the top bar from everywhere, and on its game's Overview in full.
- An error says what happened, what it means for the player's data and what to press, at the place it belongs to.
- Every action has a visible result. Disabled controls say why.

## Code

- Vanilla JS modules in `launcher/src`, no framework, no new dependency without a reason in the commit.
- `src/games/<id>.js`, one per game, all with the same shape. The shell knows no game by name:
  `{ id, name, product, icon, colour, art, kind, tabs(state), status(state), primary(state), secondary(state), modes?, overview, pages }`.
  Adding a game is adding one such file and listing it in `src/games/index.js`.
- `src/shell/` top bar, library, game header and bar, router, notices. `src/ui/` controls (button, row, switch, picker, select, slider,
  text field, progress, dialog, toast). `src/pages/` tab and sub-page contents. `src/style/` `tokens.css` first, then one file per area.
- Kept as they are: `api.js`, `store.js` (only its start questions become notices), `action.js`, every `*-model.js`, `settings-schema.js`,
  `backend-text.js`, `i18n.js`, `i18n/`, `gamepad-nav-model.js`, `markdown.js`, `dev/mock*.js` (extend, do not shrink its scenarios).
- Removed: `layout.css`, `components.css`, `theme.css`, `pages/*` and `src/art` backgrounds, as each is replaced.
- Repaints must not lose focus, scroll or typed text. Events arrive many times a second: patch only what changed.

## Look

The values are those of `design/marquee.html`: ground `#1f0e1b`, bar `#150912`, text `#fbeef4`, quiet text `#d3b3c5`, accent `#ff8552` with
`#2b1526` text, square corners, Instrument Sans (bundled, no web request), game names in its condensed bold capitals. Each game brings one
colour. Orange means the main action, "needs you", a switch that is on, progress, or the
current tab; nothing else is orange. Text is at least 13px and at least 4.5:1. Targets are at
least 36px high. Motion is short, and off under `prefers-reduced-motion`
or Launcher settings > Animations; only the picture of the game in front drifts slowly, and it holds while the launcher is not in use. Without art (offline, or not fetched yet) a card and a header still
look finished: the game's colour and its logo.

Window: 1040x600 by default, 900x440 at least, up to 4K. No sideways scrolling, no text cut without a way to read it.

## Input

Mouse, keyboard and controller each reach everything. D-pad or left stick moves, A selects, B goes back, LB/RB change tab, LT/RT change game,
Start plays the shown game, right stick scrolls. The hint bar shows only while a pad is in use. Focus is always visible in keyboard and pad use,
and returns to where the player came from.

## Where every feature goes

| Today | Commands (`api.js`) | New place |
|---|---|---|
| Home, Play, status, crash card | `getOverview launcherState play gameStatus openGameFile` | bar + Overview; a crash is a block at the top of Overview |
| The launcher's own update ([UPDATES.md](UPDATES.md)) | `launcherCheckStatus checkLauncherUpdate installLauncherUpdate` | The update icon in the top bar of every page, with a pip when there is one; it opens Launcher settings > General |
| Recompia's update, channel, versions, builds, notes | `getReleases listBuilds installUpdate installVersion cancelUpdate` | Update in the bar; `What changed` on Overview; sub-page **Versions** (from At a glance > Version) |
| Set up, game files, DLC, preflight | `pickFolder pickPackage pickNsp validateDump saveDump savedGameBuild importPackage importDlc cancelUnpack startSetup setupStatus cancelSetup preflight` | Overview while the game is not ready; later Settings > Files |
| Co-op worlds, server, backups | `worldServer* coopSetup` | Recompia in Co-op mode: Overview > Worlds, then a sub-page per world |
| Link Play | `relay* lanReport publicIp` | Recompia in Co-op mode: Overview > Link Play, sub-page |
| Mods, hub, ratings, order, locks, profiles | `mods* openModsDir` | Mods: Installed, Browse, Built in |
| Built-in extras | settings schema `gameplay` | Mods > Built in, and found by the settings search |
| Achievements | `achievementsView` | sub-page **Achievements** from At a glance |
| Profiles, import, backups | `profile* saveSources importSave backup* openSaveDir openBackupDir` | Saves |
| Save editor (Pokopia Editor, drawn in the page) | `editor*` | Saves > Edit save, sub-page |
| Game settings | `readSettings writeSettings promptIconPack dlssStatus fetchDlss shaderStorage compactShaders expandShaders cancelShaderStorage` | Settings, with one search over all |
| Repair, logs, folders | `repair* reportReady sendReport saveLogBundle openSetupLog openGameDir` | Settings > Files; sub-page **Repair** |
| Online account | `cloud*` | Launcher settings > Account; a notice on Recompia's Overview |
| Steam | `steam* applyBranding` | Launcher settings > Steam |
| Zonith | `zonith*` | Zonith's Overview and Settings |
| Crest | `crest*` | Crest's Overview and Settings (from Crest's own description) |
| Language, launcher options, about, licences | `getConfig saveConfig openLicensesDir openLink` | Launcher settings |
| Controller on Linux | `padPoll` | unchanged |
| Own background, card, logo and icon per game (new) | new commands, `griddb*` | Settings > Pictures of every game, and the picture button in the tall header |
| Colour themes, theme packs, hide sidebar | `listThemes addTheme setTheme removeThemePack openThemesDir pickThemeFile` | **cut by the owner.** No interface; the Rust side stays for now |

## Checks

In `launcher/`: `npm run build`, `npm run check-api`, `node scripts/check-i18n.mjs`, every `node scripts/test-*.mjs`. In
`launcher/src-tauri/` with `NXRT_FS_SAVE_DIR` unset: `cargo check --all-targets`, `cargo test`. The dev mock (`npm run dev`, `?s=<scenario>`)
answers for Rust in a browser; its scenarios are the list of states every page must handle.

## Improve, don't preserve (owner, 2026-12-25)

The old launcher's behaviour is not a model any more. A flow that works badly may be reworked, and new functions may be added, when they make a player's task shorter, safer or
clearer. What stays fixed: players' saves and files are never put at risk, data formats and file names other programs read keep working, and the Marquee look.

New functions, in this order of worth:

1. **Get going again.** After a crash or a failed start, Overview offers the next sensible step first (start again, without mods, with safe graphics, the version before),
   not only a report. A second crash in a row moves to the next step. "Report this problem" asks for one line and sends it with the logs (`report.rs`, `services/report-intake`); a build without the report values makes the log bundle and opens the right issue form.
2. **A setup that stands still says so.** When a setup step reports nothing for much longer than it should, the page says it seems stuck, since when, and offers to start that step again. Finished work is kept.
3. **Start when it's ready.** Update, setup and shader work offer "Play when it's done". An available update offers "Update and play" as one press.
4. **Co-op invites.** One button copies an invite: one text with everything a friend needs. Pasting it in Join a world fills the form. A bare Server ID still works.
5. **Backups from the start.** A copy of the save is made when the game closes unless the player switched backups off.
6. **Find anything.** Ctrl+K, or the search button in the top bar: games, pages, settings and common actions by name, in the player's language and in English.
7. **Activity.** Everything that runs or ended since the launcher started, with its result and the button that belongs to it, one press from the top bar.
8. **Updates always arrive** (owner). The launcher looks for its own update every 5 minutes and for the games' every 30, not only at start; a check that fails is visible and tried again; a new launcher never shows an old page; and there is always a way
   to update, however old the version. Nothing restarts or installs by itself while a game, setup or server runs.
