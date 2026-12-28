#!/usr/bin/env bash
# MinGW GCC supplies the CRT and libraries. Use the Rust LLVM linker for PE TLS.
set -euo pipefail
cd "$(dirname "$0")/.."
target=x86_64-pc-windows-gnu
out=${CARGO_TARGET_DIR:-target}
mkdir -p "$out/cjgun-link"
bin=$(cd "$out/cjgun-link" && pwd -P)
host=$(rustc -vV | awk '/^host:/ { print $2 }')
lld="$(rustc --print sysroot)/lib/rustlib/$host/bin/rust-lld"
test -x "$lld"
ln -sfn "$lld" "$bin/ld.lld"
printf '#!/bin/sh\nexec "%s/ld.lld" "$@"\n' "$bin" > "$bin/ld"
chmod +x "$bin/ld"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="-Clink-arg=-B$bin/"
if [[ "${1:-}" == "--video-probe" ]]; then
    cargo build --locked --release --target "$target" --features video-probe
    cp "$out/$target/release/cjgun-display.exe" "$out/CJGUN-Encoder-Probe.exe"
    bash tools/check-windows.sh "$out/CJGUN-Encoder-Probe.exe"
    exit
fi
cargo build --locked --release --target "$target"
bash tools/check-windows.sh "$out/$target/release/cjgun-display.exe"
cargo test --locked --release --target "$target" --no-run
