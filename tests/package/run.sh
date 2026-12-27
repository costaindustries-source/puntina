#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Installs, updates and removes the packages with APT, from a signed archive. It happens
# in a throwaway copy of this system: the changes are kept apart and then deleted.
#
# Usage: tests/package/run.sh PACKAGES_DIR
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
packages=$(cd "${1:?usage: run.sh PACKAGES_DIR}" && pwd)
version=$(dpkg-parsechangelog -l "$here/../../debian/changelog" -S Version)
next=$version+test

work=$(mktemp -d "${TMPDIR:-/tmp}/pk.XXXXXX")
export GNUPGHOME=$work/gpg PUNTINA_PUBLIC_KEY=$work/key.asc
trap 'gpgconf --kill all; chmod -R u+rwX "$work"; rm -rf --one-file-system "$work"' EXIT
mkdir -m 700 "$GNUPGHOME"
mkdir "$work"/{archive,archive-next,archive-forged,next}
gpg --quiet --batch --pinentry-mode loopback --passphrase '' \
    --quick-generate-key "Test key" ed25519 sign 1d 2>/dev/null
gpg --quiet --check-trustdb 2>/dev/null
gpg --armor --export >"$PUNTINA_PUBLIC_KEY"

current=("$packages"/puntina{,-archive-keyring}_"$version"_*.deb)
"$here/../../packaging/archive.sh" "$work/archive" "${current[@]}" >/dev/null

# The same packages with a higher version, as an update.
for package in "${current[@]}"; do
    dpkg-deb --raw-extract "$package" "$work/next/tree"
    sed -i "s/^Version: .*/Version: $next/" "$work/next/tree/DEBIAN/control"
    dpkg-deb --root-owner-group --build "$work/next/tree" "$work/next" >/dev/null
    rm -r "$work/next/tree"
done
cp -r "$work/archive/." "$work/archive-next"
"$here/../../packaging/archive.sh" "$work/archive-next" "$work"/next/*.deb >/dev/null

# Someone changes a package on the server, but does not have the key to sign it.
cp -r "$work/archive-next/." "$work/archive-forged"
forged=$(echo "$work/archive-forged/pool/main/puntina_$next"_*.deb)
printf 'x' | dd of="$forged" bs=1 seek=2000 conv=notrunc status=none

# Real files are only readable here. Folders of ours on top of the real ones make it
# possible to add and replace files, which end up in the temporary folder.
for top in usr etc var; do
    mkdir -p "$work/changes/$top" "$work/overlay/$top"
    # Some folders are private, and Puntina does not need them.
    { find "/$top" -xdev -mindepth 1 -type d -readable -printf '%P\0' 2>/dev/null || true; } |
        (cd "$work/changes/$top" && xargs -0 mkdir -p .)
done

bwrap --unshare-user --unshare-net --unshare-pid --uid 0 --gid 0 --die-with-parent \
    --overlay-src /usr --overlay "$work/changes/usr" "$work/overlay/usr" /usr \
    --overlay-src /etc --overlay "$work/changes/etc" "$work/overlay/etc" /etc \
    --overlay-src /var --overlay "$work/changes/var" "$work/overlay/var" /var \
    --symlink usr/bin /bin --symlink usr/sbin /sbin \
    --symlink usr/lib /lib --symlink usr/lib64 /lib64 \
    --dev /dev --proc /proc --tmpfs /tmp --tmpfs /run --tmpfs /root \
    --ro-bind "$work/archive" /work/archive \
    --ro-bind "$work/archive-next" /work/archive-next \
    --ro-bind "$work/archive-forged" /work/archive-forged \
    --ro-bind "$PUNTINA_PUBLIC_KEY" /work/key.asc --ro-bind "$here" /here \
    --clearenv --setenv PATH /usr/sbin:/usr/bin --setenv HOME /root --setenv LC_ALL C.UTF-8 \
    bash /here/inside.sh "$version" "$next"
