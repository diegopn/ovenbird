#!/bin/sh
set -eu
arch=$(uname -m)
case "$arch" in
  x86_64) tool_sha=e8c1169c4af66c3184d7ee110713d4be04befe671fa358e2c1591ee840553b03 ;;
  aarch64) tool_sha=d6a061996de690434996c2a523eafedd0a23780aaf02d69ce364537e71607e94 ;;
  *) echo "Unsupported architecture: $arch" >&2; exit 1 ;;
esac
dir=$1
mkdir -p "$dir"
curl -fsSL "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-$arch.AppImage" -o "$dir/appimagetool"
echo "$tool_sha  $dir/appimagetool" | sha256sum -c -
chmod +x "$dir/appimagetool"
