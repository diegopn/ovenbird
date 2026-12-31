#!/bin/bash
set -euo pipefail

assets=$(realpath "$1")
site=$(realpath "$2")
mkdir -p "$site/apt/pool/main/o/ovenbird" "$site/rpm/fedora/44"
fingerprint=$(gpg --batch --with-colons --list-secret-keys | awk -F: '$1 == "fpr" {print $10; exit}')
test -n "$fingerprint"
public_fingerprint=$(gpg --batch --show-keys --with-colons packaging/deb/ovenbird-archive-keyring.asc |
  awk -F: '$1 == "fpr" {print $10; exit}')
test "$fingerprint" = "$public_fingerprint" || {
  echo 'Repository signing key does not match the key shipped in the DEB' >&2
  exit 1
}
gpg --batch --armor --export "$fingerprint" > "$site/ovenbird-signing-key.asc"

for package in "$assets"/*.rpm; do
  rpmsign --define "_gpg_name $fingerprint" --define "__gpg /usr/bin/gpg" --addsign "$package"
done

cp "$assets"/*.deb "$site/apt/pool/main/o/ovenbird/"
cd "$site/apt"
for arch in amd64 arm64; do
  directory="dists/ubuntu-26.04/main/binary-$arch"
  mkdir -p "$directory"
  dpkg-scanpackages --arch "$arch" pool /dev/null > "$directory/Packages"
  gzip -n -c "$directory/Packages" > "$directory/Packages.gz"
done
cd dists/ubuntu-26.04
apt-ftparchive -o APT::FTPArchive::Release::Origin=Ovenbird \
  -o APT::FTPArchive::Release::Label=Ovenbird \
  -o APT::FTPArchive::Release::Suite=ubuntu-26.04 \
  -o APT::FTPArchive::Release::Codename=ubuntu-26.04 \
  -o APT::FTPArchive::Release::Architectures="amd64 arm64" \
  -o APT::FTPArchive::Release::Components=main release . > Release
gpg --batch --yes --local-user "$fingerprint" --clearsign --output InRelease Release
gpg --batch --yes --local-user "$fingerprint" --armor --detach-sign --output Release.gpg Release

for arch in x86_64 aarch64; do
  directory="$site/rpm/fedora/44/$arch"
  mkdir -p "$directory"
  cp "$assets"/*."$arch".rpm "$directory/"
  createrepo_c "$directory"
  gpg --batch --yes --local-user "$fingerprint" --armor --detach-sign \
    --output "$directory/repodata/repomd.xml.asc" "$directory/repodata/repomd.xml"
done
printf 'Ovenbird package repositories\n' > "$site/index.html"
