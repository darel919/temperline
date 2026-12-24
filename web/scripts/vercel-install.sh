#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
set -eu

web=$(cd "$(dirname "$0")/.." && pwd)
engine="$web/../engine"
tools="$engine/target/tools/bin"
wanted=$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/[^0-9.]/, ""); print; exit }' "$engine/Cargo.lock")
release="wasm-bindgen-$wanted-x86_64-unknown-linux-musl"

command -v rustup >/dev/null || curl -sSf --proto '=https' https://sh.rustup.rs | sh -s -- -y --profile minimal
PATH="$HOME/.cargo/bin:$PATH"
rustup target add wasm32-unknown-unknown
mkdir -p "$tools"
curl -sSfL "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/$wanted/$release.tar.gz" |
    tar -xz -C "$tools" --strip-components=1 "$release/wasm-bindgen"
bun install --frozen-lockfile
