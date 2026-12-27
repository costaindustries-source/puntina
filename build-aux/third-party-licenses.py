#!/usr/bin/python3 -I
# SPDX-License-Identifier: GPL-3.0-or-later
"""Prints the licenses of the libraries that end up inside the program.

Most of them ask that their notice goes with every copy of the program. Fails if a
library has a license that nobody has checked yet, or no notice at all.
"""

import json
import pathlib
import re
import subprocess
import sys

# All compatible with GPL-3.0-or-later.
ACCEPTED = {"MIT", "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "Zlib", "Unlicense",
            "BSD-3-Clause", "Unicode-3.0"}
NOTICE = re.compile(r"(licen[cs]e|copying|copyright|notice|unlicense)", re.IGNORECASE)


def libraries_inside(metadata):
    """Follows the dependencies, leaving out those used only to build or to test."""
    nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
    packages = {package["id"]: package for package in metadata["packages"]}
    waiting = [i for i, package in packages.items() if package["name"] == "puntina-app"]
    found = set()
    while waiting:
        current = waiting.pop()
        if current in found:
            continue
        found.add(current)
        for dependency in nodes[current]["deps"]:
            if any(kind["kind"] is None for kind in dependency["dep_kinds"]):
                waiting.append(dependency["pkg"])
    outside = (packages[i] for i in found if packages[i]["source"])
    return sorted(outside, key=lambda package: (package["name"], package["version"]))


def is_accepted(expression):
    """Whether every license named in the expression is accepted, alternatives too."""
    names = re.split(r"\s+(?:OR|AND)\s+|/", expression.replace("(", "").replace(")", ""))
    return set(names) <= ACCEPTED


def main():
    root = pathlib.Path(__file__).resolve().parent.parent
    host = re.search(r"^host: (.+)$", subprocess.run(
        ["rustc", "-vV"], check=True, capture_output=True, text=True).stdout, re.MULTILINE)
    metadata = json.loads(subprocess.run(
        ["cargo", "metadata", "--locked", "--format-version", "1",
         "--filter-platform", host[1], "--manifest-path", root / "Cargo.toml"],
        check=True, capture_output=True, text=True).stdout)

    print("Puntina contains these libraries. Each one is followed by its notices.")
    problems = []
    same_text = {}
    for package in libraries_inside(metadata):
        name = f"{package['name']} {package['version']}"
        folder = pathlib.Path(package["manifest_path"]).parent
        notices = sorted(p for p in folder.iterdir() if p.is_file() and NOTICE.search(p.name))
        if not is_accepted(package["license"] or ""):
            problems.append(f"{name}: license to check: {package['license']}")
        if not notices:
            problems.append(f"{name}: no notice")
        print(f"\n{'=' * 80}\n{name}\n{package['license']}\n{package['repository'] or ''}")
        for notice in notices:
            text = notice.read_text(errors="replace").strip()
            first = same_text.setdefault(text, f"{name}, {notice.name}")
            print(f"\n--- {notice.name}\n")
            print(text if first == f"{name}, {notice.name}" else f"Same text as {first}.")
    if problems:
        sys.exit("\n".join(problems))


if __name__ == "__main__":
    main()
