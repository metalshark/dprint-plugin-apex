#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
export AR_wasm32_unknown_unknown="$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n "s/^host: //p")/bin/llvm-ar"
cargo build --lib --locked --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/dprint_plugin_apex.wasm plugin.wasm
shasum -a 256 plugin.wasm
