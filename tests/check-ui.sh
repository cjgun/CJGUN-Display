#!/usr/bin/env bash
set -eu
bin="$1"
out="$2"
mkdir -p "$out"
for name in magma north pulsar telemetry magma-portrait north-portrait pulsar-landscape telemetry-landscape; do
    "$bin" --render "themes/$name.cjtheme" "$out/$name-cover.png"
    "$bin" --wire "themes/$name.cjtheme" "$out/$name-wire.png" > "$out/$name-stats.txt"
done
export FRAME_US="$(awk '{print $2}' "$out/pulsar-stats.txt")"
node tests/browser.cjs "$out"
if test -n "${SITE:-}"; then "$bin" --render "$out/browser.cjtheme" "$out/browser.png"; fi
