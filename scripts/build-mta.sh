#!/usr/bin/env bash
set -euo pipefail

case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*)
    WIN_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -W)"
    WSL_ROOT="$(wsl.exe wslpath -a "${WIN_ROOT}" | tr -d '\r')"
    exec wsl.exe bash -lc "cd '${WSL_ROOT}' && bash scripts/build-mta.sh"
    ;;
esac

export PATH="${HOME}/.cargo/bin:${PATH}"
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIST_DIR="${ROOT_DIR}/dist"
if [[ -z "${CARGO_TARGET_DIR:-}" && "${ROOT_DIR}" == /mnt/* ]]; then
  TARGET_DIR="${HOME}/.cache/cargo-target/star-paws"
else
  TARGET_DIR="${CARGO_TARGET_DIR:-${ROOT_DIR}/target}"
fi
export CARGO_TARGET_DIR="${TARGET_DIR}"
BIN_NAME="star-paws-btp"

bash "${ROOT_DIR}/scripts/build-wasm.sh"

rm -rf "${DIST_DIR}"
mkdir -p "${DIST_DIR}"

if [ -n "${PREBUILT_BIN_DIR:-}" ] && [ -f "${PREBUILT_BIN_DIR}/${BIN_NAME}" ]; then
  cp "${PREBUILT_BIN_DIR}/${BIN_NAME}" "${DIST_DIR}/${BIN_NAME}"
else
  echo "Building ${BIN_NAME} (x86_64-unknown-linux-musl)..."
  if command -v cargo-zigbuild >/dev/null 2>&1; then
    cargo zigbuild \
      --manifest-path "${ROOT_DIR}/Cargo.toml" \
      --release \
      --target x86_64-unknown-linux-musl \
      --bin "${BIN_NAME}"
  else
    cargo build \
      --manifest-path "${ROOT_DIR}/Cargo.toml" \
      --release \
      --target x86_64-unknown-linux-musl \
      --bin "${BIN_NAME}"
  fi
  cp "${TARGET_DIR}/x86_64-unknown-linux-musl/release/${BIN_NAME}" "${DIST_DIR}/${BIN_NAME}"
fi

cp "${ROOT_DIR}/site/xs-app.json" "${DIST_DIR}/xs-app.json"
cp -R "${ROOT_DIR}/site/static" "${DIST_DIR}/static"
printf 'web: ./%s\n' "${BIN_NAME}" > "${DIST_DIR}/Procfile"
chmod +x "${DIST_DIR}/${BIN_NAME}"

echo "Staged BTP Cloud Foundry dist/ bundle successfully:"
ls -lh "${DIST_DIR}"
