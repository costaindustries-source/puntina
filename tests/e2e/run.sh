#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Installs the application and its extension in a temporary folder and uses them in
# headless GNOME Shells, each with its own D-Bus, home and runtime directory: the
# desktop you are using is not involved.
#
# Usage: tests/e2e/run.sh BUILD_DIR [OUTPUT_DIR] [SCENARIO-LOOK...]
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
PUNTINA_BUILD=$(cd "${1:?usage: run.sh BUILD_DIR [OUTPUT_DIR] [SCENARIO-LOOK...]}" && pwd)
PUNTINA_OUTPUT=${2:-$PUNTINA_BUILD/e2e}
export PUNTINA_BUILD PUNTINA_OUTPUT PUNTINA_TESTS=$here
mkdir -p "$PUNTINA_OUTPUT"
scenarios=("${@:3}")
if ((${#scenarios[@]} == 0)); then
    scenarios=(flow-light flow-dark failures-light desktop-light placement-light
        accessible-light services-dark)
fi

# Short names: the path of a socket cannot be longer than 107 characters. The security
# profile used by confined.sh contains them too.
installed=$(mktemp -d "${TMPDIR:-/tmp}/p.XXXXXX")
trap 'rm -rf --one-file-system "$installed"' EXIT
meson install -C "$PUNTINA_BUILD" --no-rebuild --quiet --destdir "$installed" >/dev/null
# The folder does not depend on the prefix chosen for the build.
share=$(dirname "$(find "$installed" -type d -name gnome-shell)")
# Not installed for real, so the program is not where the service file says.
sed -i "s|^Exec=.*/puntina |Exec=$(dirname "$share")/bin/puntina |" \
    "$share"/dbus-1/services/*.service
# The only service of the real system: screen readers get the windows through it.
cp /usr/share/dbus-1/services/org.a11y.Bus.service "$share/dbus-1/services/"
sed "s|@SERVICES@|$share/dbus-1/services|" "$here/session-bus.conf" >"$installed/bus.conf"
# For the scenario that pretends to be the portal: GTK looks for it among the services
# that can be started.
mkdir "$installed/portal"
printf '[D-BUS Service]\nName=org.freedesktop.portal.Desktop\nExec=/bin/false\n' \
    >"$installed/portal/org.freedesktop.portal.Desktop.service"
sed "s|</servicedir>|&<servicedir>$installed/portal</servicedir>|" \
    "$installed/bus.conf" >"$installed/bus-services.conf"

# run_scenario SCRIPT LOOK
run_scenario() {
    local sandbox log=$PUNTINA_OUTPUT/$1-$2.log
    sandbox=$(mktemp -d "$installed/s.XXXXXX")
    # The same folders as in a real system, since the security profile names them.
    local home=$sandbox/home/user runtime=$sandbox/run/user/$UID
    mkdir -p "$home"/{.config,.cache,.local/share} "$runtime"
    chmod 700 "$runtime"
    local options=() unset=() choices=() bus=$installed/bus.conf
    # The other scenarios do not need the accessibility bus.
    if [[ $1 == accessible ]]; then unset+=(-u GTK_A11Y); else choices+=(GTK_A11Y=none); fi
    # This one gets the style from the settings of the desktop.
    if [[ $1 == services ]]; then
        unset+=(-u ADW_DEBUG_COLOR_SCHEME)
        bus=$installed/bus-services.conf
    else
        choices+=(ADW_DEBUG_COLOR_SCHEME="prefer-$2")
    fi
    if [[ $1 == placement ]]; then
        printf '#!/bin/sh\nexec "$@" --virtual-monitor 1024x768\n' >"$sandbox/two-monitors"
        chmod +x "$sandbox/two-monitors"
        options=(--wrap "$sandbox/two-monitors")
    fi
    # The inner shell, not this one, must expand the address of the private bus.
    # shellcheck disable=SC2016
    env -u DISPLAY -u WAYLAND_DISPLAY -u DBUS_SESSION_BUS_ADDRESS \
        "${unset[@]}" "${choices[@]}" HOME="$home" XDG_RUNTIME_DIR="$runtime" \
        XDG_CONFIG_HOME="$home/.config" XDG_CACHE_HOME="$home/.cache" \
        XDG_DATA_HOME="$home/.local/share" PUNTINA_DATA="$home/.local/share" \
        PATH="$(dirname "$share")/bin:$PATH" \
        XDG_DATA_DIRS="$share:/usr/local/share:/usr/share" \
        GSETTINGS_SCHEMA_DIR="$PUNTINA_BUILD/data" \
        PUNTINA_LOOK="$2" \
        timeout 75 dbus-run-session --config-file="$bus" -- \
        sh -c 'DBUS_SYSTEM_BUS_ADDRESS=$DBUS_SESSION_BUS_ADDRESS exec "$@"' sh \
        gnome-shell-test-tool --headless "${options[@]}" \
        --extra-filter io.github.costaindustries_source.Puntina \
        "$here/$1.js" >"$log" 2>&1 || true
    echo "== $1 ($2)"
    grep -E '^(ok|NOT OK|RESULT)|Script failed|Timed out|Puntina:|puntina-WARNING|(Gtk|Adwaita|GLib[^ ]*)-(CRITICAL|WARNING)' "$log" || true
    grep -q '^RESULT: PASS' "$log"
}

pids=()
for scenario in "${scenarios[@]}"; do
    run_scenario "${scenario%-*}" "${scenario##*-}" &
    pids+=($!)
done
status=0
for pid in "${pids[@]}"; do
    wait "$pid" || status=1
done
exit $status
