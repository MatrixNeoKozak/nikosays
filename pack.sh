#!/usr/bin/env bash
# Сборка плагина: cargo build -> чистый staging -> fgpl_tool pack -> verify.
# Паковать каталог проекта целиком нельзя: в пакет попадут target/, .git, src/facepics.
#
#   ./pack.sh                       -> nikosays.fgpl, без подписи
#   ./pack.sh nikosays.fgpl --key path/to/nikosays.key
set -euo pipefail
cd "$(dirname "$0")"

CRATE=$(sed -n 's/^name = "\(.*\)"/\1/p' Cargo.toml | head -1)
MODULE=$(python3 -c 'import json;print(json.load(open("manifest.json"))["runtime"]["module"])')
OUT="${1:-$CRATE.fgpl}"
shift || true

cargo build --release --target wasm32-unknown-unknown

STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT

cp manifest.json "$STAGE/manifest.json"
cp "target/wasm32-unknown-unknown/release/$CRATE.wasm" "$STAGE/$MODULE"

fgpl_tool pack "$STAGE" "$OUT" "$@"
fgpl_tool verify "$OUT"
