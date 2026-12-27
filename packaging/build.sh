#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Builds the packages from a clean copy of the sources, without what Git ignores.
#
# Usage: packaging/build.sh [OUTPUT_DIR]
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
output=${1:-$root/build/packages}
mkdir -p "$output"
output=$(cd "$output" && pwd)

if [[ ! -e $root/debian/puntina-archive-keyring.asc ]]; then
    echo "debian/puntina-archive-keyring.asc is missing: run packaging/create-key.sh" >&2
    exit 1
fi

# The same number in all the places that need it.
version=$(dpkg-parsechangelog -l "$root/debian/changelog" -S Version)
for file in meson.build Cargo.toml; do
    grep -qE "^ *version[:]? *=? *['\"]${version}['\"]" "$root/$file" || {
        echo "$file does not have version $version, as debian/changelog does" >&2
        exit 1
    }
done

work=$(mktemp -d "${TMPDIR:-/tmp}/puntina-build.XXXXXX")
trap 'rm -rf --one-file-system "$work"' EXIT
mkdir "$work/puntina-$version"
cd "$root"
git ls-files -z --cached --others --exclude-standard | while IFS= read -r -d '' file; do
    if [[ -e $file ]]; then printf '%s\0' "$file"; fi
done | tar --null --files-from=- --create | tar --extract --directory "$work/puntina-$version"

cd "$work/puntina-$version"
dpkg-buildpackage --build=binary --no-sign
# Nobody should learn from the package who built it, or in which folder.
if grep -rqF --exclude-dir=.debhelper -e "$HOME" -e "$work" debian/puntina debian/puntina-archive-keyring; then
    echo "The package contains the path of a personal folder" >&2
    exit 1
fi
cp "$work"/*.deb "$output"
ls -l "$output"/*_"$version"_*.deb
