#!/bin/bash
# Tests and builds the jq extension, written in Blood, to a Volant ABI 2 WASI command (jq.wasm), then
# pins the module's SHA-256 in manifest.json.
#
# `bjq`, the jq in Blood's own repository, is built from its source at BLOOD_COMMIT (the v0.0.25 release)
# with engine.blood added to it. Git checks the source against that commit; tools/blood/toolchain.sh
# downloads and checks the compiler. `./build.sh --check` needs only Node: it runs the committed module on
# test requests and confirms it matches its manifest hash.
#
# Usage: jq/build.sh [--check]
set -euo pipefail
cd "$(dirname "$0")"
BLOOD_COMMIT=427981f4d5a53da52eaa1f70b75170bd23c2de46
FOLDER=$PWD
BUILD=$FOLDER/.build

if [ "${1:-}" = --check ]; then
  node --no-warnings test-module.mjs
  exit 0
fi

source ../tools/blood/toolchain.sh
SOURCE=$VOLANT_BLOOD_TOOLCHAIN/blood-source-${BLOOD_COMMIT:0:12}
if [ ! -d "$SOURCE" ]; then
  rm -rf "$SOURCE.partial"
  git init -q "$SOURCE.partial"
  git -C "$SOURCE.partial" sparse-checkout set apps/bjq pkg/regex pkg/verify
  git -C "$SOURCE.partial" fetch -q --depth 1 --filter=blob:none https://github.com/anomalyco/blood.git "$BLOOD_COMMIT"
  git -C "$SOURCE.partial" -c advice.detachedHead=false checkout -q FETCH_HEAD
  mv "$SOURCE.partial" "$SOURCE"
fi

rm -rf "$BUILD"
mkdir -p "$BUILD"
cp -R "$SOURCE/apps" "$SOURCE/pkg" "$BUILD/"
cp engine.blood "$BUILD/apps/bjq/volant.blood"
cp -R src "$BUILD/jq"
printf 'Workspace { members: ["apps/bjq", "pkg/regex", "pkg/verify", "jq"], toolchain: "%s" }\n' "$BLOOD_VERSION" > "$BUILD/workspace.blood"

cd "$BUILD"
"$BLOOD" check jq apps/bjq/volant.blood
"$BLOOD" test jq
blood_module jq.main "$FOLDER/jq.wasm"
cd "$FOLDER"
python3 ../tools/check-module.py --pin manifest.json
node --no-warnings test-module.mjs
