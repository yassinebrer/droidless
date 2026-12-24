#!/bin/bash
set -euo pipefail
dest="$PWD/images"
mkdir -p "$dest"
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
mkdir -p "$root"/{bin,proc,dev,sys,tmp,system,data,mnt,cache}
cp /bin/busybox "$root/bin"
install -m 755 guest/init "$root/init"
(cd "$root" && find . -print0 | cpio --null --quiet -o -H newc --owner=0:0 | gzip -1 > "$dest/initrd.gz")

