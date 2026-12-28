#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
# Write latest.json, the file the in-app updater reads, from the installers and
# signatures already uploaded to a release.
#
# Usage: NOTES="what's new" scripts/updater-json.sh vX.Y.Z > latest.json
# Needs gh (signed in, GH_REPO set) and jq. Uploads nothing itself.
#
# Fails unless every platform has exactly one signed file: a platform missing
# from latest.json is never offered the update, and nothing else would say so.
set -euo pipefail

tag="${1:?usage: updater-json.sh vX.Y.Z}"
: "${NOTES:?set NOTES to the text the update prompt shows}"
: "${GH_REPO:?set GH_REPO to owner/name}"
base="https://github.com/$GH_REPO/releases/download/$tag"

sigs="$(mktemp -d)"
trap 'rm -rf "$sigs"' EXIT
assets="$(gh release view "$tag" --json assets --jq '.assets[] | select(.state == "uploaded") | .name')"
gh release download "$tag" --pattern '*.sig' --dir "$sigs" >&2

platforms='{}'
# add <file name ending> <updater platform>...
add() {
  local ending="$1" name
  shift
  name="$(awk -v e="$ending" 'substr($0, length($0) - length(e) + 1) == e' <<<"$assets")"
  if [ -z "$name" ] || [ "$(wc -l <<<"$name")" -ne 1 ]; then
    echo "::error::expected exactly one *$ending on $tag, found: ${name:-none}" >&2
    exit 1
  fi
  if [ ! -s "$sigs/$name.sig" ]; then
    echo "::error::$name on $tag has no signature" >&2
    exit 1
  fi
  platforms="$(jq --arg url "$base/$name" --rawfile sig "$sigs/$name.sig" \
    '. + ([$ARGS.positional[] | {(.): {signature: $sig, url: $url}}] | add)' \
    --args "$@" <<<"$platforms")"
}

# The plain linux-x86_64 / windows-x86_64 entries point at the same installers
# tauri-action chose, so existing installs keep updating the way they do now.
add .AppImage linux-x86_64 linux-x86_64-appimage
add .deb linux-x86_64-deb
add .rpm linux-x86_64-rpm
add .msi windows-x86_64 windows-x86_64-msi
add -setup.exe windows-x86_64-nsis
add .app.tar.gz darwin-aarch64 darwin-x86_64 darwin-aarch64-app darwin-x86_64-app

jq -n --arg version "${tag#v}" --arg notes "$NOTES" \
  --arg date "$(date -u +%Y-%m-%dT%H:%M:%SZ)" --argjson platforms "$platforms" \
  '{version: $version, notes: $notes, pub_date: $date, platforms: $platforms}'
