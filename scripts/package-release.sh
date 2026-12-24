#!/bin/bash
# SPDX-License-Identifier: AGPL-3.0-only
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
out=${1:?usage: package-release.sh <output-directory>}
mkdir -p "$out"
out=$(cd "$out" && pwd)
cd "$root"

marketing=$(sed -n 's/.*MARKETING_VERSION = \(.*\);/\1/p' Temperline.xcodeproj/project.pbxproj | head -1)
version="$marketing-$(git log -1 --format=%cd --date=format:%Y%m%d)-$(git rev-parse --short=7 HEAD)"
build=$(git rev-list --count HEAD)
image="Temperline-$version.dmg"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

scripts/build-rust.sh

xcodebuild -project Temperline.xcodeproj -scheme Temperline -configuration Release \
    -destination 'platform=macOS' -derivedDataPath "$work/derived" ARCHS=arm64 SUPPRESS_WARNINGS=NO \
    CURRENT_PROJECT_VERSION="$build" TEMPERLINE_VERSION="$version" build

application="$work/derived/Build/Products/Release/Temperline.app"
codesign --verify --strict "$application"
mkdir "$work/image"
ditto "$application" "$work/image/Temperline.app"
ln -s /Applications "$work/image/Applications"
hdiutil create -volname Temperline -srcfolder "$work/image" -format UDZO -quiet "$out/$image"

swift build -c release --package-path Packages/TemperlineUpdate
/usr/libexec/PlistBuddy -c 'Print :TemperlineUpdateKey' "$application/Contents/Info.plist" >"$out/public-key.txt"
printf '%s\n' "$version" >"$out/version.txt"
printf '%s\n' "$build" >"$out/build.txt"
