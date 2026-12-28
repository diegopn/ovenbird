#!/bin/sh
set -eu
arch=$(uname -m)
case "$arch" in
  x86_64)
    deploy_sha=c20cd71e3a4e3b80c3483cef793cda3f4e990aca14014d23c544ca3ce1270b4d
    tool_sha=e8c1169c4af66c3184d7ee110713d4be04befe671fa358e2c1591ee840553b03 ;;
  aarch64)
    deploy_sha=620095110d693282b8ebeb244a95b5e911cf8f65f76c88b4b47d16ae6346fcff
    tool_sha=d6a061996de690434996c2a523eafedd0a23780aaf02d69ce364537e71607e94 ;;
  *) echo "Unsupported architecture: $arch" >&2; exit 1 ;;
esac
dir=$1
mkdir -p "$dir"
curl -fsSL "https://github.com/linuxdeploy/linuxdeploy/releases/download/1-alpha-20251107-1/linuxdeploy-$arch.AppImage" -o "$dir/linuxdeploy"
curl -fsSL "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-$arch.AppImage" -o "$dir/appimagetool"
echo "$deploy_sha  $dir/linuxdeploy" | sha256sum -c -
echo "$tool_sha  $dir/appimagetool" | sha256sum -c -
chmod +x "$dir/linuxdeploy" "$dir/appimagetool"
