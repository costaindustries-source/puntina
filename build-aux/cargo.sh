#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Compiles the application with Cargo. Called by Meson.
#
# Usage: cargo.sh SOURCE_DIR TARGET_DIR debug|release OUTPUT
set -eu

source_dir=$1 target_dir=$2 profile=$3 output=$4
set -- build --locked --package puntina-app --manifest-path "$source_dir/Cargo.toml"

if [ "$profile" = release ]; then
    set -- "$@" --release
    # Error messages contain the paths of the source files. Without this, the program
    # would tell everyone the home folder, and so the name, of who compiled it.
    separator=$(printf '\037')
    flags="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"
    flags="$flags$separator--remap-path-prefix=$source_dir=/puntina"
    flags="$flags$separator--remap-path-prefix=$target_dir=/target"
    for flag in ${RUSTFLAGS:-}; do
        flags="$flags$separator$flag"
    done
    export CARGO_ENCODED_RUSTFLAGS="$flags"
fi

CARGO_TARGET_DIR=$target_dir cargo "$@"
cp "$target_dir/$profile/puntina" "$output"
