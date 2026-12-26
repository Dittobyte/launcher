#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Packs one platform's launcher release: what the launcher downloads to update itself, and what Recompia's release puts into its own
# package. Only files the launcher owns are in it (release_names.rs is_launchers); Recompia's runtime and build kit are not. Runs on
# Linux for every platform (.github/workflows/release.yml).
#
#   launcher/scripts/make-package.sh <platform> <version> <in dir> <THIRD_PARTY_CRATES.txt> <out dir>
#
#   platform   windows-x64, linux-x86_64, linux-aarch64 or macos-aarch64: the file name's end (release_names.rs Suffixes)
#   in dir     the platform's build: recompia.exe and recompia-stub.exe, Recompia.AppImage and appimage-notices/ (appimage-notices.sh),
#              or Recompia; and pokohex/ (build-pokohex.sh --extractor)
#
# Makes <out dir>/Dittobyte-Launcher-<version>-<platform>.zip (.tar.gz for Linux) with one folder, Dittobyte-Launcher-<version>/:
# the launcher, the starter under its old name (stub/), tools/pokohex/ and licenses/launcher/.
set -eu
usage="usage: make-package.sh <platform> <version> <in dir> <THIRD_PARTY_CRATES.txt> <out dir>"
platform=${1:?$usage}; version=${2:?$usage}; crates=${4:?$usage}
in=$(cd "${3:?$usage}" && pwd)
mkdir -p "${5:?$usage}"; out=$(cd "$5" && pwd)
launcher=$(cd "$(dirname "$0")/.." && pwd)
name="Dittobyte-Launcher-$version"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
pkg="$stage/$name"
licenses="$pkg/licenses/launcher"
mkdir -p "$pkg/tools" "$licenses"
[ -s "$crates" ] || { echo "no crate notices at $crates (cargo about generate, see release.yml)" >&2; exit 1; }

cp -R "$in/pokohex" "$pkg/tools/pokohex"
case "$platform" in
    windows-x64)
        install -m 644 "$in/recompia.exe" "$pkg/Recompia.exe"
        install -m 644 "$in/recompia-stub.exe" "$pkg/PokopiaLauncher.exe"
        [ -f "$pkg/tools/pokohex/pokohex-extract.exe" ] || { echo "no pokohex-extract.exe in $in/pokohex" >&2; exit 1; } ;;
    linux-x86_64|linux-aarch64)
        install -m 755 "$in/Recompia.AppImage" "$pkg/Recompia.AppImage"
        install -m 755 "$launcher/stub/old-name.sh" "$pkg/PokopiaLauncher.AppImage"
        chmod 755 "$pkg/tools/pokohex/pokohex-extract"
        [ -f "$in/appimage-notices/SOURCES.txt" ] || { echo "no AppImage library notices in $in (appimage-notices.sh)" >&2; exit 1; }
        cp -R "$in/appimage-notices" "$licenses/appimage" ;;
    macos-aarch64)
        install -m 755 "$in/Recompia" "$pkg/Recompia"
        install -m 755 "$launcher/stub/old-name.sh" "$pkg/PokopiaLauncher"
        chmod 755 "$pkg/tools/pokohex/pokohex-extract" ;;
    *) echo "unknown platform $platform" >&2; exit 1 ;;
esac

cp "$launcher"/licenses/* "$licenses/"
for f in "$launcher"/src/fonts/*.LICENSE.txt; do
    cp "$f" "$licenses/LICENSE.$(basename "$f" .LICENSE.txt).OFL-1.1.txt"
done
cp "$launcher/../LICENSE" "$licenses/LICENSE.txt"
cp "$crates" "$licenses/THIRD_PARTY_CRATES.txt"

# an update skips a file that is not the launcher's, so one in here would silently never arrive
stray=$(cd "$pkg" && find . -type f ! -path './tools/pokohex/*' ! -path './licenses/launcher/*' ! -name 'Recompia*' ! -name 'PokopiaLauncher*')
[ -z "$stray" ] || { echo "not a launcher file: $stray" >&2; exit 1; }

case "$platform" in
    linux-*) archive="$out/$name-$platform.tar.gz"; tar -C "$stage" --owner=0 --group=0 -czf "$archive" "$name" ;;
    *) archive="$out/$name-$platform.zip"; rm -f "$archive"; (cd "$stage" && zip -qrX "$archive" "$name") ;;
esac
echo "built $archive"
