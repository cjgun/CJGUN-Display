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
# System-wide MinGW installs can prefer the target-prefixed GNU ld over ld.
# Select LLD explicitly and verify that the compiler driver can invoke it.
ln -sfn ld.lld "$bin/x86_64-w64-mingw32-ld.lld"
linker_version=$(x86_64-w64-mingw32-gcc -B"$bin/" -fuse-ld=lld -Wl,--version 2>&1)
grep -E '^LLD ' <<< "$linker_version" || { echo "MinGW did not select LLD" >&2; exit 1; }
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="-Clink-arg=-B$bin/ -Clink-arg=-fuse-ld=lld"
if [[ "${1:-}" == "--video-probe" ]]; then
    cargo build --locked --release --target "$target" --features video-probe
    cp "$out/$target/release/cjgun-display.exe" "$out/CJGUN-Encoder-Probe.exe"
    bash tools/check-windows.sh "$out/CJGUN-Encoder-Probe.exe"
    exit
fi
cargo build --locked --release --target "$target"
bash tools/check-windows.sh "$out/$target/release/cjgun-display.exe"
cargo test --locked --release --target "$target" --no-run
