#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Makes APT on this computer install Puntina, and its updates, from a local archive that
# belongs to who builds the packages. To be run once, with sudo.
#
# Usage: sudo packaging/use-local-archive.sh
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
archive=/srv/puntina-apt
if ((EUID != 0)) || [[ -z ${SUDO_USER:-} ]]; then
    echo "Run it with sudo" >&2
    exit 1
fi

umask 022
install -d -o "$SUDO_USER" -g "$(id -g "$SUDO_USER")" -m 755 "$archive"
install -m 644 "$root/debian/puntina-archive-keyring.asc" /usr/share/keyrings/
sed "s|^URIs:.*|URIs: file:$archive|" "$root/packaging/puntina.sources" \
    >/etc/apt/sources.list.d/puntina.sources
echo "APT now looks for Puntina in $archive"
