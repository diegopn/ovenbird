#!/bin/sh
set -eu
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml","rb"))["package"]["version"])')
top=$(mktemp -d)
trap 'rm -rf "$top"' EXIT
mkdir -p "$top/SOURCES" "$top/SPECS" dist
git -c safe.directory="$PWD" archive --prefix="ovenbird-$version/" HEAD > "$top/source.tar"
tar -rf "$top/source.tar" --transform "s,^,ovenbird-$version/," \
  Cargo.toml Cargo.lock meson.build data/io.github.diegopn.ovenbird.metainfo.xml
repository=0
if [ -d packaging/linux-repository ]; then
  repository=1
  tar -rf "$top/source.tar" --transform "s,^,ovenbird-$version/," packaging/linux-repository
fi
gzip -c "$top/source.tar" > "$top/SOURCES/ovenbird-$version.tar.gz"
rpmbuild -bb --define "_topdir $top" --define "ovenbird_version $version" \
  --define "ovenbird_repository $repository" --define "_rpmformat 4" packaging/rpm/ovenbird.spec
find "$top/RPMS" -type f -name '*.rpm' -exec cp {} dist/ \;
