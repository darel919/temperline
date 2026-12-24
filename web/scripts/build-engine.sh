#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
set -eu

web=$(cd "$(dirname "$0")/.." && pwd)
engine="$web/../engine"
out="$web/app/engine/generated"
PATH="$HOME/.cargo/bin:$PATH"

wanted=$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/[^0-9.]/, ""); print; exit }' "$engine/Cargo.lock")
bindgen="$engine/target/tools/bin/wasm-bindgen"
[ -x "$bindgen" ] || bindgen=$(command -v wasm-bindgen || true)
if [ -z "$bindgen" ] || [ "$("$bindgen" --version | awk '{ print $2 }')" != "$wanted" ]; then
    echo "wasm-bindgen CLI $wanted is required: cargo install wasm-bindgen-cli --version $wanted" >&2
    exit 1
fi

cd "$engine"
RUSTFLAGS="-C target-feature=+simd128" cargo build --locked --release \
    -p temperline-wasm --target wasm32-unknown-unknown
rm -rf "$out"
"$bindgen" --target web --out-dir "$out" \
    "${CARGO_TARGET_DIR:-$engine/target}/wasm32-unknown-unknown/release/temperline_wasm.wasm"
echo '*' > "$out/.gitignore"
