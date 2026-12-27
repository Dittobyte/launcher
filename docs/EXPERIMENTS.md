# Test a build of one game

Each game starts on **Stable**. You can test Recompia, Ceus, Zonith or Crest independently with one launcher.

1. Close running games and stop any hosted server. On the game's **Overview**, find **Release channel** and choose **Change**.
2. Pick an **Experimental** build. Check its requirements. If the launcher is too old, update it first, then choose **Refresh**.
3. Choose **Install and restart** and confirm. The launcher checks the download before switching. After restart, check the badge and complete setup for that build.

To switch back, choose **Change** → **Stable** → **Return to Stable**. This works offline. The launcher keeps the experimental files so you can return to the same test. Test progress does not transfer automatically.

Each game and test version gets its own installation folder. Recompia uses separate saves, co-op worlds and client profiles. **For Zonith, choose a new destination in the external setup app.** Choosing your usual folder there can affect your stable game.

## First test — Recompia four-player co-op

The first candidate targets Windows x64 and game version 3.0.0. Everyone needs the same experimental build. Run **Set up co-op**, create a disposable world and set **Max players** to **4**. The dedicated server runs separately. Returning to Stable restores the three-player limit.

Four game clients joined on one PC in development, with graphics enabled for one client. Four separate PCs and creature storage transfers still need testing.

## Preparing a test release

Use a GitHub prerelease in the game's repository. Drafts stay hidden. Give every build a new version tag such as `v1.3.0-alpha.1`. Include one metadata comment in the release body. For example, a Ceus test with no new launcher controls can use this comment.

```html
<!-- launcher-experiment: {"game":"ceus","min_launcher":"1.2.0","features":[]} -->
```

Use the exact game ID (`ceus`, `crest`, `zonith` or `recompia`) and the earliest launcher version that supports the test. Unknown features block installation. The four-player candidate uses the following comment.

```html
<!-- launcher-experiment: {"game":"recompia","min_launcher":"1.2.0","features":["four-player-coop"]} -->
```

Recompia also requires `experiment.json` inside the ZIP's single top-level game folder. Match the comment and add the exact tag. The first test uses a dedicated tag and asset name, `coop-4p-alpha.1` and `Recompia-4P-alpha.1-windows-x64.zip`.

```json
{"game":"recompia","tag":"coop-4p-alpha.1","min_launcher":"1.2.0","features":["four-player-coop"]}
```

Upload one matching asset per supported platform with a GitHub SHA-256 digest. Use the game's usual package layout. In the table, `<version>` is the tag without its leading `v`.

| Game | Windows | Linux | Requirements |
| --- | --- | --- | --- |
| Recompia | `Recompia-<version>-windows-x64.zip` | Unavailable | x64, matching runtimes, build scripts and import libraries |
| Ceus | `Ceus-<version>-win64.zip` | `Ceus-<version>-linux-x86_64.tar.gz` | x64, newer than 0.27.3 |
| Crest | Ends in `-win64.zip` | Ends in `-linux-x64.tar.gz` | Newer than 0.1.0 |
| Zonith | Ends in `-windows.zip` | Ends in `.AppImage` | Setup must build the selected game version |

Before inviting testers, verify the badge, setup and launch, then switch back and check that the stable saves and other games' selections are unchanged.
