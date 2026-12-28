#!/bin/bash
set -euo pipefail
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
appdir="$work/Ovenbird.AppDir"
tools="$work/tools"
mkdir -p "$appdir" dist
sh packaging/appimage/download-tools.sh "$tools"
export APPIMAGE_EXTRACT_AND_RUN=1
# linuxdeploy's bundled strip cannot process Fedora's .relr.dyn sections.
export NO_STRIP=1
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml","rb"))["package"]["version"])')
arch=$(uname -m)

meson setup "$work/build" --prefix=/usr --buildtype=release
meson compile -C "$work/build"
DESTDIR="$appdir" meson install -C "$work/build" --no-rebuild

mkdir -p "$appdir/usr/share/ovenbird" "$appdir/usr/share/glib-2.0/schemas"
cp -a /usr/share/glib-2.0/schemas/. "$appdir/usr/share/glib-2.0/schemas/"
glib-compile-schemas "$appdir/usr/share/glib-2.0/schemas"
mkdir -p "$appdir/usr/share/icons"
cp -a /usr/share/icons/Adwaita "$appdir/usr/share/icons/"
if [ -f /usr/share/icons/hicolor/index.theme ]; then
  cp /usr/share/icons/hicolor/index.theme "$appdir/usr/share/icons/hicolor/"
fi

python3 packaging/appimage/prepare-glycin.py "$appdir" > "$work/loaders"
args=(--appdir "$appdir" --executable "$appdir/usr/bin/ovenbird"
  --executable "$(command -v unzip)" --executable "$(command -v bwrap)"
  --desktop-file "$PWD/data/io.github.diegopn.ovenbird.desktop"
  --icon-file "$PWD/data/io.github.diegopn.ovenbird.svg")
while IFS= read -r loader; do args+=(--executable "$loader"); done < "$work/loaders"
"$tools/linuxdeploy" "${args[@]}"
# linuxdeploy excludes these libraries by default. GTK needs the versions
# used at build time, especially on minimal installations.
for lib in libharfbuzz.so.0 libfribidi.so.0 libfontconfig.so.1 libfreetype.so.6 \
  libz.so.1 libexpat.so.1 libstdc++.so.6 libgmp.so.10 libgpg-error.so.0 libcom_err.so.2; do
  source_lib=$(ldconfig -p | awk -v name="$lib" '$1 == name {print $NF; exit}')
  if [ -n "$source_lib" ]; then cp -L "$source_lib" "$appdir/usr/lib/$lib"; fi
done
rm -f "$appdir/AppRun"
install -m755 packaging/appimage/AppRun "$appdir/AppRun"
export ARCH="$arch"
output="$PWD/dist/Ovenbird-${version}-${arch}.AppImage"
"$tools/appimagetool" "$appdir" "$output"
chmod +x "$output"
(cd dist && sha256sum "$(basename "$output")" > "$(basename "$output").sha256")
