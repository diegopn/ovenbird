#!/bin/sh
set -eu
export PKG_CONFIG_PATH="/usr/local/lib/pkgconfig${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}"
sh packaging/build-libpanel.sh
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
sh packaging/stage-app.sh "$work/stage" "$work/build"
install -Dm644 packaging/deb/ovenbird-archive-keyring.asc "$work/stage/usr/share/keyrings/ovenbird-archive-keyring.asc"
install -Dm644 packaging/deb/ovenbird.sources "$work/stage/usr/share/ovenbird/apt/ovenbird.sources"
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml","rb"))["package"]["version"])')
arch=$(dpkg --print-architecture)
summary=$(python3 packaging/metadata/sync.py summary)
section=$(python3 packaging/metadata/sync.py debian-section)
description=$(python3 packaging/metadata/sync.py deb-description)
mkdir -p "$work/stage/DEBIAN" "$work/debian"
install -m 755 packaging/deb/postinst "$work/stage/DEBIAN/postinst"
source_checksum=$(sha256sum packaging/deb/ovenbird.sources)
sed "s/@SOURCE_SHA256@/${source_checksum%% *}/g" packaging/deb/postrm > "$work/stage/DEBIAN/postrm"
chmod 755 "$work/stage/DEBIAN/postrm"
# dpkg-shlibdeps needs a source control file even for a manually assembled package.
cat > "$work/debian/control" <<CONTROL
Source: ovenbird
Section: $section
Priority: optional
Maintainer: Ovenbird maintainers <https://github.com/diegopn/ovenbird>
Standards-Version: 4.7.0

Package: ovenbird
Architecture: any
Description: $summary
CONTROL
(cd "$work" && dpkg-shlibdeps --ignore-missing-info -O \
  -l"$work/stage/usr/lib/ovenbird" -e"$work/stage/usr/bin/ovenbird" \
  -e"$work/stage/usr/lib/ovenbird/libpanel-1.so.1") > "$work/deps"
deps=$(sed -n 's/^shlibs:Depends=//p' "$work/deps")
test -n "$deps"
cat > "$work/stage/DEBIAN/control" <<CONTROL
Package: ovenbird
Version: $version
Architecture: $arch
Maintainer: Ovenbird maintainers <https://github.com/diegopn/ovenbird>
Section: $section
Priority: optional
Depends: $deps, unzip, libgtk-4-1 (>= 4.20), libadwaita-1-0 (>= 1.8), libgtksourceview-5-0 (>= 5.18)
$description
CONTROL
mkdir -p dist
dpkg-deb --root-owner-group --build "$work/stage" "dist/ovenbird_${version}_${arch}.deb"
