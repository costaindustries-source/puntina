// SPDX-License-Identifier: GPL-3.0-or-later
//! Compiles the interface files and bundles them with the style sheets.

use std::path::PathBuf;
use std::process::Command;
use std::{env, fs};

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
    let blueprints: Vec<PathBuf> = fs::read_dir("resources/ui")
        .expect("resources/ui exists")
        .map(|entry| entry.expect("resources/ui is readable").path())
        .collect();

    println!("cargo::rerun-if-changed=resources");
    let status = Command::new("blueprint-compiler")
        .arg("batch-compile")
        .arg(&out)
        .arg("resources")
        .args(&blueprints)
        .status()
        .expect("blueprint-compiler is installed");
    assert!(status.success(), "blueprint-compiler failed");

    glib_build_tools::compile_resources(
        &[PathBuf::from("resources"), out],
        "resources/puntina.gresource.xml",
        "puntina.gresource",
    );
}
