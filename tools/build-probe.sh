#!/usr/bin/env bash
# Keep the console diagnostic out of the main application's output path.
set -euo pipefail
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-target}/probe"
exec bash "$(dirname "$0")/build-windows.sh" --video-probe
