#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# The part of run.sh that runs as root in the throwaway copy of the system.
#
# The functions are called by check:
# shellcheck disable=SC2329

set -uo pipefail

version=$1 next=$2
id=io.github.costaindustries_source.Puntina
extension=/usr/share/gnome-shell/extensions/puntina@costaindustries-source.github.io
export DEBIAN_FRONTEND=noninteractive
failures=0

check() {
    local description=$1
    shift
    if "$@" >/tmp/output 2>&1; then
        echo "ok     $description"
    else
        failures=$((failures + 1))
        echo "NOT OK $description"
        tail -n 15 /tmp/output
    fi
}
not() { ! "$@"; }
installed() { [[ $(dpkg-query -W -f='${db:Status-Status} ${Version}' "$1") == "installed $2" ]]; }

# Not for some other reason.
refused() { ! apt-get upgrade --yes >/tmp/refused 2>&1 && grep 'Hash Sum mismatch' /tmp/refused; }

# Only this archive: the others are not needed, and there is no network.
rm -f /etc/apt/sources.list /etc/apt/sources.list.d/*
mkdir -p /tmp/lists/partial /tmp/cache/archives/partial
cat >/etc/apt/apt.conf.d/99test <<'END'
APT::Sandbox::User "root";
Dir::State::Lists "/tmp/lists";
Dir::Cache "/tmp/cache";
END
# dpkg changes these in place, so they have to be copies of ours.
for file in /var/lib/dpkg/* /var/lib/dpkg/triggers/* /var/cache/debconf/*.dat \
    /var/lib/apt/extended_states /var/lib/update-notifier/*; do
    if [[ -f $file && -r $file ]]; then
        cp "$file" "$file.ours"
        mv -f "$file.ours" "$file"
    fi
done
rm -f /var/lib/dpkg/lock* /var/lib/dpkg/triggers/Lock /var/cache/debconf/passwords.dat \
    /var/log/dpkg.log /var/log/alternatives.log /var/log/apt/*
# The computer may already have Puntina, with files that cannot be replaced here.
if dpkg-query -W puntina puntina-archive-keyring >/dev/null 2>&1; then
    check 'starts without the Puntina of this computer' \
        dpkg --purge puntina puntina-archive-keyring
fi

use_archive() {
    rm -rf /tmp/archive
    cp -r "/work/$1" /tmp/archive
    cat >/etc/apt/sources.list.d/puntina.sources <<END
Types: deb
URIs: file:/tmp/archive
Suites: stable
Components: main
Architectures: amd64
Signed-By: $2
END
    apt-get update --error-on=any
}

check 'APT refuses the archive with another key' \
    not use_archive archive /usr/share/keyrings/ubuntu-archive-keyring.gpg
check 'and accepts it with the right one' use_archive archive /work/key.asc
check 'installs Puntina' apt-get install --yes puntina
check 'in the version of the archive' installed puntina "$version"
check 'together with the key for the updates' installed puntina-archive-keyring "$version"
check 'with no error left behind' test -z "$(dpkg --audit)"
check 'the settings are known to GNOME' gsettings list-recursively "$id"
check 'the extension is in place' test -s "$extension/extension.js"
check 'the search is in place' test -s "/usr/share/gnome-shell/search-providers/$id.search-provider.ini"
check 'the start at login is in place' test -s "/etc/xdg/autostart/$id.desktop"
check 'the menu entry is valid' desktop-file-validate "/usr/share/applications/$id.desktop"
check 'the security profile is valid' apparmor_parser --skip-kernel-load --skip-cache /etc/apparmor.d/puntina
check 'and can be extended' test -e /etc/apparmor.d/local/puntina
check 'no library is missing' not grep 'not found' <(ldd /usr/bin/puntina)

check 'APT sees an update that was tampered with' use_archive archive-forged /work/key.asc
check 'but refuses to install it' refused
check 'and the old version is still there' installed puntina "$version"
check 'the genuine update is found' use_archive archive-next /work/key.asc
check 'and installed' apt-get upgrade --yes
check 'in the new version' installed puntina "$next"
check 'the previous version can be put back' \
    apt-get install --yes --allow-downgrades "puntina=$version"

check 'removes Puntina' apt-get purge --yes puntina puntina-archive-keyring
check 'and all of its files' \
    not grep -r . <(find /usr /etc /var/lib/dpkg/info -iname '*puntina*' -not -name puntina.sources 2>/dev/null)
if ((failures == 0)); then echo "PACKAGE: PASS"; else echo "PACKAGE: FAIL ($failures)"; fi
exit $((failures > 0))
