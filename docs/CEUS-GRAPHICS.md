# Ceus Legends settings

Press **D-pad Up** in Ceus and open **Settings > Video > Frame rate**. Choose 30, 45 or 60 FPS and restart Ceus. Available choices depend on the installed game and platform. Use the in-game tabs for graphics, audio, mouse controls, game language and troubleshooting, including shader loading. Press **F1** to rebind keys and controller buttons.

In **Ceus Legends > Settings** in the launcher, choose one of these sections.

- **Game** sets the in-game menu language to Auto, English or Português for the next start. Changing it sends only `launcher_language`. The game keeps its own text language, frame rate, bindings and other choices in `ceus.ini`.
- **Files** lets you choose game files, run setup again, open the data folder, import Switch fonts from a folder of `.ttf` or `.bfttf` files and remove imported copies. Removal appears when fonts are installed.

An old link to a removed settings section opens **Game**. The launcher no longer shows disabled copies of in-game settings.

## Check the launcher settings

From `launcher/`, run `node scripts/test-ceus-settings.mjs`. It checks the two sections, fallback for old links, menu language edits and compatibility with stored values. Success prints `Ceus settings and bindings passed`. This checks the model without opening a window or writing player data.

Ceus describes each setting in its [settings guide](https://github.com/Dittobyte/Ceus/blob/main/docs/settings.md).

## Graphics remaster

In Ceus, open **Settings > Remaster** and turn on **Graphics remaster**. It starts off and needs Ceus 0.31.0 or newer. Once it is on, water, trees, grass, and stone and path textures are painted by default. **Light** and **Flowers** start as the original, and **Sun shafts** starts off. Rows are gray while the part they belong to is off.

```ini
remaster = 1
remaster_light = 1
remaster_water = 1
remaster_trees = 1
remaster_grass = 1
remaster_ground = 1
```

Each key accepts 0 or 1. Set a part to 0 to keep the original.

## Frame rate

`frame_rate` accepts 30, 45 or 60. 30 is the default. 45 and 60 are early versions. 45 needs Ceus 0.31.0 and looks best on a screen with VRR or 90 Hz.

## For developers

In `launcher/src/ceus-settings-model.js`, `sections` lists visible controls and `savedSettings` retains the compatibility schema. The write allowlist in `launcher/src-tauri/src/ceus_settings.rs` stays unchanged.
