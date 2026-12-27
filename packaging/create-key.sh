#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Creates the key that signs the archive, once. GnuPG asks for a password and keeps the
# private part in ~/.gnupg; the public part goes in debian/, and so in every package.
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
public_key=$root/debian/puntina-archive-keyring.asc
if [[ -e $public_key ]]; then
    echo "The key already exists: $public_key" >&2
    exit 1
fi
name="Puntina archive signing key"
fingerprint=$(gpg --batch --status-fd 1 --quick-generate-key "$name" ed25519 sign 5y |
    awk '/KEY_CREATED/ {print $NF}')
gpg --armor --export-options export-minimal --export "$fingerprint" >"$public_key"
gpg --show-keys "$public_key"
