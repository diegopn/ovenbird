#!/bin/sh
set -eu
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml","rb"))["package"]["version"])')
top=$(mktemp -d)
trap 'rm -rf "$top"' EXIT
mkdir -p "$top/SOURCES" "$top/SPECS" dist
git -c safe.directory="$PWD" archive --prefix="ovenbird-$version/" HEAD > "$top/source.tar"
gzip -c "$top/source.tar" > "$top/SOURCES/ovenbird-$version.tar.gz"
rpmbuild -bb --define "_topdir $top" --define "ovenbird_version $version" packaging/rpm/ovenbird.spec
find "$top/RPMS" -type f -name '*.rpm' -exec cp {} dist/ \;
