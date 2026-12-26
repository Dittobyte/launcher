#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# The files of Recompia the launcher is built with: the settings schemas its Settings pages are drawn from, the command line page and the
# Modtopia core. They are copies: run this when Recompia changed them, then the checks, and commit.
#
#   launcher/scripts/sync-recompia.sh [--check] [ref]    ref: a branch, tag or commit of Dittobyte/Recompia (default: main)
#
# --check changes nothing and ends with 1 when a copy differs.
set -eu
check=
[ "${1:-}" = --check ] && { check=1; shift; }
ref=${1:-main}
root=$(cd "$(dirname "$0")/../.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
curl -fsSL --retry 3 -o "$tmp/recompia.tar.gz" "https://codeload.github.com/Dittobyte/Recompia/tar.gz/$ref"
mkdir "$tmp/src"
tar -xzf "$tmp/recompia.tar.gz" -C "$tmp/src" --strip-components=1
behind=0
for p in runtime/docs/controls_schema.json runtime/docs/pkp_ini_schema.json docs/command-line.md \
         runtime/third_party/modtopia/LICENSE runtime/third_party/modtopia/core runtime/third_party/modtopia/mappings \
         runtime/third_party/modtopia/sdk; do
    [ -e "$tmp/src/$p" ] || { echo "Recompia $ref has no $p" >&2; exit 2; }
    diff -rq "$tmp/src/$p" "$root/$p" >/dev/null 2>&1 && continue
    behind=1
    if [ -n "$check" ]; then echo "$p differs from Recompia $ref"; continue; fi
    rm -rf "${root:?}/$p"
    mkdir -p "$(dirname "$root/$p")"
    cp -R "$tmp/src/$p" "$root/$p"
    echo "copied $p"
done
[ $behind = 1 ] || echo "all copies are Recompia $ref's"
[ -z "$check" ] || exit $behind
