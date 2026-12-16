"""Collect package notices for openDive's native, locked release graph."""
import html
import json
import platform
import re
import subprocess
import sys
from pathlib import Path


def run(*args):
    return subprocess.check_output(args, text=True)


target = {"arm64": "aarch64", "x86_64": "x86_64"}[platform.machine()] + "-apple-darwin"
tree = run("cargo", "tree", "--locked", "--target", target, "--edges", "normal,build",
           "--prefix", "none", "--format", "{p}")
wanted = {tuple(line.split()[:2]) for line in tree.splitlines()}
metadata = json.loads(run("cargo", "metadata", "--locked", "--format-version", "1",
                          "--filter-platform", target))
packages = {}
for package in metadata["packages"]:
    key = (package["name"], "v" + package["version"])
    if key in wanted:
        wanted.remove(key)
        if package["source"]:
            packages["-".join((package["name"], package["version"]))] = package
if wanted:
    sys.exit(f"Missing metadata for {wanted}")


def directory(name):
    return Path(packages[name]["manifest_path"]).parent


docs = Path(run("rustc", "--print", "sysroot").strip()) / "share/doc/rust"
apache = (docs / "licenses/Apache-2.0.txt").read_text()
mit = (docs / "licenses/MIT.txt").read_text()
cc0 = (directory("imgref-1.12.3") / "LICENSE-CC0").read_text()

# MIT-only packages without a top-level license file. Attributions from
# upstream LICENSE at the published VCS revision, or the manifest authors
# for block and seahash. convert_case and malloc_buf use upstream master.
holders = {
    "blade-graphics-0.7.1": "2022 Dzmitry Malyshau",
    "blade-macros-0.3.0": "2022 Dzmitry Malyshau",
    "blade-util-0.3.0": "2022 Dzmitry Malyshau",
    "block-0.1.6": "Steven Sheldon",
    "convert_case-0.4.0": "2025 rutrum",
    "malloc_buf-0.0.6": "2020 Steven Sheldon",
    "seahash-4.1.0": "ticki and Tom Almeida",
    "tree-sitter-0.25.10": "2018-2024 Max Brunsfeld",
    "tree-sitter-json-0.24.8": "2014 Max Brunsfeld",
}
notice = re.compile(r"^(?:licen[cs]e|unlicense|notice|copyright|copying|patents|authors|credits|third.party)(?:$|[._-])", re.I)


def files(name, package):
    root = directory(name)
    top_license = False
    for path in sorted(root.rglob("*")):
        if not notice.match(path.name) or path.suffix == ".rs" or not path.is_file():
            continue
        if path.parent == root and path.name.lower().startswith(("license", "copying")):
            top_license = True
        encoding = "cp1252" if name == "rav1e-0.8.1" and path.name == "PATENTS" else "utf-8"
        yield str(path.relative_to(root)), path.read_text(encoding=encoding)

    if top_license:
        return
    license_id = package["license"]
    if name == "gpui-component-assets-0.5.1":
        yield "GPUI Component", (directory("gpui-component-0.5.1") / "LICENSE-APACHE").read_text()
    elif name in ("rust-i18n-macro-3.1.5", "rust-i18n-support-3.1.5"):
        yield "rust-i18n", (directory("rust-i18n-3.1.5") / "LICENSE").read_text()
    elif name == "taffy-0.9.0":
        yield "upstream LICENSE.md", Path("scripts/notices/taffy.md").read_text()
    elif license_id == "MIT":
        if package["repository"] == "https://github.com/madsmtm/objc2":
            holder = "Mads Marquart, Steven Sheldon and objc2 contributors"
        else:
            holder = holders[name]
        yield "MIT terms", mit.replace("<year> <copyright holders>", holder)
    elif license_id == "CC0-1.0":
        yield "CC0", cc0
    elif "Apache-2.0" in license_id.split() or license_id == "MIT/Apache-2.0":
        if "AND" in license_id or "WITH" in license_id:
            sys.exit(f"Review compound terms for {name}")
        yield "Apache-2.0", apache
    else:
        sys.exit(f"Missing license for {name}")


sections = [
    "openDive third-party notices — " + target,
    "See LICENSE and THIRD_PARTY.md alongside this file for openDive and icon notices.",
    f"Cargo packages ({len(packages)}, including build tools). Where a crate offers "
    "alternative licenses without shipping texts, the included selected terms apply.",
    "Unmodified MPL-2.0 source packages are available from the corresponding "
    "crates.io download links below.",
]
texts = {}
for name, package in sorted(packages.items()):
    entry = [f"{name}  [{package['license']}]",
             f"https://crates.io/api/v1/crates/{package['name']}/{package['version']}/download"]
    if package["authors"]:
        entry.append(", ".join(package["authors"]))
    for label, text in files(name, package):
        ref = texts.setdefault(text.strip(), len(texts) + 1)
        entry.append(f"  [{ref}] {label}")
    sections.append("\n".join(entry))

sections.append("License texts and notices")
for text, ref in texts.items():
    sections.append(f"[{ref}]\n{text}")
sections.append("objc2 upstream licensing notes\n" + Path("scripts/notices/objc2.md").read_text())
sections.append(run("rustc", "--version").strip())
library = (docs / "COPYRIGHT-library.html").read_text()
plain = html.unescape(re.sub(r"<[^>]*>", "", library))
sections.append(re.sub(r"\n\s*\n", "\n\n", plain).strip())
sections.extend([apache, mit])
out = Path(sys.argv[1])
out.parent.mkdir(parents=True, exist_ok=True)
out.write_text("\n\n".join(sections) + "\n", encoding="utf-8")
print(f"Wrote {len(packages)} Cargo package entries and Rust library notices to {out}")
