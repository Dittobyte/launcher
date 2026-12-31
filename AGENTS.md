# Dittobyte launcher: working rules

One launcher for every Dittobyte game. Read `docs/SPEC.md` before any change: it says what is being built, where each feature goes,
and what must not break.

- **The look and the flow come from the Marquee design** (`design/marquee.html`, local only: it embeds third-party art and is never
  committed). Do not carry over anything of the old look: glass cards, mint accent, icon rail, full-window hero, meadow or sunset art.
- **The Rust side is kept.** `launcher/src/api.js` is the contract. Change Rust only when a task says so.
- **Players' data comes first.** Never change the Tauri `identifier`, `productName`, data file formats, save, backup, update or shader cache
  logic unless a task says so.
- **Never use a real install.** Run a real window only with `RECOMPLAUNCHER_DATA` set to an empty scratch folder and `NXRT_FS_SAVE_DIR`
  unset. In a real window never press Update, Set up, Restore or Repair.
- **No game art in git.** Art is fetched on the player's PC through `griddb.rs`.
- **Text:** plain, short sentences in sentence case. Reuse an existing English string word for word when the meaning is the same, so its ten
  translations keep working.
- **No invented data in the product.** Games, play times and worlds in the design are samples. Show a value only if the back end has it.
- Files stay under 800 lines and have one job. Pages never type a command name. Pure logic goes in `*-model.js`, which Node can run.
- Built-in extras stay on by default. Keep every key that is in the settings schema reachable.
- Commit in small steps on the branch you were given. Never edit a test only to make it pass: if a test covers something that
  was removed on purpose, say so in your report.
- Report what you did not check. Never claim a check you did not run.
- **This is the only place the launcher is changed.** It has its own version and releases
  ([docs/UPDATES.md](docs/UPDATES.md)); nothing in Recompia changes for them. `runtime/docs/*.json`, `runtime/third_party/modtopia` and `docs/command-line.md` are
  copies of Recompia's files, built into the launcher: `launcher/scripts/sync-recompia.sh` renews them, never edit them here.
- **Document what you make, in the same change.** Every new feature, script, setting and file format gets a page in `docs/` or its place in an
  existing one: what it is for, an example that works, every option, its limits. Without it the work is not finished.
- A change players notice gets a line in `CHANGELOG.md`.
- News for players needs no release: edit `NOTICES.md`.
