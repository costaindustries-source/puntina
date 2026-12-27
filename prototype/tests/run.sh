#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Runs the prototype inside a headless GNOME Shell with its own D-Bus, home and
# runtime directory. The private bus also stands in for the system bus, so the
# test shell cannot reach logind, GDM or polkit of the desktop you are using.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
export PUNTINA_PROTOTYPE_DIR=${here%/tests}
export PUNTINA_OUTPUT_DIR=${1:-$PUNTINA_PROTOTYPE_DIR/output}
sandbox=$(mktemp -d "${TMPDIR:-/tmp}/puntina.XXXXXX")
trap 'rm -rf --one-file-system "$sandbox"' EXIT

mkdir -p "$PUNTINA_OUTPUT_DIR" "$sandbox"/{home,run,config,cache,data}
chmod 700 "$sandbox/run"
export PUNTINA_APP_DATA=$sandbox/data

gnome-extensions pack --force --out-dir "$sandbox" "$PUNTINA_PROTOTYPE_DIR/extension" >/dev/null
extension=$(echo "$sandbox"/*.shell-extension.zip)

status=0
for session in 1-pin-and-move 2-after-login; do
    log=$PUNTINA_OUTPUT_DIR/$session.log
    env -u DISPLAY -u WAYLAND_DISPLAY -u DBUS_SESSION_BUS_ADDRESS \
        HOME="$sandbox/home" XDG_RUNTIME_DIR="$sandbox/run" \
        XDG_CONFIG_HOME="$sandbox/config" XDG_CACHE_HOME="$sandbox/cache" \
        XDG_DATA_HOME="$sandbox/data" GSETTINGS_BACKEND=memory \
        timeout 120 dbus-run-session --config-file="$here/session-bus.conf" -- \
        sh -c 'DBUS_SYSTEM_BUS_ADDRESS=$DBUS_SESSION_BUS_ADDRESS exec "$@"' sh \
        gnome-shell-test-tool --headless \
        --extra-filter io.github.costaindustries_source.Puntina \
        --extension "$extension" "$here/$session.js" >"$log" 2>&1 || status=1
    grep -E '^(ok|NOT OK|RESULT)|Script failed|Timed out|Puntina:' "$log" || true
    grep -q '^RESULT .*PASS' "$log" || { echo "FAILED: see $log"; status=1; break; }
done
exit $status
