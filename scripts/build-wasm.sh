#!/usr/bin/env bash
set -euo pipefail

case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*)
    WIN_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -W)"
    WSL_ROOT="$(wsl.exe wslpath -a "${WIN_ROOT}" | tr -d '\r')"
    exec wsl.exe bash -lc "cd '${WSL_ROOT}' && bash scripts/build-wasm.sh"
    ;;
esac

export PATH="${HOME}/.cargo/bin:${PATH}"
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT_DIR="${ROOT_DIR}/site/static/pkg"
if [[ -z "${CARGO_TARGET_DIR:-}" && "${ROOT_DIR}" == /mnt/* ]]; then
  TARGET_DIR="${HOME}/.cache/cargo-target/star-paws"
else
  TARGET_DIR="${CARGO_TARGET_DIR:-${ROOT_DIR}/target}"
fi
export CARGO_TARGET_DIR="${TARGET_DIR}"

echo "Building star-paws-wasm (wasm32-unknown-unknown, profile=wasm-release, +simd128)..."
RUSTFLAGS="${RUSTFLAGS:--C target-feature=+simd128}" cargo build \
  --manifest-path "${ROOT_DIR}/Cargo.toml" \
  --profile wasm-release \
  --target wasm32-unknown-unknown \
  -p star-paws-wasm

WASM_IN="${TARGET_DIR}/wasm32-unknown-unknown/wasm-release/star_paws_wasm.wasm"
rm -rf "${OUT_DIR}"
mkdir -p "${OUT_DIR}"

echo "Running wasm-bindgen (--target web)..."
wasm-bindgen "${WASM_IN}" \
  --target web \
  --no-typescript \
  --out-dir "${OUT_DIR}" \
  --out-name star_paws

if command -v wasm-opt >/dev/null 2>&1; then
  echo "Optimizing .wasm with wasm-opt -Oz..."
  wasm-opt -Oz --enable-simd --enable-bulk-memory --enable-nontrapping-float-to-int \
    "${OUT_DIR}/star_paws_bg.wasm" \
    -o "${OUT_DIR}/star_paws_bg.wasm"
fi

RAW_BYTES="$(wc -c < "${OUT_DIR}/star_paws_bg.wasm")"
GZIP_BYTES="$(gzip -c "${OUT_DIR}/star_paws_bg.wasm" | wc -c)"
echo "star_paws_bg.wasm size: ${RAW_BYTES} bytes raw (${GZIP_BYTES} bytes gzip)"
