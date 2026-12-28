#!/bin/bash
# Tests the Lua Scratchpad extension and builds luapad.wasm, a Volant ABI 2 module, with Blood, then pins
# its SHA-256 in manifest.json. tools/blood/toolchain.sh downloads and checks the compiler on first use.
# With --check it does nothing, so the module's hash and rules are left to the repository's build.sh and
# no toolchain is needed.
#
# Usage: luapad/build.sh [--check]
set -euo pipefail
cd "$(dirname "$0")"
[ "${1:-}" = --check ] && exit 0
source ../tools/blood/toolchain.sh
if [ -f package.lock ]; then "$BLOOD" pkg fetch; fi
"$BLOOD" check
"$BLOOD" test
VOLANT_BLOOD_STACK=2097152 blood_module luapad.main luapad.wasm
python3 ../tools/check-module.py --pin manifest.json
