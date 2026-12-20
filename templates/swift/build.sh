#!/bin/bash
# Tests the __NAME__ extension on this machine and, without --check, builds __FOLDER__.wasm with
# Embedded Swift and pins its SHA-256 in manifest.json. It needs a swift.org toolchain and the
# matching Swift SDK for WebAssembly (`swift sdk install`, see the README); Xcode's own Swift can run
# the tests but can't build for WebAssembly. On macOS the script picks the installed swift.org
# toolchain that matches the SDK. Set SWIFT_SDK to choose an SDK, such as swift-6.4.4-RELEASE_wasm-embedded.
#
# Usage: __FOLDER__/build.sh [--check]
set -euo pipefail
cd "$(dirname "$0")"
swift test --quiet
[ "${1:-}" = --check ] && exit 0
SWIFT_SDK=${SWIFT_SDK:-$(swift sdk list 2>/dev/null | grep -E '_wasm-embedded$' | sort -V | tail -1 || true)}
if [[ -z "$SWIFT_SDK" ]]; then
  echo "Install the Swift SDK for WebAssembly: https://www.swift.org/documentation/articles/wasm-getting-started.html" >&2
  exit 1
fi
if [[ "$(uname -s)" = Darwin && -z "${TOOLCHAINS:-}" ]]; then
  release=${SWIFT_SDK%_wasm-embedded}
  plist="$HOME/Library/Developer/Toolchains/$release.xctoolchain/Info.plist"
  [[ -f "$plist" ]] || plist="/Library/Developer/Toolchains/$release.xctoolchain/Info.plist"
  if [[ ! -f "$plist" ]]; then
    echo "Install the $release toolchain from swift.org (swiftly install ${release#swift-}) to match $SWIFT_SDK." >&2
    exit 1
  fi
  export TOOLCHAINS=$(plutil -extract CFBundleIdentifier raw "$plist")
fi
swift build --quiet -c release --swift-sdk "$SWIFT_SDK" --product Module
cp "$(swift build -c release --swift-sdk "$SWIFT_SDK" --show-bin-path)/Module.wasm" __FOLDER__.wasm
python3 ../tools/check-module.py --pin manifest.json
