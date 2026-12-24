#!/bin/bash
set -euo pipefail
dest="$PWD/images"
mkdir -p "$dest"
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
mkdir -p "$root"/{bin,proc,dev,sys,tmp,system,data,mnt,cache}
cp /bin/busybox "$root/bin"
install -m 755 guest/init "$root/init"
if [ "${1:-}" = android ]; then
  install -m 755 images/busybox "$root/bin/busybox"
  ln -s system/etc "$root/etc"
  cp images/entry images/bootclasspath "$root/"
  cp images/classes.dex "$root/data/input.dex"
  install -m 755 guest/android "$root/android"
  for d in bin lib64 etc framework usr; do
    debugfs -R "rdump /$d $root/system" images/system.img 2>"$dest/$d.log"
  done
  debugfs -R "dump /build.prop $root/system/build.prop" images/system.img
  test -f "$root/system/bin/dalvikvm64"
  test -f "$root/system/lib64/libart.so"
  rm -rf "$root/system/framework/x86" "$root/system/framework/oat"
  if [ -s images/launch.dex ]; then cp images/launch.dex "$root/"; fi
  python3 trim.py "$root/system"
  rustc --edition 2024 --crate-type cdylib -C panic=abort -C opt-level=s -C link-arg=-nostdlib guest/ashmem.rs -o "$root/system/lib64/libdroidless.so"
  readelf -d "$root/system/lib64/libdroidless.so" | grep NEEDED && exit 1
  find "$root/system/bin" -type f -exec chmod +x {} +
  if [ ! -f "$root/launch.dex" ]; then rm -f "$root/system/framework/framework-res.apk"; fi
  du -sh "$root/system/"*
fi
(cd "$root" && find . -print0 | cpio --null --quiet -o -H newc --owner=0:0 | gzip -1 > "$dest/initrd.gz")

