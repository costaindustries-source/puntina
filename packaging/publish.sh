#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Publishes the archive for everybody, with GitHub Pages: it replaces the branch
# gh-pages, which always has only one commit, so that the repository does not grow with
# every version.
#
# Usage: packaging/publish.sh ARCHIVE_DIR [REMOTE]
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
archive=$(cd "${1:?usage: publish.sh ARCHIVE_DIR [REMOTE]}" && pwd)
remote=${2:-$(git -C "$root" remote get-url origin)}
public_key=$archive/puntina-archive-keyring.asc

version=$(dpkg-parsechangelog -l "$root/debian/changelog" -S Version)
# Who gets the program has a right to its sources.
if ! git ls-remote --exit-code --tags "$remote" "v$version" >/dev/null; then
    echo "Publish the sources first: the tag v$version is not in $remote" >&2
    exit 1
fi

work=$(mktemp -d "${TMPDIR:-/tmp}/puntina-publish.XXXXXX")
trap 'rm -rf --one-file-system "$work"' EXIT
gpg --dearmor --output "$work/key" <"$public_key"
gpgv --quiet --keyring "$work/key" "$archive/dists/stable/InRelease" >/dev/null
rm "$work/key"
cp -r "$archive"/{dists,pool,puntina-archive-keyring.asc} "$work"
cp "$root"/packaging/{index.html,puntina.sources} "$work"
# Pages must serve the files as they are.
touch "$work/.nojekyll"
git -C "$work" init --quiet --initial-branch gh-pages
git -C "$work" add --all
git -C "$work" \
    -c user.name="$(git -C "$root" config user.name)" \
    -c user.email="$(git -C "$root" config user.email)" \
    commit --quiet --message "Publish Puntina $version"
git -C "$work" push --force "$remote" gh-pages
