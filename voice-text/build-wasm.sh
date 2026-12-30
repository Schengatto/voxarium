#!/bin/sh
# Builds engine/app/voice-text.wasm, the copy of this library that runs inside the apps. Run it after changing src/ or data/.
set -e
cd "$(dirname "$0")"
export CARGO_PROFILE_RELEASE_OPT_LEVEL=z CARGO_PROFILE_RELEASE_LTO=true CARGO_PROFILE_RELEASE_PANIC=abort CARGO_PROFILE_RELEASE_STRIP=true
cargo build --release --lib --target wasm32-unknown-unknown --target-dir target
cp target/wasm32-unknown-unknown/release/voice_text.wasm ../engine/app/voice-text.wasm
