"""Record the normal + build dependency closure of the two isolated probes."""
import argparse
import json
from pathlib import Path
import subprocess
import tomllib

TARGETS = ("x86_64-unknown-linux-gnu", "x86_64-pc-windows-gnu")
ROOTS = {"rc": ("rc-world", "rc-physics", "rc-sim"), "vc": ("voxelcraft",)}


def closure(project, package, target):
    lines = subprocess.check_output(
        ["cargo", "tree", "--manifest-path", str(project / "Cargo.toml"),
         "--locked", "--target", target, "--edges", "normal,build",
         "-p", package, "--prefix", "none", "--format", "{p}\t{l}"],
        text=True,
    ).splitlines()
    crates = {}
    for line in lines:
        identity, license_expr = line.removesuffix(" (*)").split("\t")
        name, version, *_ = identity.split(" ")
        key = f"{name}@{version.removeprefix('v')}"
        if key in crates and crates[key] != license_expr:
            raise ValueError(f"Different licenses for {key}")
        crates[key] = license_expr or None
    return crates


def report(root):
    packages, graphs = {}, {}
    for probe, roots in ROOTS.items():
        project = root / probe / "atomic-client"
        lock = tomllib.loads((project / "Cargo.lock").read_text(encoding="utf-8"))
        hashes = {p["name"] + "@" + p["version"]: p.get("checksum") for p in lock["package"]}
        for name in roots:
            graphs[name] = {}
            for target in TARGETS:
                crates = closure(project, name, target)
                forbidden = {p for p in crates if p.split("@")[0] in ("wgpu", "cpal", "winit")}
                if forbidden:
                    raise ValueError(f"Desktop dependency: {forbidden}")
                for key, license_expr in crates.items():
                    metadata = {"license": license_expr, "cargo_sha256": hashes[key]}
                    if packages.setdefault(key, metadata) != metadata:
                        raise ValueError(f"Conflicting package: {key}")
                graphs[name][target] = sorted(crates)
                print(name, target, len(crates), "including root")
    return {"scope": "probes only, normal + build, including root", "graphs": graphs, "packages": packages}


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("root", type=Path)
    cli.add_argument("output", type=Path)
    args = cli.parse_args()
    args.output.write_text(json.dumps(report(args.root), indent=2, sort_keys=True) + "\n", encoding="utf-8")
