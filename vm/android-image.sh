#!/bin/bash
# Build a private runtime image from an Android 7.1.1 x86_64 system archive.
set -euo pipefail
archive=${1:?pass the x86_64 API 25 revision 1 system image zip}
echo "746d233fcb2241cc0e599175cb0e909dee6c296c003003af6c8fefa6dea1b185  $archive" | sha256sum -c -
mkdir -p images
unzip -p "$archive" x86_64/system.img > images/system.img
unzip -p "$archive" x86_64/ramdisk.img | gzip -dc | cpio -i --to-stdout init.environ.rc | awk '$2=="BOOTCLASSPATH"{print $3}' > images/bootclasspath
test -s images/bootclasspath
if [ -z "${2:-}" ]; then
  d8=$(find "$ANDROID_HOME/build-tools" -name d8 | sort -V | tail -1)
  javac --release 8 -d images guest/Probe.java
  "$d8" --min-api 25 --output images images/Probe.class
else
  cp "$2" images/classes.dex
  [ "$(head -c 3 images/classes.dex)" = dex ] || { echo "Expected DEX" >&2; exit 1; }
fi
entry=${3:-Probe}
[[ "$entry" =~ ^[a-zA-Z_][a-zA-Z_0-9.]*$ ]] || { echo "Invalid main class" >&2; exit 1; }
printf '%s' "$entry" > images/entry
unzip -p "$archive" x86_64/kernel-ranchu > images/android-kernel
curl -fsSL --retry 2 https://dl-cdn.alpinelinux.org/alpine/v3.20/main/x86_64/busybox-static-1.36.1-r31.apk -o images/tools.apk
echo '1ca8a2894b073edea2a04231f335ad48795f92617c5eacae59458c51202068ed  images/tools.apk' | sha256sum -c -
tar --ignore-zeros -xOzf images/tools.apk bin/busybox.static > images/busybox
bash make-initrd.sh android
