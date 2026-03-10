#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CRATE_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"

if ! command -v cbindgen >/dev/null 2>&1; then
  echo "error: cbindgen is not installed" >&2
  echo "install with: cargo install cbindgen" >&2
  exit 1
fi

cbindgen \
  --config "${CRATE_DIR}/cbindgen.toml" \
  --crate terminal-ffi \
  --output "${CRATE_DIR}/include/terminal_ffi.h" \
  "${CRATE_DIR}"

echo "generated: ${CRATE_DIR}/include/terminal_ffi.h"
