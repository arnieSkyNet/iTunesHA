#!/usr/bin/env bash
set -euo pipefail
export LC_ALL=C

binary=$1
layout=$(arm-linux-gnueabihf-readelf -h -l -A "$binary")
printf '%s\n' "$layout"
grep -Eq 'Class:[[:space:]]+ELF32' <<< "$layout"
grep -Eq 'Machine:[[:space:]]+ARM$' <<< "$layout"
grep -Fq 'hard-float ABI' <<< "$layout"
grep -Eq 'Tag_CPU_arch: v7$' <<< "$layout"
grep -Fq 'Requesting program interpreter: /lib/ld-linux-armhf.so.3' <<< "$layout"

symbols=$(arm-linux-gnueabihf-readelf --version-info "$binary")
versions=$(grep -oE 'GLIBC_[0-9]+(\.[0-9]+)+' <<< "$symbols" | sort -Vu)
highest=$(tail -n 1 <<< "$versions")
printf 'Highest required glibc version: %s\n' "$highest"
if grep -Fq GLIBC_PRIVATE <<< "$symbols" ||
    [[ $(printf '%s\n' "$highest" GLIBC_2.36 | sort -V | tail -n 1) != GLIBC_2.36 ]]; then
    echo 'ARMv7 executable exceeds the Debian Bookworm glibc baseline.' >&2
    exit 1
fi
