"""Assemble code-only, throwaway donor probes beside (never in) the game."""
from pathlib import Path
import argparse
import hashlib
import json
import re
import subprocess
import zlib
import tarfile
import io

HERE = Path(__file__).resolve().parent
ATOMIC = HERE.parents[1]
BASE = "6d599cb1492a126af00c4c399b946e8474d2235f"
DONORS = {
    "rc": "df6fcaf9f8bcbece87a9753be82a955343674b46",
    "vc": "af4618ba05e64ba59d168053767733027af32488",
}


def git(repo, *args):
    return subprocess.check_output(["git", "-C", str(repo), *args])


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def source_copy(source, donor, key):
    # No artwork, music, JARs, reference datasets or launcher executables.
    pin = DONORS[key]
    if git(source, "rev-parse", "HEAD").decode().strip() != pin:
        raise ValueError(f"{source} must be at {pin}")
    files = git(source, "ls-tree", "-r", pin).decode().splitlines()
    for entry in files:
        meta, name = entry.split("\t", 1)
        if name not in ("Cargo.toml", "LICENSE-APACHE", "LICENSE-MIT", "Cargo.lock"):
            pattern = (r"crates/[^/]+/(Cargo\.toml|(?:src|benches)/.*\.rs)" if key == "rc"
                       else r"(src/.*\.rs|build\.rs)")
            if not re.fullmatch(pattern, name):
                continue
        data = (source / name).read_bytes()
        header = f"blob {len(data)}\0".encode()
        if hashlib.sha1(header + data).hexdigest() != meta.split()[-1]:
            raise ValueError(f"Local donor differs from pin at {name}")
        out = donor / name
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_bytes(data)


def fixtures(donor, key):
    # Unused include_str! targets in the dependency closure. They cannot
    # supply a world generator, registry or resource pack for either game.
    if key == "rc":
        for path in (donor / "crates/rc-data/src").rglob("*.rs"):
            for name in re.findall(r'include_str!\("../../../(tools/extractor/[\w./]+\.java)"\)',
                                   path.read_text(encoding="utf-8")):
                write(donor / name, "// No extractor in the Atomic component probe.\n")
        return
    for source in (donor / "src").rglob("*.rs"):
        for rel in re.findall(r'include_str!\("([\w./-]+\.(?:json|txt))"\)',
                              source.read_text(encoding="utf-8")):
            target = (source.parent / rel).resolve()
            if not target.is_relative_to(donor):
                raise ValueError("fixture path outside probe")
            write(target, "{}" if rel.endswith(".json") else "")
    write(donor / "assets/manifest.json", '{"resources":[]}')
    tests = donor / "tests/fixtures/java"
    for rel in re.findall(r'"tests/fixtures/java/([^"]+\.json)"',
                          (donor / "build.rs").read_text(encoding="utf-8")):
        write(tests / rel, "{}")
    (tests / "26.3/resource_pack_models.json.zlib").write_bytes(zlib.compress(b"{}"))
    rules = {
        "all_blocks": ["stone", "oak_log", "oak_planks"],
        "mineable": {"pickaxe": ["stone"], "axe": ["oak_log", "oak_planks"],
                     "hoe": [], "shovel": []},
        "sword_efficient": [], "sword_instantly_mines": [],
        "shears": {"major": [], "minor": [], "extreme": []},
    }
    write(tests / "26.3/mining.json", json.dumps({"ice_support_blocks": [], "tool_rules": rules}))
    write(tests / "26.4/ice_calcite_blocks.json", '{"block_tags":{}}')
    write(tests / "26.4/recipe_book.json", '{"learnable":{},"special":[]}')
    write(tests / "26.4/registry_names.json", '{"items":{}}')


def prepare(key, source, output):
    output.mkdir(parents=True, exist_ok=False)
    donor = output / "donor"
    source_copy(source, donor, key)
    fixtures(donor, key)
    # The same immutable Atomic input and actions in both projects.
    archive = git(ATOMIC, "archive", BASE, "atomic-client", "rebel-launcher/assets/fonts")
    with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
        tar.extractall(output, filter="data")
    project = output / "atomic-client"
    lib = project / "src/lib.rs"
    write(lib, lib.read_text(encoding="utf-8") + "\npub mod probe;\n")
    for filename in ("probe.rs", key + ".rs"):
        write(project / "src" / ("probe.rs" if filename == "probe.rs" else "backend.rs"),
              (HERE / filename).read_text(encoding="utf-8"))
    write(project / "src/bin/proof.rs", "fn main() { atomic_client::probe::run(); }\n")
    extra = ('voxelcraft = { path = "../donor", default-features = false }\n'
             'glam = "0.34.3"\n' if key == "vc" else
             "".join(f'{name} = {{ path = "../donor/crates/{name}" }}\n'
                     for name in ("rc-world", "rc-physics", "rc-sim", "rc-proto")))
    (project / "Cargo.lock").write_bytes((HERE / (key + ".lock")).read_bytes())
    manifest = project / "Cargo.toml"
    write(manifest, manifest.read_text(encoding="utf-8") + "\n" + extra)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("key", choices=DONORS)
    cli.add_argument("source", type=Path)
    cli.add_argument("output", type=Path)
    args = cli.parse_args()
    prepare(args.key, args.source.resolve(), args.output.resolve())
