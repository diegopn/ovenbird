#!/bin/sh
set -eu
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml","rb"))["package"]["version"])')
top=$(mktemp -d)
trap 'rm -rf "$top"' EXIT
mkdir -p "$top/SOURCES" "$top/SPECS" dist
# Include the stamped working tree, whose versions differ from HEAD in release builds.
git -c safe.directory="$PWD" ls-files -z > "$top/files"
test -s "$top/files"
tar -cf "$top/source.tar" --null --files-from="$top/files" \
  --transform "flags=r;s,^,ovenbird-$version/,"
repository=0
if [ -d packaging/linux-repository ]; then
  repository=1
  tar -rf "$top/source.tar" --transform "flags=r;s,^,ovenbird-$version/," packaging/linux-repository
fi
gzip -c "$top/source.tar" > "$top/SOURCES/ovenbird-$version.tar.gz"
rpmbuild -bb --define "_topdir $top" --define "ovenbird_version $version" \
  --define "ovenbird_repository $repository" --define "_rpmformat 4" packaging/rpm/ovenbird.spec
find "$top/RPMS" -type f -name '*.rpm' -exec cp {} dist/ \;
