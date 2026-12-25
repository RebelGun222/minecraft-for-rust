#!/usr/bin/env python3
"""Reproduce source-only native generation; intentionally refuse game admission."""
import argparse
import hashlib
import json
import os
import pathlib
import shutil
import subprocess
import tempfile
from importer import check

ROOT = pathlib.Path(__file__).resolve().parent
PIN = "4ac206015d13bf7475ecbd3648a648ca767d7bae"
FILES = {
    "src/world/worldgen.rs": "d69da518d917acf6ba8042ef4558c891290625ecd6948d21824969cd35c4a148",
    "src/world/block.rs": "9021898f43c104cd5ef601785229e4083071ab73654aa695625e121012252231",
    "src/world/chunk.rs": "930f7ef3a6a37147b0650f20eb46d417a3f8843892acb423c99bf80802761c34",
    "LICENSE": "ddc66a12781dc1aa110a2db5470aa820326d5a42c494c2baec841d08645f945d",
}

def git(source, *args):
    env = dict(os.environ, GIT_NO_LAZY_FETCH="1", GIT_TERMINAL_PROMPT="0", GIT_OPTIONAL_LOCKS="0", GIT_NO_REPLACE_OBJECTS="1")
    return subprocess.check_output(["git", "-C", str(source), *args], env=env)

def checksum(data):
    return hashlib.sha256(data).hexdigest()

def require(condition, message):
    if not condition:
        raise ValueError(message)

def disable(data, name):
    old = "pub fn " + name + "("
    require(data.count(old) == 1, "unrecognised donor API: " + name)
    return data.replace(old, "#[cfg(any())]\n" + old)

def prepare(source, project):
    require(git(source, "rev-parse", "HEAD").decode().strip() == PIN, "source HEAD must equal pinned commit")
    (project / "src").mkdir(parents=True)
    for path, digest in FILES.items():
        data = git(source, "cat-file", "blob", PIN + ":" + path)
        require(checksum(data) == digest, "source checksum differs: " + path)
        if path == "LICENSE":
            require(data == (ROOT / "LICENSE-DONOR-MIT").read_bytes(), "license mismatch")
            (project / "LICENSE-DONOR-MIT").write_bytes(data)
            continue
        name = pathlib.Path(path).name
        code = data.decode("utf-8")
        if name == "worldgen.rs":
            code = disable(code, "passive_pool")
        elif name == "block.rs":
            for fn in ("leaf_drop", "bonus_drops", "drops"):
                code = disable(code, fn)
            require(code.count("const APPLE_ITEM:") == 1, "apple const mismatch")
            code = code.replace("const APPLE_ITEM:", "#[cfg(any())]\nconst APPLE_ITEM:")
        (project / "src" / name).write_text(code, encoding="utf-8", newline="\n")
    for file in ("Cargo.toml", "Cargo.lock"):
        shutil.copyfile(ROOT / file, project / file)
    shutil.copyfile(ROOT / "sample.rs", project / "sample.rs")

def validate(report, expected):
    require(set(report) == set(expected), "report keys mismatch")
    require(report["total"] == 3 * 32**3, "incomplete sample")
    require(report["unsupported"] > 0 and report["admitted"] is False, "unsafe admission of unsupported generated states")
    require(report["candidate_supported"] + report["unsupported"] == report["total"], "inconsistent accounting")
    require(sum(report["counts"].values()) == report["total"], "inconsistent histogram")
    require(report == expected, "generation or admission differs from expected")

def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--source", required=True, type=pathlib.Path, help="local Git clone at the pinned revision, with required blobs present")
    cli.add_argument("--cargo", default=shutil.which("cargo") or str(pathlib.Path.home()/".cargo/bin/cargo"))
    cli.add_argument("--admission-matrix", action="store_true", help="also verify named 26.4 fact/host admission matrix from the original six sample bytes")
    args = cli.parse_args()
    expected = json.loads((ROOT / "expected.json").read_text())
    require(expected["pin"] == PIN and expected["upstream_tests"] == 12, "unexpected golden manifest metadata")
    with tempfile.TemporaryDirectory(prefix="atomic-worldgen-probe264-") as temp:
        project = pathlib.Path(temp).resolve()
        prepare(args.source.resolve(), project)
        env = dict(os.environ, CARGO_NET_OFFLINE="true", CARGO_TARGET_DIR=str(project / "target"), CARGO_TERM_COLOR="never")
        cmd = [args.cargo, "test", "--offline", "--locked", "--release"]
        test = subprocess.run(cmd, cwd=project, env=env, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, check=True)
        print(test.stdout, end="")
        require("12 passed; 0 failed; 0 ignored" in test.stdout, "upstream 12-test gate did not execute")
        subprocess.run([args.cargo,"build","--offline","--locked","--release"], cwd=project,env=env,check=True)
        binary = project / "target/release" / ("atomic-native-terrain-sample.exe" if os.name == "nt" else "atomic-native-terrain-sample")
        reports = []
        for idx, seed in enumerate(("42","42","43")):
            out = project / f"run{idx}"
            out.mkdir()
            subprocess.run([str(binary),seed],cwd=out,check=True,stdout=subprocess.DEVNULL)
            report = check(sorted(out.glob("*.bin")))
            validate(report, expected["seeds"][seed])
            reports.append(report)
        require(reports[0] == reports[1], "same-seed mismatch")
        for a,b in zip(reports[0]["hashes"].values(),reports[2]["hashes"].values()):
            require(a != b, "different-seed chunk digest unchanged")
        if args.admission_matrix:
            from admission_matrix import build_matrix, donor_names, read_samples
            original = sorted((project / "run0").glob("*.bin")) + sorted((project / "run2").glob("*.bin"))
            matrix = build_matrix(read_samples(original, expected), donor_names(git(args.source, "cat-file", "blob", PIN + ":src/world/block.rs")))
            require(matrix == json.loads((ROOT / "admission-matrix.json").read_text()), "named admission matrix differs; review fact or host changes")
            print(json.dumps({"named_admission_matrix_verified":True,"unique_donor_id_states":matrix["unique_donor_id_states"],"cells":matrix["cells"],"status_cells":matrix["status_cells"],"game_admission":False},sort_keys=True))
        print(json.dumps({"pin":PIN,"upstream_tests":12,"seeds":{"42":reports[0],"43":reports[2]},"game_admission":False},sort_keys=True))

if __name__ == "__main__":
    main()
