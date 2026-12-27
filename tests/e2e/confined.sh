#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Runs the tests again with the application under its AppArmor profile, then checks that
# the profile really stops what it should. Only loading and removing the profile needs
# the password: it has another name and only applies to the temporary copy of Puntina.
#
# Usage: tests/e2e/confined.sh BUILD_DIR [OUTPUT_DIR] [SCENARIO-LOOK...]
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
build=${1:?usage: confined.sh BUILD_DIR [OUTPUT_DIR] [SCENARIO-LOOK...]}
output=${2:-$build/e2e-confined}
scenarios=("${@:3}")
mkdir -p "$output"
output=$(cd "$output" && pwd)
name=puntina-test
temporary=$(cd "${TMPDIR:-/tmp}" && pwd -P)
profile=$output/$name.profile

# The profile of the package, for programs and folders in other places.
python3 -I - "$here/../../debian/puntina.apparmor" "$profile" "$name" "$temporary" \
    "$(cd "$build" && pwd -P)" <<'PYTHON'
import sys

source, target, name, temporary, build = sys.argv[1:]
program = f"{temporary}/p.*/usr/{{,local/}}bin/puntina{{,-probe}}"
text = open(source).read()


def replace(old, new):
    global text
    assert text.count(old) == 1, old
    text = text.replace(old, new)


replace("include <tunables/global>\n", f"""include <tunables/global>
@{{HOMEDIRS}}+={temporary}/p.*/s.*/home/
@{{run}}+={temporary}/p.*/s.*/run/
""")
replace("profile puntina /usr/bin/puntina {\n", f"""profile {name} {program} {{
  {program} mr,
  {temporary}/p.*/usr/{{,local/}}share/** r,
  owner @{{run}}/user/*/gnome-shell-test-display rw,
  # Development builds take translations and settings from here.
  {build}/po/** r,
  {build}/data/gschemas.compiled r,
  # GNOME's tool replaces dconf with a file.
  /etc/glib-2.0/settings/{{,**}} r,
  owner {temporary}/tmp*/config/{{,**}} rw,
""")
open(target, "w").write(text)
PYTHON
apparmor_parser --skip-kernel-load --skip-cache "$profile"

folder=$(mktemp -d "$temporary/p.XXXXXX")
loaded=
# shellcheck disable=SC2329
finish() {
    if [[ $loaded ]]; then sudo apparmor_parser --remove "$profile"; fi
    rm -rf --one-file-system "$folder"
}
trap finish EXIT

mkdir -p "$folder"/usr/bin "$folder"/s.probe/{home/user/{.ssh,.config/autostart,.local/share/puntina},"run/user/$UID"}
chmod 700 "$folder/s.probe/run/user/$UID"
home=$folder/s.probe/home/user
touch "$home/.ssh/id_test"
# shellcheck disable=SC2046
cc -Wall -Wextra -o "$folder/usr/bin/puntina-probe" "$here/probe.c" $(pkg-config --cflags --libs gio-2.0)
probe() {
    env -u XDG_DATA_HOME -u XDG_CONFIG_HOME HOME="$home" \
        XDG_RUNTIME_DIR="$folder/s.probe/run/user/$UID" \
        timeout 30 dbus-run-session -- "$folder/usr/bin/puntina-probe"
}

status=0
# Without the profile everything has to be possible, or the probe proves nothing.
if probe | tee "$output/probe-free.txt" | grep blocked; then
    echo "NOT OK the probe fails even without the profile"
    status=1
fi
if [[ ${PUNTINA_ONLY_PREPARE:-} ]]; then exit $status; fi

sudo apparmor_parser --replace --skip-cache "$profile"
loaded=yes

probe >"$output/probe-confined.txt"
possible=$(grep possible "$output/probe-confined.txt" | cut -d: -f1)
if [[ $possible == $'write a note\nreach the bus\ntake the name of Puntina' ]]; then
    echo "ok     the profile stops everything but what Puntina needs"
else
    echo "NOT OK under the profile this is possible:"
    echo "$possible"
    status=1
fi

# What the probe tried was meant to be stopped: only what comes later matters.
sleep 1
cursor=$(journalctl --lines 0 --show-cursor | sed -n 's/^-- cursor: //p')
"$here/run.sh" "$build" "$output" "${scenarios[@]}" || status=1

sleep 1
journalctl --after-cursor "$cursor" --output cat --quiet | grep -E "apparmor=\"DENIED\".*$name|kauditd_printk_skb: .* suppressed" |
    sort | uniq -c >"$output/denied.txt" || true
grep -hE "apparmor=\"DENIED\"" "$output"/*.log >>"$output/denied.txt" || true
if [[ -s $output/denied.txt ]]; then
    echo "NOT OK the profile also stopped this:"
    cat "$output/denied.txt"
    status=1
else
    echo "ok     and nothing that Puntina asked for"
fi
if ((status == 0)); then echo "CONFINED: PASS"; else echo "CONFINED: FAIL"; fi
exit $status
