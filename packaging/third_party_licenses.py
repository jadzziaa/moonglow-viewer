#!/usr/bin/env python3
"""Writes the licenses of the crates built into Moonglow Viewer's programs.

Moonglow Viewer is GPL-3.0-only; the crates it is built from carry their own
licenses (MIT, Apache-2.0, MPL-2.0, ...), whose notices travel with the
binaries. This lists every crate the programs link (normal dependencies
for one target, not build or dev ones) with its license, followed by the
license files each ships, the same text printed once for all the crates
that share it.

    packaging/third_party_licenses.py [--target TRIPLE] [--dxc DIR] --output THIRD-PARTY-LICENSES.txt

For the Windows installer, pass the notices directory from windows/dxc.ps1.

The file is UTF-8 (license files name their authors in every script),
whatever the system's code page.
"""

import argparse
import json
import pathlib
import subprocess
import sys

PROGRAMS = ["moonglow-viewer", "mgv"]
LICENSE_FILES = ("license", "licence", "copying", "notice", "unlicense", "copyright")
# Folders with the licenses of what a crate bundles (fonts, ...).
BUNDLED = ("fonts", "licenses", "licences", "icons")
DXC_NOTICES = ("LICENSE-LLVM.txt", "LICENCE-MIT.txt", "ThirdPartyNotices.txt")


def licence_files(root):
    """A crate's license files, and those of what it bundles."""
    found = []
    # Keep the spelling on disk. For example, enum-map ships LICENSES.
    folders = [d for d in root.iterdir() if d.name.lower() in BUNDLED and d.is_dir()]
    # Sort names as strings because Windows paths compare without regard to case.
    for d in [root] + sorted(folders, key=lambda path: path.name):
        for f in sorted(d.iterdir(), key=lambda path: path.name):
            name = f.name.lower()
            bundled = d != root and d.name.lower() != "icons" and name.endswith(".txt")
            if f.is_file() and (name.startswith(LICENSE_FILES) or bundled):
                found.append(f)
    # The Rust wrappers also compile the native sources in these folders.
    for folder in ("native/glslang", "zstd"):
        for name in ("LICENSE.txt", "LICENSE", "COPYING"):
            path = root / folder / name
            if path.is_file():
                found.append(path)
    return found


def dxc_notices(folder):
    """The version and all three notices for the DLL in the Windows package."""
    result = {}
    for name in ("VERSION.txt", *DXC_NOTICES):
        path = folder / name
        try:
            text = path.read_text(encoding="utf-8-sig").strip()
        except (OSError, UnicodeError) as error:
            sys.exit(f"cannot read DXC file {path}: {error}")
        if not text:
            sys.exit(f"empty DXC file: {path}")
        result[name] = text
    return result


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--target", help="target triple (default: the host's)")
    ap.add_argument("--output", help="file to write (default: standard output)")
    ap.add_argument("--dxc", type=pathlib.Path, help="DXC version and license folder")
    args = ap.parse_args()
    dxc = dxc_notices(args.dxc) if args.dxc else None
    target = args.target or host()
    meta = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--locked",
         "--filter-platform", target]))
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    workspace = set(meta["workspace_members"])
    roots = [i for i in workspace if packages[i]["name"] in PROGRAMS]
    seen, todo = set(), list(roots)
    while todo:
        i = todo.pop()
        if i in seen:
            continue
        seen.add(i)
        for d in nodes[i]["deps"]:
            if any(k["kind"] is None for k in d["dep_kinds"]):
                todo.append(d["pkg"])
    crates = sorted((packages[i] for i in seen - workspace),
                    key=lambda p: (p["name"], p["version"]))

    if args.output:
        out = open(args.output, "w", encoding="utf-8", newline="\n")
    else:
        sys.stdout.reconfigure(encoding="utf-8")
        out = sys.stdout
    out.write("Moonglow Viewer is licensed under the GNU General Public License,\n"
              "version 3 (LICENSE). It is built on Moonglow Toolset's crates (the mg-*\n"
              "crates below, GPL-3.0-only) and these other crates, under their own\n"
              f"licenses (target {target}):\n\n")
    for p in crates:
        out.write(f"  {p['name']} {p['version']}: {p['license'] or p.get('license_file') or '?'}\n")
    texts = {}
    for p in crates:
        root = pathlib.Path(p["manifest_path"]).parent
        files = licence_files(root)
        if p.get("license_file"):
            files.append(root / p["license_file"])
        if not files:
            # Some crates are published without their license file: name
            # the license and its holders; the license's text is among the
            # others.
            authors = ", ".join(p.get("authors") or []) or "its authors"
            text = (f"{p['name']} {p['version']} is published without its license "
                    f"file. It is licensed under {p['license']}, copyright {authors}"
                    f" ({p.get('repository') or 'crates.io'}); the license texts are "
                    "given in this file for other crates.")
            texts.setdefault(text, []).append(f"{p['name']} {p['version']}")
        for f in dict.fromkeys(files):
            try:
                text = f.read_text(encoding="utf-8", errors="replace").strip()
            except OSError:
                continue
            texts.setdefault(text, []).append(f"{p['name']} {p['version']} ({f.name})")
    if dxc:
        out.write(f"\nMicrosoft DirectX Shader Compiler {dxc['VERSION.txt']} (dxcompiler.dll)\n"
                  "https://github.com/microsoft/DirectXShaderCompiler\n")
        for name in DXC_NOTICES:
            texts.setdefault(dxc[name], []).append(f"DirectX Shader Compiler ({name})")
    for text, users in texts.items():
        out.write("\n" + "=" * 78 + "\n")
        out.write("".join(f"{u}\n" for u in users))
        out.write("-" * 78 + "\n\n" + text + "\n")


def host():
    for line in subprocess.check_output(["rustc", "-vV"], text=True).splitlines():
        if line.startswith("host: "):
            return line[6:]
    sys.exit("no host triple from rustc -vV")


if __name__ == "__main__":
    main()
