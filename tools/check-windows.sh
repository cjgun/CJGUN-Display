#!/usr/bin/env bash
# Reject broken x64 TLS fixups before an EXE is packaged.
set -euo pipefail
export LC_ALL=C
info=$(x86_64-w64-mingw32-objdump -p "${1:?expected a Windows x64 executable}")
awk '
/file format pei-x86-64/ { x64=1 }
/DYNAMIC_BASE/ { aslr=1 }
/Thread Storage Directory/ && $3 !~ /^0+$/ { tls=1 }
/\] DIR64/ { wide++ }
/\] HIGHLOW/ { narrow++ }
END {
  printf "x64=%d ASLR=%d TLS=%d DIR64=%d HIGHLOW=%d\n", x64, aslr, tls, wide, narrow
  if (!x64 || !aslr || !tls || !wide || narrow) exit 1
}' <<< "$info"
