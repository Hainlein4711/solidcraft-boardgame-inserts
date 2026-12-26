#!/usr/bin/env bash
# Builds the component, checks and tests the package and packs boardgame-inserts.zip (without tests).
# Needs: Rust with wasm32-unknown-unknown, wasm-tools, solidcraft-cli (on PATH or in $SOLIDCRAFT_CLI).
set -euo pipefail
cd "$(dirname "$0")"
CLI="${SOLIDCRAFT_CLI:-solidcraft-cli}"
(cd crate && cargo test --quiet && cargo build --release --target wasm32-unknown-unknown)
wasm-tools component new crate/target/wasm32-unknown-unknown/release/boardgame_inserts.wasm -o boardgame-inserts/boardgame-inserts.wasm
"$CLI" plugin check boardgame-inserts
"$CLI" plugin test boardgame-inserts --require-cases
SOLIDCRAFT_CLI="$CLI" node scripts/check-reuse.mjs boardgame-inserts
rm -f boardgame-inserts.zip
(cd boardgame-inserts && zip -rq ../boardgame-inserts.zip plugin.json boardgame-inserts.wasm icons)
echo "done: boardgame-inserts.zip"
