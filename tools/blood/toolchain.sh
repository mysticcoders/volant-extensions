# The pinned toolchain for extensions written in Blood; an extension's build.sh sources it.
#
# It downloads the Blood compiler and wasi-sdk (for a clang and wasm-ld that target WebAssembly) once into
# .toolchain/ at the repository root, or VOLANT_BLOOD_TOOLCHAIN, checks each against its SHA-256 before use, and
# sets BLOOD to the compiler. It installs nothing outside that folder. `blood_module` builds an extension.
# Blood is pre-alpha and changes between releases, so upgrade it on purpose: new version, new hashes,
# rebuild, and test every Blood extension.

BLOOD_VERSION=0.0.25
BLOOD_WASI_SDK=35.0
BLOOD_TOOLS=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
VOLANT_BLOOD_TOOLCHAIN=${VOLANT_BLOOD_TOOLCHAIN:-$(cd "$BLOOD_TOOLS/../.." && pwd)/.toolchain}

case "$(uname -s):$(uname -m)" in
  Darwin:arm64)
    BLOOD_HOST=macos-arm64 BLOOD_SHA256=d480f13c805a11a829297fd5dcc9cb0cef71fbcbbacae87725dd3edaabdbe566
    WASI_HOST=arm64-macos WASI_SHA256=257b6c4cf1fa06006418c59e7c53a5ccf7d7020a8f18698ddef5550c17db3109 ;;
  Linux:x86_64)
    BLOOD_HOST=linux-x86_64 BLOOD_SHA256=0c5e90877eda2a174500dbe02f37b35b0c5e771a7e60919b3eb42cb517fd7e84
    WASI_HOST=x86_64-linux WASI_SHA256=92848e3c1e3ba924d88489232ab916af7e7ff143ae9dd5f0e437ee0ba4e88d72 ;;
  Linux:aarch64)
    BLOOD_HOST=linux-arm64 BLOOD_SHA256=68a0dd09f4386ee8a39c4120857e015fc94afa1830ca98341bb7a0fb294b2249
    WASI_HOST=arm64-linux WASI_SHA256=9f80f1cf1a9fcbcd205a9ac1f0a73b3e979b1f21a91838969429a4fd6401c76d ;;
  *) echo "Blood $BLOOD_VERSION has no compiler for $(uname -s) $(uname -m)." >&2; exit 1 ;;
esac

# Downloads a pinned archive, checks its SHA-256 and unpacks it once into $VOLANT_BLOOD_TOOLCHAIN/FOLDER.
blood_fetch() {
  local url=$1 sha256=$2 folder=$3 strip=$4
  [ -d "$VOLANT_BLOOD_TOOLCHAIN/$folder" ] && return
  mkdir -p "$VOLANT_BLOOD_TOOLCHAIN/$folder.partial"
  curl -fsSL --retry 3 --connect-timeout 15 --max-time 600 "$url" -o "$VOLANT_BLOOD_TOOLCHAIN/$folder.tar.gz"
  printf '%s  %s\n' "$sha256" "$VOLANT_BLOOD_TOOLCHAIN/$folder.tar.gz" | shasum -a 256 -c - >/dev/null
  tar -xf "$VOLANT_BLOOD_TOOLCHAIN/$folder.tar.gz" -C "$VOLANT_BLOOD_TOOLCHAIN/$folder.partial" --strip-components "$strip"
  mv "$VOLANT_BLOOD_TOOLCHAIN/$folder.partial" "$VOLANT_BLOOD_TOOLCHAIN/$folder"
  rm "$VOLANT_BLOOD_TOOLCHAIN/$folder.tar.gz"
}

blood_fetch "https://github.com/anomalyco/blood/releases/download/v$BLOOD_VERSION/blood-$BLOOD_VERSION-$BLOOD_HOST.tar.gz" \
  "$BLOOD_SHA256" "blood-$BLOOD_VERSION" 0
blood_fetch "https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-${BLOOD_WASI_SDK%.0}/wasi-sdk-$BLOOD_WASI_SDK-$WASI_HOST.tar.gz" \
  "$WASI_SHA256" "wasi-sdk-$BLOOD_WASI_SDK" 1

BLOOD=$VOLANT_BLOOD_TOOLCHAIN/blood-$BLOOD_VERSION/blood
export XDG_CACHE_HOME=$VOLANT_BLOOD_TOOLCHAIN/cache

# Builds the program ENTRY of the package or workspace in the current folder to a Volant ABI 2 module:
# optimized for size, with bounded memory (see wasm-ld.sh) and no static constructors.
blood_module() {
  local entry=$1 output=$2 sdk=$VOLANT_BLOOD_TOOLCHAIN/wasi-sdk-$BLOOD_WASI_SDK/bin
  BLOOD_CC=$sdk/clang REAL_WASM_LD=$sdk/wasm-ld BLOOD_WASM_LD=$BLOOD_TOOLS/wasm-ld.sh \
    "$BLOOD" build "$entry" --target wasm32-wasip1 --opt z -o "$output"
  node "$BLOOD_TOOLS/check-constructors.mjs" "$output"
}
