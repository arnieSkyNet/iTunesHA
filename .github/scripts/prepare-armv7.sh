#!/usr/bin/env bash
set -euo pipefail

work=$(mktemp -d "$RUNNER_TEMP/itunesha-armv7.XXXXXX")
mkdir "$work/sysroot"
cd "$work"
base=https://deb.debian.org/debian/pool/main/c/cross-toolchain-base
runtime=libc6-armhf-cross_2.36-8cross1_all.deb
development=libc6-dev-armhf-cross_2.36-8cross1_all.deb
for package in "$runtime" "$development"; do
    curl --fail --silent --show-error --location --retry 3 "$base/$package" --output "$package"
done
sha256sum --check <<EOF_SUMS
bd4c250aef23a6145ad2749f7a54e0dca1c13bd520a34a8b3ba831284da93dc3  $runtime
e15fbc0c42bc12ef4fc809aac3780cf5fb455c40691a0ad1fbb591d49898d8dc  $development
EOF_SUMS
for package in "$runtime" "$development"; do
    dpkg-deb --extract "$package" "$work/sysroot"
done

cat > "$work/linker" <<'EOF_LINKER'
#!/bin/sh
set -eu
root="$(dirname "$0")/sysroot"
lib="$root/usr/arm-linux-gnueabihf/lib"
exec arm-linux-gnueabihf-gcc --sysroot="$root" -B"$lib/" -L"$lib" "$@"
EOF_LINKER
chmod 700 "$work/linker"
printf 'CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABIHF_LINKER=%s\n' "$work/linker" >> "$GITHUB_ENV"
