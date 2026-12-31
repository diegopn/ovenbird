#!/bin/sh
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
wrapper="$root/flatpak/without-fuse"
builder=$(command -v flatpak-builder) || {
  printf '%s\n' 'flatpak-builder was not found.' >&2
  exit 1
}

if [ "$builder" = "$wrapper/flatpak-builder" ]; then
  builder=${OVENBIRD_FLATPAK_BUILDER:?Original flatpak-builder path is missing}
fi

export OVENBIRD_FLATPAK_BUILDER="$builder"
export PATH="$wrapper:$PATH"

command -v bwrap >/dev/null || {
  printf '%s\n' 'bwrap was not found.' >&2
  exit 1
}
umask 077
temporary="$root/.ovenbird-build/builder-tmp"
mkdir -p "$temporary"

# Flatpak writes its seccomp filter to /tmp even when TMPDIR is set.
set -- gnome-builder --standalone --project="$root" "$@"
if [ -n "${XAUTHORITY:-}" ] && [ -f "$XAUTHORITY" ] && [ "${XAUTHORITY#/tmp/}" != "$XAUTHORITY" ]; then
  set -- --ro-bind "$XAUTHORITY" "$XAUTHORITY" -- "$@"
else
  set -- -- "$@"
fi
exec bwrap --bind / / --dev-bind /dev /dev --bind "$temporary" /tmp \
  --ro-bind-try /tmp/.X11-unix /tmp/.X11-unix \
  --ro-bind-try /tmp/.ICE-unix /tmp/.ICE-unix \
  --setenv TMPDIR /tmp "$@"
