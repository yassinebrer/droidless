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
fi
bash make-initrd.sh android
