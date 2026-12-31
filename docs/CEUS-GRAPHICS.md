# Painted water and grass in Ceus Legends

In the launcher, open **Ceus Legends > Settings > Graphics > Graphics remaster**.
Turn on **Enable remaster**. It starts off and needs Ceus 0.31.0 or newer.
The launcher only changes the main switch. It preserves your water and grass choices.

In the game, open **Settings > Graphics**. Choose **Painted** or **Original**
separately for **Water** and **Grass**. The controls below are in this menu.
Turning off **Graphics remaster** greys them out and restores both original effects.

To enable both effects in `ceus.ini`, use these values.

```ini
remaster = 1
remaster_water = 1
remaster_grass = 1
```

All three keys accept 0 or 1. The defaults are `remaster = 0`, `remaster_water = 1` and `remaster_grass = 1`.

## Water vibrance

Set **Water** to **Painted** with the remaster on to unlock **Water vibrance**.
The slider changes the intensity of shallow and deep water colours. At 0% the
base colours are grey. At 100% the full painted colours show. Foam and
reflections keep their own colours. In `ceus.ini`, set `remaster_water_vibrance`
to a number from 0 to 200 in steps of 5. The default is 70.

## Grass controls

Choose **Painted** for **Grass** to unlock these controls. Enter numbers
without units when editing the file. Fading starts at 67% of the distance.
The game can hide grass sooner at the edge of a terrain tile.

| Setting | Key in `ceus.ini` | Default | Range and step | Effect |
| --- | --- | --- | --- | --- |
| Wind | `remaster_grass_wind` | 0.3x | 0–2 by 0.05 | Controls bending and moving highlights. |
| Gust size | `remaster_grass_gust` | 1750 cm | 300–2000 by 50 | Sets the width of each gust. |
| Gust speed | `remaster_grass_speed` | 72 cm/s | 0–300 by 2 | Sets how fast gusts cross the grass. |
| Grass distance | `remaster_grass_distance` | 32 m | 8–36 by 1 | Sets where blades finish fading. |
| Grass height | `remaster_grass_height` | 225% | 50–500 by 5 | Scales short grass while leaving hiding grass alone. |
| Grass colour | `remaster_grass_colour` | Meadow | `fresh`, `meadow`, `late_summer`, `dry` | Selects a palette for blades and painted ground. |
| Grass vibrance | `remaster_grass_vibrance` | 100% | 0–200 by 5 | Adjusts colour intensity within the chosen palette. |
| Painted ground | `remaster_grass_ground` | 1 | 0 or 1 | Turn this off to keep the original ground under painted blades. |
