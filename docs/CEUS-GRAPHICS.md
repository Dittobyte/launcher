# Settings for Ceus Legends

In the launcher, open **Ceus Legends > Settings**. The pages match the game's own settings screen: **Video**, **Graphics**, **Remaster**, **Audio**, **Controls**, **Game** and **Troubleshooting**.

A **Restart** label marks settings that take effect at the next start. A value from an older `ceus.ini` that the menu no longer offers stays active and shows as **Custom** until you choose a new one. Ceus describes every setting, its key in `ceus.ini`, its range and its default in [docs/settings.md](https://github.com/Dittobyte/Ceus/blob/main/docs/settings.md).

## Graphics remaster

Open **Remaster** and turn on **Graphics remaster**. It starts off and needs Ceus 0.31.0 or newer. Once it is on, water, trees, grass, and stone and path textures are painted by default. **Light** and **Flowers** start as the original, and **Sun shafts** starts off. Rows are gray while the part they belong to is off.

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

The rows are in `launcher/src/ceus-settings-model.js`, the keys the launcher may write in `launcher/src-tauri/src/ceus_settings.rs`. Both must match Ceus. Run `node scripts/test-ceus-settings.mjs` in `launcher` after a change.
