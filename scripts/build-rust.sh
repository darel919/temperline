#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
cargo=$(command -v cargo || echo "$HOME/.cargo/bin/cargo")
PATH="$(dirname "$cargo"):$PATH"
export PATH
cd "$root/engine"
if [ "${1:-}" = "--header" ]; then
    cbindgen=$(command -v cbindgen || echo "$root/engine/target/tools/bin/cbindgen")
    "$cbindgen" --config crates/ffi/cbindgen.toml --crate temperline-ffi \
        --output "$root/Packages/TemperlineRust/Sources/CTemperline/include/temperline.h" crates/ffi
fi
MACOSX_DEPLOYMENT_TARGET=26.0 "$cargo" build --release --locked -p temperline-ffi
