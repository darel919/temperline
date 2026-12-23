#!/bin/bash
# SPDX-License-Identifier: AGPL-3.0-only
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
out=${1:?usage: sign-release.sh <output-directory>}
version=$(cat "$out/version.txt")
image="Temperline-$version.dmg"
tool="$(swift build -c release --package-path "$root/Packages/TemperlineUpdate" --show-bin-path)/temperline-release"

"$tool" manifest "$out/$image" "$version" "$(cat "$out/build.txt")" \
    "https://github.com/darel919/temperline/releases/download/v$version/$image" \
    "$(cat "$out/public-key.txt")" "$out/update.json"
