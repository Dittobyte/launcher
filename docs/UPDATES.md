# Versions, updates and releases

An install holds two products, each with its own version, its own releases and its own update:

| | Launcher | Recompia |
|---|---|---|
| Releases | `Dittobyte/launcher` | `Dittobyte/Recompia` |
| Package | `Dittobyte-Launcher-<version>-<platform>` | `Recompia-<version>-<platform>` |
| Version | in the program (`tauri.conf.json`, stamped by the release) | `tools/build/version.txt`, else the first entry of `CHANGELOG.txt` (`recompia_version.rs`) |
| Looked for | at start, then every 5 minutes | at start, then every 30 minutes, with Zonith, Crest and Ceus |
| Offered | A pip on the update icon at the top of every page; it opens Launcher settings, with **Update** | Recompia's **Update**, and its **Versions** page |
| Channels | one | Stable and Experimental |
| Its files | the launcher, its old-name starter, the save editor in `tools/pokohex/`, `licenses/launcher/` | everything else |

- **Neither touches the other's files.** Recompia's package carries the newest launcher so that one download is a whole install, but an
  update of Recompia, or a step back to an older one, passes the launcher's files over (`release_names.rs is_launchers`,
  `update_apply.rs`).
- **One press, never by itself.** An update is offered and the player starts it. One update runs at a time, whichever product it is.
- **The checks.** `schedule.rs` decides when (no clock, tested), `update_schedule.rs` runs them, `update_check.rs` asks GitHub with the ETag
  of the last answer, so an unchanged answer costs nothing. A failed check waits longer each time; the last failure is shown with
  **Try again**. After sleep or when the window comes back to the front, an old answer is asked for again.
- **The install.** `update_run.rs` is the same for both: download, checksum (`SHA256SUMS.txt`), unpack, wait for the game to close, swap with
  the old files kept, restart, and put the old files back if the new launcher does not start.
- **The translator's revision** belongs to Recompia's package (`tools/build/translator_rev.txt`), so a newer launcher never asks for shader
  work the installed translator cannot do (`shaders.rs translator_rev`).
- An install kept by RecompLauncher, a build from a checkout (version 0.1.1 or 0.0.0) and the Nix package do not update themselves.

## WebView2 on Windows

Tauri draws the pages with WebView2, which Windows keeps and updates itself. The launcher always tries that one first. When the window cannot be made with it (`webview2.rs`):

1. The launcher starts again without a window, says so in a Windows message and offers a download.
2. It downloads Microsoft's Fixed Version package named in `launcher/webview2.json`, read from `main` (the one built in is the reserve), and checks its size and SHA-256.
3. It unpacks it to `webview2/<version>/` in the launcher's local folder and opens with it.
4. When Windows reports another WebView2 version, Windows' own is tried again. Once that works, the copy is deleted.

Microsoft offers only its newest releases, so `webview2-pin.yml` renews `launcher/webview2.json` every week. A failed run there means the pin needs a look.

## Ceus

Dittobyte checks [Ceus releases](https://github.com/Dittobyte/Ceus/releases) at startup and every 30 minutes. The player chooses **Install** or **Update**. Only stable releases after v0.27.3 with a GitHub SHA-256 digest qualify.

| System | Archive | File inside the single top-level folder |
|---|---|---|
| Windows x64 | `Ceus-<version>-win64.zip` | `Ceus.exe` |
| Linux x86_64 | `Ceus-<version>-linux-x86_64.tar.gz` | `Ceus.AppImage` |

The version in the filename omits the tag's leading `v`. Dittobyte verifies the download and runs the staged program with `--status` before switching `ceus/current.json` to the new version. A failed check leaves the installed version in place. The game and setup each hold a lock that keeps the launcher from replacing the package while it is in use.

Under the launcher's local data folder, `ceus/versions/<tag>/` holds the package and `ceus/data/` holds the player's files. Dittobyte passes the latter as `CEUS_DATA` during setup and play. It records its own path in `Dittobyte.path` beside the game so opening the executable directly returns to the launcher.

Ceus's **Mods** page uses the **Ceus Mod Loader** (`mods/mods.toml`: `order` and `disabled`, where the later entry wins, shown reversed so higher in the list wins). It lists folders with `mod.toml`, `.pkmod` and `.zip` archives, and legacy `romfs/` folders. On first use with a Ceus build that includes the mod loader, any legacy `mods_order` / `mods_off` keys in `ceus.ini` are moved once into `mods/mods.toml` and removed from `ceus.ini`. Installing never runs or allows mod code; code mods stay held until the player allows them in Ceus's in-game **Mods** tab. Older Ceus builds without a `modloader` folder keep `ceus.ini` untouched and prompt the player to update Ceus.

## Mod loaders

Each game that ships with a mod loader has one entry in `components.rs` (currently **Modtopia** for Recompia from `Dittobyte/modtopia`'s latest release, and **Ceus Mod Loader** for Ceus from `Dittobyte/Ceus` stable releases prefixed `modloader-v`).

- Checks run at startup and with the 30-minute game check using conditional `If-None-Match` requests so unchanged answers spend no API quota.
- Versions are compared numerically (`0.10.0` is newer than `0.9.0`), never downgrading. For Ceus, the installed version is the newer of `<version dir>/modloader/VERSION` and `<ceus data>/modloader/VERSION`.
- Downloads verify size, GitHub's SHA-256 digest and single top folder before an atomic swap. A loader is never replaced while its game runs or is being set up; pending updates finish once the game closes.
- **Update mod loaders automatically** is on by default in **Launcher settings** and on each game's **Mods** page. While updating, progress shows as **Updating \<name\>** in the top bar, Activity and the Mods page, followed by a confirmation and Activity entry linking to **What changed**. When switched off, no download runs automatically and the player sees a prompt (**\<name\> \<version\> is available** with **Update**, **What changed**, and **Later** to hide that version until the next one).

## Releasing the launcher

1. If Recompia's settings, command line page or Modtopia changed: `sh launcher/scripts/sync-recompia.sh`, run the checks, commit.
2. Write `## <version>` at the top of `CHANGELOG.md`. It becomes the release's notes.
3. Actions > **Release** > Run workflow, on `main`, with the version (`1.0.1`). Without a version it only builds.

The release is a draft until every platform's package and the checksums are on it. It needs the repository secret `RATINGS_TOKEN`.

Recompia needs no release for this, and nothing is changed there. Its next release takes the newest launcher release by itself.

## The save editor

Pokopia Editor is part of the launcher's package, so a new release of it reaches players as a launcher update. That happens without
anyone: `editor-update.yml` looks every three hours, builds and starts the new release on every platform, writes it into
`launcher/editor/PIN` and `CHANGELOG.md` as the next patch version, and starts **Release**. What is on `main` goes out with it, so `main`
must be fit to release; it waits while the last **Launcher checks** there have not passed. When a build fails, nothing is published and an issue
says so; closing the issue has it tried again.
