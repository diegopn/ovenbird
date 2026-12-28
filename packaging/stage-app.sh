#!/bin/sh
set -eu
# PKG_CONFIG_PATH must include the private libpanel installed by build-libpanel.sh.
stage=$1
build=$2
meson setup "$build" --prefix=/usr --buildtype=release
meson compile -C "$build"
DESTDIR="$stage" meson install -C "$build" --no-rebuild
mkdir -p "$stage/usr/lib/ovenbird"
cp -a /usr/local/lib/libpanel-1.so* "$stage/usr/lib/ovenbird/"
install -Dm644 /usr/local/share/licenses/ovenbird/libpanel-LGPL-3.0.txt "$stage/usr/share/licenses/ovenbird/libpanel-LGPL-3.0.txt"
patchelf --set-rpath '$ORIGIN/../lib/ovenbird' "$stage/usr/bin/ovenbird"
