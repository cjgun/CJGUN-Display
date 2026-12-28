#!/usr/bin/env bash
# Unpack an isolated MinGW toolchain. A globally installed cross ld can take
# precedence over the Rust LLD selected by the GCC driver on Ubuntu 24.04.
set -euo pipefail
dest=${1:?pass a fresh directory for the MinGW toolchain}
mkdir -p "$dest"
cd "$dest"
mkdir packages
(
    cd packages
    apt-get download binutils-mingw-w64-x86-64 mingw-w64-common mingw-w64-x86-64-dev \
        gcc-mingw-w64-base gcc-mingw-w64-x86-64-posix-runtime gcc-mingw-w64-x86-64-posix
    for package in *.deb; do dpkg-deb -x "$package" ..; done
)
ln -s x86_64-w64-mingw32-gcc-posix usr/bin/x86_64-w64-mingw32-gcc
