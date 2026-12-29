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
mkdir -p "$appdir/usr/share/ovenbird" "$appdir/usr/share/glib-2.0/schemas"
cp -a /usr/share/glib-2.0/schemas/. "$appdir/usr/share/glib-2.0/schemas/"
glib-compile-schemas "$appdir/usr/share/glib-2.0/schemas"
mkdir -p "$appdir/usr/share/icons"
cp -a /usr/share/icons/Adwaita "$appdir/usr/share/icons/"
cp -a /usr/share/gtksourceview-5 "$appdir/usr/share/"
python3 packaging/appimage/prepare-glycin.py "$appdir" > "$work/loaders"
python3 packaging/appimage/stage-libraries.py "$appdir" "$work/loaders"
license_dir="$appdir/usr/share/licenses/ovenbird-glibc"
mkdir -p "$license_dir"
cp -a /usr/share/licenses/glibc/. "$license_dir/"
read -r glibc_version glibc_release < <(rpm -q --qf '%{VERSION} %{RELEASE}\n' glibc)
printf 'Corresponding Fedora source RPM:\nhttps://kojipkgs.fedoraproject.org/packages/glibc/%s/%s/src/glibc-%s-%s.src.rpm\n' \
  "$glibc_version" "$glibc_release" "$glibc_version" "$glibc_release" > "$license_dir/SOURCE.txt"
install -m755 packaging/appimage/AppRun "$appdir/AppRun"
ln -s usr/share/applications/io.github.diegopn.ovenbird.desktop "$appdir/io.github.diegopn.ovenbird.desktop"
ln -s usr/share/icons/hicolor/256x256/apps/io.github.diegopn.ovenbird.png "$appdir/io.github.diegopn.ovenbird.png"
ln -s io.github.diegopn.ovenbird.png "$appdir/.DirIcon"
export ARCH="$arch"
output="$PWD/dist/Ovenbird-${version}-${arch}.AppImage"
"$tools/appimagetool" "$appdir" "$output"
chmod +x "$output"
(cd dist && sha256sum "$(basename "$output")" > "$(basename "$output").sha256")
