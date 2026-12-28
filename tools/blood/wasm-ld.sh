#!/bin/bash
# Runs the real wasm-ld (REAL_WASM_LD) with the two settings Blood's linker options can't express: the
# 16 MiB memory maximum Volant requires, and a 6 MiB stack in place of Blood's 1 MiB, so deep
# recursion has room. The stack comes out of the 16 MiB; an extension that needs more memory and less stack
# sets VOLANT_BLOOD_STACK, in bytes.
set -euo pipefail
arguments=()
for argument in "$@"; do arguments+=("${argument/#stack-size=1048576/stack-size=${VOLANT_BLOOD_STACK:-6291456}}"); done
exec "$REAL_WASM_LD" "${arguments[@]}" --max-memory=16777216
