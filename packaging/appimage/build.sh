#!/bin/bash
set -euo pipefail
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
appdir="$work/Ovenbird.AppDir"
tools="$work/tools"
mkdir -p "$appdir" dist
sh packaging/appimage/download-tools.sh "$tools"
export APPIMAGE_EXTRACT_AND_RUN=1
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml","rb"))["package"]["version"])')
arch=$(uname -m)

meson setup "$work/build" --prefix=/usr --buildtype=release
meson compile -C "$work/build"
DESTDIR="$appdir" meson install -C "$work/build" --no-rebuild

loader_dir="$appdir/usr/lib/gdk-pixbuf-2.0/loaders"
mkdir -p "$loader_dir" "$appdir/usr/share/ovenbird" "$appdir/usr/share/glib-2.0/schemas"
system_loaders=$(pkg-config --variable=gdk_pixbuf_moduledir gdk-pixbuf-2.0)
cp -a "$system_loaders"/*.so "$loader_dir/"
cp -a /usr/share/glib-2.0/schemas/. "$appdir/usr/share/glib-2.0/schemas/"
glib-compile-schemas "$appdir/usr/share/glib-2.0/schemas"
mkdir -p "$appdir/usr/share/icons"
cp -a /usr/share/icons/Adwaita "$appdir/usr/share/icons/"
if [ -f /usr/share/icons/hicolor/index.theme ]; then
  cp /usr/share/icons/hicolor/index.theme "$appdir/usr/share/icons/hicolor/"
fi

query=$(command -v gdk-pixbuf-query-loaders || true)
if [ -z "$query" ]; then
  query=$(find /usr/lib64 /usr/lib /usr/libexec -name gdk-pixbuf-query-loaders -type f -print -quit 2>/dev/null || true)
fi
test -n "$query"
"$query" "$loader_dir"/*.so | sed "s|$appdir|@APPDIR@|g" > "$appdir/usr/share/ovenbird/loaders.cache.in"
grep -q '@APPDIR@' "$appdir/usr/share/ovenbird/loaders.cache.in"

args=(--appdir "$appdir" --executable "$appdir/usr/bin/ovenbird"
  --executable "$(command -v unzip)"
  --desktop-file "$PWD/data/io.github.diegopn.ovenbird.desktop"
  --icon-file "$PWD/data/io.github.diegopn.ovenbird.svg")
for loader in "$loader_dir"/*.so; do args+=(--library "$loader"); done
"$tools/linuxdeploy" "${args[@]}"
rm -f "$appdir/AppRun"
install -m755 packaging/appimage/AppRun "$appdir/AppRun"
export ARCH="$arch"
output="$PWD/dist/Ovenbird-${version}-${arch}.AppImage"
"$tools/appimagetool" "$appdir" "$output"
chmod +x "$output"
(cd dist && sha256sum "$(basename "$output")" > "$(basename "$output").sha256")
