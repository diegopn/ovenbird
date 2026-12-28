#!/bin/sh
set -eu
# Run only in the isolated package build environment.
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
curl -fsSL https://download.gnome.org/sources/libpanel/1.10/libpanel-1.10.4.tar.xz -o "$work/libpanel.tar.xz"
echo "593888a7691f0af8aaa6e193c9e14afa86a810c0c2f27515c6d813f18733b1cd  $work/libpanel.tar.xz" | sha256sum -c -
tar -xf "$work/libpanel.tar.xz" -C "$work"
meson setup "$work/build" "$work/libpanel-1.10.4" --prefix=/usr/local --libdir=lib \
  -Ddocs=disabled -Dinstall-examples=false -Dintrospection=disabled -Dvapi=false
meson compile -C "$work/build"
meson install -C "$work/build"
install -Dm644 "$work/libpanel-1.10.4/COPYING" /usr/local/share/licenses/ovenbird/libpanel-LGPL-3.0.txt
