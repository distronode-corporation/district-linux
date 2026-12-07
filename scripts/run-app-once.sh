#!/usr/bin/env bash

# SPDX-FileCopyrightText: Distronode Corporation
#
# SPDX-License-Identifier: Apache-2.0

# Starts the real app once, waits for its first window, and quits it the way a
# person's Ctrl+Q does, so the start-up wiring the smoke test cannot reach runs
# in CI (issue #131): XDG directories, the device id, the keyring, the network
# client, the runtime, logind's sleep watch and the GTK application's lifecycle.
#
#   xvfb-run -a dbus-run-session -- scripts/run-app-once.sh target/debug/district-ai
#
# Run it inside a display and a private session bus, as above. It needs gdbus
# (libglib2.0-bin) and gnome-keyring. Under `cargo llvm-cov show-env` the binary
# writes its coverage profile as it exits, so the app must quit by itself:
# killing it would write nothing. It quits through its own `quit` action, which
# GApplication exports on the session bus (org.gtk.Actions), so nothing in the
# app exists for this script.
#
# The directories are throwaway ones, and the keyring is a new one unlocked with
# a throwaway password, so no prompt can block the start. The app talks to no
# server before someone signs in.
set -euo pipefail

app="${1:?usage: $0 path/to/district-ai}"
app_id="com.distronode.DistrictAI"
object="/com/distronode/DistrictAI"

home="$(mktemp -d)"
trap 'rm -rf "$home"' EXIT
export XDG_CONFIG_HOME="$home/config" XDG_DATA_HOME="$home/data" \
  XDG_CACHE_HOME="$home/cache" XDG_STATE_HOME="$home/state"
mkdir -p "$XDG_CONFIG_HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME" "$XDG_STATE_HOME"

# --unlock reads the new keyring's password from standard input and creates it
# unlocked; its output is environment for the old GNOME session, not needed on
# a session bus.
printf 'not a secret' | gnome-keyring-daemon --unlock --components=secrets >/dev/null

# The time limit only stops a hung app from holding the job; a run it cuts
# short fails below, because the exit status is not 0.
timeout 120 "$app" &
pid=$!

# The first window: GtkApplication exports each of its windows on the bus as
# <object>/window/<n> once it is added, so the window is up when one is listed.
# The name's owner is asked for first, through the bus itself, because a call
# to an unowned name would start the app a second time wherever its D-Bus
# service file is installed.
window_up() {
  gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
    --method org.freedesktop.DBus.NameHasOwner "$app_id" 2>/dev/null | grep -q true &&
    gdbus introspect --session --dest "$app_id" --object-path "$object/window" 2>/dev/null |
    grep -q 'node [0-9]'
}
for _ in $(seq 1 60); do
  window_up && break
  kill -0 "$pid" 2>/dev/null || break
  sleep 1
done
if ! window_up; then
  echo "run-app-once: no window from $app within 60 s" >&2
  kill "$pid" 2>/dev/null || true
  wait "$pid" || true
  exit 1
fi
# Let the first frame and the start-up's own reads settle before quitting.
sleep 3

gdbus call --session --dest "$app_id" --object-path "$object" \
  --method org.gtk.Actions.Activate quit '[]' '{}' >/dev/null
status=0
wait "$pid" || status=$?
if [ "$status" -ne 0 ]; then
  echo "run-app-once: $app exited with status $status" >&2
  exit 1
fi
echo "run-app-once: $app showed its window and quit cleanly"
