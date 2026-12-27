#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Adds packages to a signed APT archive, creating it if needed. An archive is a folder
# of ordinary files: APT reads it from this computer or from any web server.
#
# Usage: packaging/archive.sh ARCHIVE_DIR PACKAGE.deb...
# PUNTINA_PUBLIC_KEY names another key, for the tests.
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
archive=$(cd "${1:?usage: archive.sh ARCHIVE_DIR PACKAGE.deb...}" && pwd)
shift
public_key=${PUNTINA_PUBLIC_KEY:-$root/debian/puntina-archive-keyring.asc}
# Older versions are removed: this one and the previous one, to be able to go back.
keep=2

fingerprint=$(gpg --batch --with-colons --show-keys "$public_key" | awk -F: '/^fpr/ {print $10; exit}')

pool=$archive/pool/main
mkdir -p "$pool"
for package in "$@"; do
    target=$pool/$(basename "$package")
    # APT and mirrors expect that a version never changes.
    if [[ -e $target ]] && ! cmp --quiet "$package" "$target"; then
        echo "$(basename "$package") is already in the archive, with different content." >&2
        echo "Add a version to debian/changelog." >&2
        exit 1
    fi
    cp "$package" "$target"
    chmod 644 "$target"
done

for name in $(find "$pool" -name '*.deb' -printf '%f\n' | cut -d_ -f1 | sort -u); do
    for file in "$pool/$name"_*.deb; do
        echo "$(dpkg-deb --field "$file" Version) $file"
    done | while read -r version file; do
        newer=0
        for other in "$pool/$name"_*.deb; do
            if dpkg --compare-versions "$(dpkg-deb --field "$other" Version)" gt "$version"; then
                newer=$((newer + 1))
            fi
        done
        if ((newer >= keep)); then echo "$file"; fi
    done | xargs --no-run-if-empty rm --
done

# Written apart and moved at the end, so that APT never finds a half-written index.
cd "$archive"
new=$(mktemp -d "$archive/.new.XXXXXX")
trap 'rm -rf --one-file-system "$new"' EXIT
index=$new/main/binary-amd64
mkdir -p "$index"
apt-ftparchive --arch amd64 packages pool/main >"$index/Packages"
xz --keep "$index/Packages"
# On a web server files change one at a time: with these names, an index that is
# already being used stays valid.
mkdir -p "$index/by-hash/SHA256"
for file in "$index"/Packages*; do
    cp "$file" "$index/by-hash/SHA256/$(sha256sum "$file" | cut -d' ' -f1)"
done
if [[ -d dists/stable/main/binary-amd64/by-hash ]]; then
    find dists/stable/main/binary-amd64/by-hash/SHA256 -type f -mtime -30 \
        -exec cp --update=none --preserve=timestamps -t "$index/by-hash/SHA256" {} +
fi
apt-ftparchive \
    -o APT::FTPArchive::Release::Origin=Puntina \
    -o APT::FTPArchive::Release::Label=Puntina \
    -o APT::FTPArchive::Release::Suite=stable \
    -o APT::FTPArchive::Release::Codename=stable \
    -o APT::FTPArchive::Release::Architectures=amd64 \
    -o APT::FTPArchive::Release::Components=main \
    -o APT::FTPArchive::Release::Acquire-By-Hash=yes \
    release "$new" >"$archive/.Release"
mv "$archive/.Release" "$new/Release"
gpg --local-user "$fingerprint" --clearsign --output "$new/InRelease" "$new/Release"
gpg --dearmor --output "$new/key" <"$public_key"
gpgv --quiet --keyring "$new/key" "$new/InRelease" >/dev/null
rm "$new/Release" "$new/key"
chmod -R u=rwX,go=rX "$new"

mkdir -p dists
rm -rf --one-file-system dists/.old
if [[ -e dists/stable ]]; then mv dists/stable dists/.old; fi
mv "$new" dists/stable
rm -rf --one-file-system dists/.old
cp "$public_key" puntina-archive-keyring.asc
chmod 644 puntina-archive-keyring.asc
echo "The archive in $archive now offers:"
dpkg-scanpackages --multiversion pool/main 2>/dev/null | awk '/^Package:/{p=$2} /^Version:/{print "  " p, $2}'
