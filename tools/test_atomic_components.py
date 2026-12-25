"""Prove the source and shipping boundaries in the integration checkout."""
import hashlib
from pathlib import Path
import tomllib
import unittest

ROOT = Path(__file__).resolve().parents[1]


def read_toml(path):
    return tomllib.loads((ROOT / path).read_text(encoding="utf-8"))


class ImportedComponents(unittest.TestCase):
    def test_independent_sha_ci_cannot_publish_or_share_profile_and_artifact(self):
        workflow = (ROOT / ".github/workflows/atomic-integration.yml").read_text()
        self.assertIn("branches: [atomic/integration-headless]", workflow)
        self.assertIn("group: atomic-integration-${{ github.ref }}-${{ github.sha }}", workflow)
        self.assertIn("queue: max", workflow)
        self.assertNotIn("cancel-in-progress: true", workflow)
        self.assertIn("permissions:\n  contents: read\n  actions: read", workflow)
        self.assertNotIn(": write", workflow)
        self.assertNotRegex(workflow.lower(), r"gh release (?:create|upload|edit)|action-gh-release@")
        self.assertIn("name: Atomic-integration-${{ github.sha }}-windows-x64", workflow)
        live = (ROOT / ".github/live.ps1").read_text()
        self.assertIn("Join-Path $env:RUNNER_TEMP ([guid]::NewGuid()", live)
        self.assertIn("$env:LOCALAPPDATA = $env:APPDATA = Join-Path $root data", live)

    def test_revision_license_hash_and_adapter(self):
        manifest = read_toml("third_party/manifest.toml")
        sources = {c["name"]: c for c in manifest["candidate"]}
        reviewed = set()
        for component in manifest["import"]:
            source = sources[component["source"]]
            self.assertEqual(source["revision"], component["revision"])
            self.assertIn(component["license"], source["license"].split(" OR "))
            self.assertTrue((ROOT / component["adapter"]).is_file())
            self.assertTrue(component["verification"])
            for imported in component["files"]:
                path = ROOT / imported["path"]
                self.assertTrue(path.resolve().is_relative_to(ROOT))
                self.assertNotIn(path, reviewed)
                reviewed.add(path)
                self.assertEqual(hashlib.sha256(path.read_bytes()).hexdigest(),
                                 imported["sha256"], str(path))
        self.assertTrue(set((ROOT / "third_party/rc-world/src").rglob("*.rs")) <= reviewed)
        self.assertIn(ROOT / "atomic-client/src/geometry/resolve.rs", reviewed)

    def test_only_one_world_runtime(self):
        for project in ("atomic-client", "rebel-launcher"):
            packages = read_toml(f"{project}/Cargo.lock")["package"]
            crates = [p for p in packages if p["name"].startswith("rc-")
                      or "voxelcraft" in p["name"].lower()]
            self.assertEqual([p["name"] for p in crates], ["rc-world"])
            self.assertNotIn("source", crates[0])
            self.assertFalse(crates[0].get("dependencies"))

    def test_runtime_notice_is_bundled(self):
        notice = (ROOT / "third_party/rc-world/LICENSE-MIT").read_text(encoding="utf-8")
        self.assertIn(notice.strip(), (ROOT / "THIRD-PARTY.txt").read_text(encoding="utf-8"))
        self.assertIn('include_str!("../../THIRD-PARTY.txt")',
                      (ROOT / "rebel-launcher/src/main.rs").read_text(encoding="utf-8"))

    def test_adapted_mechanics_notices_ship_inside_the_playable(self):
        manifest=read_toml("third_party/manifest.toml")
        paths={f["path"] for group in manifest["import"] for f in group["files"]}
        for donor, source in [("go-mclib-position","atomic-client/src/offsets264.rs"),("voxel-furnace","atomic-client/src/thermal264.rs")]:
            notice=(ROOT/"third_party"/donor/"LICENSE-MIT").read_text(encoding="utf-8").strip()
            self.assertIn(notice,(ROOT/"THIRD-PARTY.txt").read_text(encoding="utf-8"))
            self.assertIn(source,paths)

    def test_probe_only_dependencies_do_not_enter_the_game(self):
        manifest = read_toml("third_party/manifest.toml")
        admitted = {i["source"] for i in manifest["import"]}
        for candidate in manifest["candidate"]:
            if candidate["decision"].startswith("probe only"):
                self.assertEqual(candidate["imported_files"], [])
                self.assertNotIn(candidate["name"], admitted)
