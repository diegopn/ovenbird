#!/bin/sh
set -eu

if [ "${1:-}" = --session ]; then
  log=$(mktemp)
  trap 'if [ -n "${pid:-}" ]; then kill "$pid" 2>/dev/null || true; fi; cat "$log"; rm -f "$log"' EXIT
  snap run ovenbird >"$log" 2>&1 &
  pid=$!
  for attempt in $(seq 1 60); do
    if ! kill -0 "$pid" 2>/dev/null; then
      echo 'Snap exited before showing a window' >&2
      exit 1
    fi
    if gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
      --method org.freedesktop.DBus.NameHasOwner io.github.diegopn.ovenbird 2>/dev/null | grep -q true &&
      xdotool search --onlyvisible --name '[Oo]venbird' >/dev/null 2>&1; then
      echo 'Ovenbird registered its D-Bus name and displayed a window under strict confinement'
      exit 0
    fi
    sleep 1
  done
  echo 'Timed out waiting for the D-Bus name and visible window' >&2
  exit 1
fi

package=$1
for provider in gnome-core26 mesa-2604 gtk-common-themes; do
  snap list "$provider" >/dev/null 2>&1 || sudo snap install "$provider"
done
sudo snap install --dangerous "$package"
snap list ovenbird
snap connections ovenbird
for connection in 'gnome-core26 gnome-core26:gnome-core26' 'gpu-2604 mesa-2604:gpu-2604'; do
  set -- $connection
  sudo snap connect "ovenbird:$1" "$2"
done
runtime=$(mktemp -d)
trap 'rm -rf "$runtime"' EXIT
export XDG_RUNTIME_DIR="$runtime"
xvfb-run -a dbus-run-session -- sh "$0" --session
