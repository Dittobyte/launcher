#!/bin/sh
# The notes of a release: the version's own section of CHANGELOG.md, and what a new player should download instead.
#   sh .github/scripts/release-notes.sh <x.y.z>
set -eu
version=${1:?usage: release-notes.sh <x.y.z>}
cd "$(dirname "$0")/../.."
notes=$(awk -v v="$version" '
  { sub(/\r$/, "") }
  /^## / { if (inside) exit; inside = ($2 == v); next }
  inside { print }
' CHANGELOG.md)
[ -n "$(printf '%s' "$notes" | tr -d '[:space:]')" ] || { echo "::error::CHANGELOG.md has no section '## $version'" >&2; exit 1; }
printf '%s\n\n---\n\nAn installed launcher updates itself: press the update icon at the top, then **Update**. New here? Download [Recompia](https://github.com/Dittobyte/Recompia/releases/latest), which comes with the launcher.\n' "$notes"
