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
# a random throwaway password, so no prompt can block the start. The app talks
# to no server before someone signs in. Every call to the app goes to the unique
# bus name of the copy this script started, which D-Bus never activates, so a
# machine with the app's D-Bus service file installed can never get a second
# copy started behind the script's back.
set -euo pipefail

app="${1:?usage: $0 path/to/district-ai}"
app_id="com.distronode.DistrictAI"
object="/com/distronode/DistrictAI"

home="$(mktemp -d)"
trap 'rm -rf "$home"' EXIT
export XDG_CONFIG_HOME="$home/config" XDG_DATA_HOME="$home/data" \
  XDG_CACHE_HOME="$home/cache" XDG_STATE_HOME="$home/state"
mkdir -p "$XDG_CONFIG_HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME" "$XDG_STATE_HOME"

bus_call() {
  gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
    --method "org.freedesktop.DBus.$1" "$2" 2>/dev/null
}

# --unlock reads the new keyring's password from standard input and creates it
# unlocked; its output is environment for the old GNOME session, not needed on
# a session bus. Its control socket goes under $home: by default it would
# replace the one in $XDG_RUNTIME_DIR, which on a desktop is the running
# keyring's. The app is started only once the keyring owns its bus name, or it
# would fall back to keeping the session in memory.
mkdir -m 700 "$home/keyring"
head -c 24 /dev/urandom | base64 |
  gnome-keyring-daemon --unlock --components=secrets --control-directory="$home/keyring" >/dev/null
for _ in $(seq 1 20); do
  bus_call NameHasOwner org.freedesktop.secrets | grep -q true && break
  sleep 0.5
done
if ! bus_call NameHasOwner org.freedesktop.secrets | grep -q true; then
  echo "run-app-once: the keyring did not take org.freedesktop.secrets within 10 s" >&2
  exit 1
fi

# The time limit only stops a hung app from holding the job; a run it cuts
# short fails below, because the exit status is not 0.
timeout 120 "$app" &
pid=$!

# The first window: GtkApplication exports each of its windows on the bus as
# <object>/window/<n> once it is added, so the window is up when one is listed.
# The well-known name's owner is asked of the bus itself (which never starts
# anything), and the app is then addressed by that unique name.
owner=""
window_up() {
  owner="$(bus_call GetNameOwner "$app_id" | sed -nE "s/^\('([^']+)',\)\$/\1/p")"
  [ -n "$owner" ] &&
    gdbus introspect --session --dest "$owner" --object-path "$object/window" 2>/dev/null |
    grep -q 'node [0-9]'
}
for _ in $(seq 1 60); do
  window_up && break
  if ! kill -0 "$pid" 2>/dev/null; then
    status=0
    wait "$pid" || status=$?
    echo "run-app-once: $app exited with status $status before showing a window" >&2
    exit 1
  fi
  sleep 1
done
if ! window_up; then
  echo "run-app-once: no window from $app within 60 s" >&2
  kill "$pid" 2>/dev/null || true
  wait "$pid" || true
  exit 1
fi
# A margin, not a readiness signal: everything launch() does before the
# window (the directories, the device id, the keyring, the clients, the
# runtime) has already run by now. What is left is the sleep watch the runtime
# spawns, which connects to logind in milliseconds; quitting before it does
# would only leave its lines unmeasured, never fail the run.
sleep 3

# Sent to the unique name: if the app has gone, the call fails, and so does
# the script.
gdbus call --session --dest "$owner" --object-path "$object" \
  --method org.gtk.Actions.Activate quit '[]' '{}' >/dev/null
status=0
wait "$pid" || status=$?
if [ "$status" -ne 0 ]; then
  echo "run-app-once: $app exited with status $status" >&2
  exit 1
fi
echo "run-app-once: $app showed its window and quit cleanly"
