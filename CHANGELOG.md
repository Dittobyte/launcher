# Changelog

What players notice, newest first. A release's notes are its section here (`.github/workflows/release.yml`).

## 1.3.16

- **Ceus Legends** now shows only menu language and file tools in launcher settings. For 30, 45 or 60 FPS, press **D-pad Up** in the game, open **Settings > Video > Frame rate** and restart Ceus. Painted water and grass are under **Settings > Remaster**. Your saved choices carry over.

## 1.3.15

- **Ceus Legends 0.32.0 settings:** adds **Soft shadows**, **Sun shafts**, the **Tree sway** slider, and **Flowers** under **Settings > Graphics** and **Settings > Remaster**, with full translations across all 10 languages.

## 1.3.14

- **Graphics remaster for Ceus Legends:** painted water, grass, trees, stone and paths. Turn it on under **Settings > Remaster > Graphics remaster**, then adjust each part there. It is off by default and needs Ceus 0.31.0. **Light** stays your own choice on the same page.
- **45 FPS for Ceus Legends, early version:** choose **30**, **45** or **60** under **Settings > Video > Frame rate**. 45 is made for handhelds. 45 and 60 may still show glitches. 45 needs Ceus 0.31.0.
- **New settings pages for Ceus Legends:** **Video**, **Graphics**, **Remaster**, **Audio**, **Controls**, **Game** and **Troubleshooting**, the same as in the game. Settings that need a restart are marked. Your current values stay as they are.
- **Save Editor:** updated to [Pokopia Editor 1.19.1](https://github.com/cycalo/Pokopia-Editor/releases/tag/v1.19.1).

### Trees

![Painted trees on a slope in the Obsidian Fieldlands](https://github.com/Dittobyte/Ceus/releases/download/v0.31.0/Ceus-0.31.0-trees-fieldlands.jpg)

### Water

![Original and painted water side by side](https://github.com/Dittobyte/Ceus/releases/download/v0.31.0/Ceus-0.31.0-water.jpg)

**[Watch the video: water before and after](https://github.com/Dittobyte/Ceus/releases/download/v0.31.0/Ceus-0.31.0-water.mp4)**

### Grass

![Original and painted grass side by side](https://github.com/Dittobyte/Ceus/releases/download/v0.31.0/Ceus-0.31.0-grass.jpg)

**[Watch the video: grass before and after](https://github.com/Dittobyte/Ceus/releases/download/v0.31.0/Ceus-0.31.0-grass.mp4)**

## 1.3.12

- **60 FPS for Ceus Legends:** choose **30** or **60** under **Settings > Video**. Needs Ceus 0.30.0.
- **Ceus Legends:** Ceus has a new name, logo, icon and background picture. Your installed game, saves and settings stay as they are.
- **Mod loaders:** updates to **Modtopia** and **Ceus Mod Loader** are now visible while they run, recorded in **Activity** with a link to **What changed**, and shown on each game's **Mods** page with **Check now** and an **Update mod loaders automatically** switch (also in **Launcher settings**). When switched off, the launcher prompts you instead of downloading automatically.
- **Ceus mods:** the **Mods** page now uses the **Ceus Mod Loader** (`mods/mods.toml`), lifting the old 15-mod and name-length limits, supporting `mod.toml` folders, `.pkmod` / `.zip` archives and legacy `romfs/` folders, moving existing `ceus.ini` mod choices over automatically once, and marking code mods clearly (allowing code stays in the game's **Mods** tab).

## 1.3.11

- **Save Editor:** updated to [Pokopia Editor 1.19.0](https://github.com/cycalo/Pokopia-Editor/releases/tag/v1.19.0).

## 1.3.10

- **Co-op:** **Stop server** is now also beside the server's console on **Overview**. You no longer need to open the world to stop it.
- **Overview:** **Release channel** is now below **What changed**, and has the same corners as the other cards in every theme.
- **Linux and some Macs:** the **Activity** panel and **Find** now open at their full height. They showed only a thin strip of their list.

## 1.3.9

- **Save Editor:** updated to [Pokopia Editor 1.18.2](https://github.com/cycalo/Pokopia-Editor/releases/tag/v1.18.2).
- **Report a bug:** the empty line now says what helps ("In a few words: what happened, and where?"), and **Send** needs more than a letter or two. The report also says how old a crash file in the logs is.

## 1.3.8

- **Save Editor:** updated to [Pokopia Editor 1.18.1](https://github.com/cycalo/Pokopia-Editor/releases/tag/v1.18.1).

## 1.3.7

- **Save Editor:** updated to [Pokopia Editor 1.18.0](https://github.com/cycalo/Pokopia-Editor/releases/tag/v1.18.0).

## 1.3.6

- **Co-op:** a world now has its own **Server mods** list on its page. The server runs exactly that list, and your Solo mods no longer change it. The list starts with the co-op mods your Solo profile has on. Your own game follows it when you join your world; friends still need the same mods, versions and values.
- **Co-op:** the server does not start when a mod in the list is missing, not allowed, damaged, the wrong version or not built in yet, and the launcher says which. It used to start without the mod and turn friends away.
- **Mods:** Set up now builds in every installed co-op mod, also one that is off, so switching one on or off needs no new Set up. If you have one that is off, the launcher asks for Set up once.

## 1.3.5

- **Co-op:** when a server does not let you in, the launcher now shows the reason the server gave, such as which co-op mod differs. It used to say only that the game closed.
- **Co-op:** while your world's server runs, its console is on **Overview**, under **Worlds**. You no longer need to open the world to see it.
- **Co-op:** **Overview** now shows **What changed** in the newest Recompia, as in solo.

## 1.3.4

- **Recompia Events** and **Community Achievements** are now installed as soon as **Set up** finishes. They used to be missing from the **Mods** page until the launcher was closed and opened again.
- **Linux:** the launcher now installs both and keeps them on, as on Windows. To turn one off, choose **Unlock** on the **Mods** page.
- **Mods:** a mod you unlocked and removed can be brought back with **Lock** also when no other mod is installed.

## 1.3.3

- **Games:** **Play**, **Install** and the other buttons on a game's card work at the first click. A click was ignored when the card had grown under the mouse. In co-op, **Play** there now also opens **New world** or the world's page when that is needed first.
- **Games:** a small button next to **Play** opens the game's page.
- A notice you closed stays closed, also when the launcher is ended right after.

## 1.3.2

- **Launcher settings > About** now thanks the people who tested co-op and reported its bugs. Choose **Show** next to **Co-op testers** to see the names.

## 1.3.1

- **Save Editor:** updated to [Pokopia Editor 1.17.0](https://github.com/cycalo/Pokopia-Editor/releases/tag/v1.17.0).

## 1.3.0

- **Report a bug** now sends the report for you, with the logs. No GitHub account is needed. In Recompia 0.28.4 or newer you can also press **F1** in the game, type a line and send. Nothing is sent unless you press **Send**. Names and ids are taken out of the logs first.
- **Save logs for a bug report** now includes the co-op logs of this PC. Other players' names and ids, and the name of the world, are taken out.
- **Set up** now runs its Vulkan graphics check in an isolated process and retries without third-party Vulkan layers if an overlay or layer fails to initialize, instead of falsely reporting "No Vulkan GPU found". Loader details are written to `setup.log` when the check fails.
- **Save Editor:** updated to [Pokopia Editor 1.16.0](https://github.com/cycalo/Pokopia-Editor/releases/tag/v1.16.0).

## 1.2.2

- **Co-op** no longer leaves out characters, items and outlines whose shaders are not prepared yet: the game prepares each one when it first appears, as in single-player. That can cause a short stutter. When two games run on one PC, only the one started first does this.
- **Set up** notices when game files of another version replaced the old ones in the same folder. It used to keep the old version's shaders, which could make characters black and items invisible. If that happened to you, the launcher now asks you to finish the update: it translates only the shaders that changed. Shaders that are right are not touched.

## 1.2.1

- **The launcher opens even when WebView2 is broken** (Windows). WebView2 is the part of Windows that shows the launcher's pages. When it is missing or damaged, the launcher used to flash a white window and close. Now it says what is wrong and offers to download a separate copy from Microsoft, only for the launcher.
- If the launcher ever has to close because of an error, Windows now shows a message, and `launcher.log` in its settings folder keeps the details. **Save logs for a bug report** includes that file.

## 1.2.0

- **Ceus** setup now lists compressed game files (.nsz and .xcz) and updates (.nsz) alongside the original formats.
- **Release channels** let you try an experimental build of Recompia, Ceus, Zonith or Crest while keeping the other games on their current versions. Select a game in the launcher and choose **Overview > Release channel > Change**. You can return to Stable without deleting the test installation.
- **Four-player co-op** is the first planned Recompia test on Windows x64. The dedicated server and all players need the same test build. The host should create a new test world.
- **Ceus** now stays at 30 FPS with frame generation off, even with older settings. Under Video, choose Quick Play to start sooner or Preload all to prepare known shaders before playing.

## 1.1.1

- **Save Editor** on Linux: opening the 3D map no longer closes the editor. When the graphics driver cannot draw it, the map stays 2D.

## 1.1.0

### Ceus
- Install, set up, update and play Ceus on Windows and Linux. Manage game files, settings, mods and saves from its tabs.
- Choose from four Ceus backgrounds under Settings > Pictures.

### New save editor
- **Save Editor** is now [Pokopia Editor](https://github.com/cycalo/Pokopia-Editor) by cycalo, which knows game version 3.0.0: bag, residents, moves, wardrobe, collection, quests, and your islands on a 2D and a 3D map. It replaces PokoHex, which is no longer updated.
- It is built into the launcher and opens on the same page: no download, no second window.
- The first time it opens it makes its names and pictures from your own game files, which takes about 15 seconds.
- A backup is made before it opens, under **Saves > Backups**. It works with mouse, touch, keyboard and controller.
- New versions of the editor come with launcher updates.

### Recompia
- Missed the Chansey Plant giveaway? Recompia has reopened `P0K0P1AGARDENS` indefinitely. At a PC, choose **Get Items > Mystery Gifts > Get with Code/Password** to claim one Chansey Plant per save.
- Recompia Events now accepts free public codes under Mystery Gifts > Get with Code/Password and fixes a crash when loading saved gifts offline.
- On supported Recompia builds, co-op uses your active Solo profile for mod selection and settings. Your world and player saves stay unchanged.
- Recompia Setup explains which mods work in co-op and which stay off. For example, everyone must match the host's Bigger Stacks size, but each player can choose a different Pokémon in Play as Pokémon.

## 1.0.1

- Linux and macOS now pack shaders by default on new installs, both during full setup and with Quick Start. To pack an existing loose cache without translating shaders again, choose **Free up space** in Settings.
- On Linux with NVIDIA graphics, the launcher uses shared memory to avoid crashes at startup or when opening Recompia, Settings or launcher updates.

## 1.0.0

### The launcher updates itself
- **A version of its own.** The launcher no longer waits for a new Recompia. It looks for its own update at every start and every 5 minutes, and the update icon at the top of every page shows a dot when there is one. Games are still looked for every 30 minutes.
- Updating the launcher takes seconds: no game is built again, and saves, settings and shaders are not touched.
- Updating Recompia, or going back to an older version of it, leaves the launcher as it is. **Launcher settings** shows the launcher's version, Recompia's **Versions** page shows Recompia's.

### Your launcher, your games
- **Shown games:** pick which games you see in **Launcher settings**.
- Small animations on hover and press, and the picture of the game in front drifts slowly. Switch them off under **Animations** if motion bothers you.

### Quick Start (experimental)
- Optional: play after a short set up, and let the remaining shaders finish while you play. Off unless you switch it on; the full set up stays the default.

### Fixed
- Damaged launcher settings are kept as a copy and the launcher says so, instead of starting over without a word.
- Zonith and Crest show what is installed at once, also with a slow connection or none.
- Starting Crest, copying a save and making a world backup no longer freeze the window.
- Mods and extra parts that could not be loaded are tried again without a restart.
- Choosing **the version before** no longer undoes a setting you changed meanwhile.
