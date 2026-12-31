"""Offline tests for the Mac-to-Windows release handoff. No publishing or install."""
import hashlib
import importlib.util
import json
import plistlib
import re
import struct
import tempfile
import tomllib
import unittest
import zipfile
from pathlib import Path
from unittest.mock import patch
from xml.etree import ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("windows_release", ROOT / "scripts/windows-release.py")
release = importlib.util.module_from_spec(spec)
spec.loader.exec_module(release)


class ReleaseTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.path = Path(temp.name)
        self.tag = "v7.1.2-build301"

    def test_actions_use_the_pinned_rust_version(self):
        channel = tomllib.loads((ROOT / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
        self.assertRegex(channel, r"^[0-9]+\.[0-9]+\.[0-9]+$")
        for workflow in (ROOT / ".github/workflows").glob("*.yml"):
            for version in re.findall(r"rustup toolchain install (\S+)", workflow.read_text(encoding="utf-8")):
                self.assertEqual(version, channel, workflow.name)

    def test_bundle_uses_only_the_tag_and_handles_shared_paths(self):
        repo = self.path / "source"
        repo.mkdir()
        files = {
            "Cargo.toml": '[package]\nversion = "7.1.2"',
            "packaging/macos/Info.plist": plistlib.dumps(
                dict(CFBundleVersion="301", CFBundleShortVersionString="7.1.2")).decode(),
            "packaging/windows/msix/version.txt": "7.1.5.0",
            "release-notes.json": json.dumps(dict(version="7.1.2", store_version="7.1.5.0", build=301)),
            "rust-toolchain.toml": '[toolchain]\nchannel = "1.93.1"',
        }
        for path, content in files.items():
            (repo / path).parent.mkdir(parents=True, exist_ok=True)
            (repo / path).write_text(content, encoding="utf-8", newline="\n")
        for launcher in ("Build-Bediz.ps1", "Build-Bediz.cmd"):
            path = Path("packaging/windows/parallels") / launcher
            (repo / path).parent.mkdir(parents=True, exist_ok=True)
            (repo / path).write_bytes((ROOT / path).read_bytes())
        with patch.object(release, "ROOT", repo):
            git = release.git
            git("init", "-q")
            git("add", ".")
            git("-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                "commit", "--no-gpg-sign", "-qm", "test")
            git("-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                "tag", "-a", self.tag, "-m", "test")
            git("tag", "--no-sign", "v7.1.2-build302")
            (repo / "Cargo.toml").write_text("uncommitted edits")
            with self.assertRaisesRegex(ValueError, "disagree"):
                release.Release.read("v7.1.2-build302")
            folder = self.path / "Shared Desktop" / self.tag
            tagged = release.Release.read(self.tag)
            release.prepare(tagged, folder)
            job = release.metadata(folder / "release.json")
            self.assertEqual(job["store"], "7.1.5.0")
            self.assertEqual(job["rust"], "1.93.1")
            self.assertEqual(job["bundleHash"], release.digest(folder / "bediz.bundle"))
            self.assertIn(b"\r\n", (folder / "Build-Bediz.cmd").read_bytes())
            with self.assertRaisesRegex(ValueError, "Already prepared"):
                release.prepare(tagged, folder)
            target = self.path / "guest"
            git("init", "-q", str(target))
            ref = f"refs/tags/{self.tag}"
            git("-C", str(target), "fetch", "-q", "--no-tags", str(folder / "bediz.bundle"), f"{ref}:{ref}")
            self.assertEqual(git("-C", str(target), "rev-parse", ref + "^{commit}").decode().strip(), job["sha"])
            self.assertEqual(git("-C", str(target), "show", ref + ":Cargo.toml").decode(), files["Cargo.toml"])

    def packages(self, store_exe=None):
        r = release.Release(self.tag, "1" * 40, "7.1.2", "301", "7.1.5.0", "1.93.1")
        windows = self.path / "windows"
        store = self.path / "store"
        windows.mkdir()
        store.mkdir()
        exe = b"MZ" + bytes(58) + struct.pack("<I", 64) + b"PE\0\0\x64\x86"
        setup = windows / (r.prefix + "-Setup.exe")
        setup.write_bytes(b"MZ" + struct.pack("<IIHHHH", 0xFEEF04BD, 0x10000, 1, 7, 301, 2))
        portable = windows / (r.prefix + "-windows-x64.zip")
        with zipfile.ZipFile(portable, "w") as archive:
            archive.writestr("Bediz/Bediz.exe", exe)
        info = dict(applicationCommit=r.sha, packagingCommit=r.sha, architecture="x64",
                    version=r.version, build=r.build, authenticode="NotSigned",
                    executableSha256=hashlib.sha256(exe).hexdigest())
        (windows / (r.prefix + "-windows.json")).write_text(json.dumps(info))
        package = store / f"Bediz-{r.store}-store-x64.msix"
        manifest = ET.Element("Package")
        ET.SubElement(manifest, "Identity", Name=release.IDENTITY["name"], Publisher=release.IDENTITY["publisher"],
                      Version=r.store, ProcessorArchitecture="x64")
        properties = ET.SubElement(manifest, "Properties")
        ET.SubElement(properties, "DisplayName").text = release.IDENTITY["packageDisplayName"]
        ET.SubElement(properties, "PublisherDisplayName").text = release.IDENTITY["publisherDisplayName"]
        ET.SubElement(ET.SubElement(manifest, "Capabilities"), "Capability", Name="runFullTrust")
        with zipfile.ZipFile(package, "w") as archive:
            archive.writestr("Bediz.exe", store_exe or exe)
            archive.writestr("AppxManifest.xml", ET.tostring(manifest))
        info = dict(release.IDENTITY, sourceCommit=r.sha, architecture="x64", identityMode="store",
                    appVersion=r.version, version=r.store, sha256=release.digest(package), signed=False)
        package.with_suffix(".msix.json").write_text(json.dumps(info))
        for path in (setup, portable, package):
            Path(f"{path}.sha256").write_text(f"{release.digest(path)}  {path.name}\n")
        return r

    def test_collect_keeps_channels_separate_and_refuses_overwrites(self):
        tagged = self.packages()
        dist = self.path / "dist"
        release.collect(tagged, self.path, dist)
        public = dist / f"release-{self.tag}"
        self.assertEqual(len(list(public.iterdir())), 5)
        self.assertFalse(list(public.glob("*.msix*")))
        self.assertEqual(len(list(dist.glob("store-*/*.msix"))), 1)
        setup = next(public.glob("*.exe"))
        setup.write_bytes(b"existing file")
        with self.assertRaisesRegex(ValueError, "overwrite"):
            release.collect(tagged, self.path, dist)
        self.assertEqual(setup.read_bytes(), b"existing file")

    def test_wrong_binary_in_valid_store_package(self):
        tagged = self.packages(b"different")
        with self.assertRaisesRegex(ValueError, "differs"):
            release.collect(tagged, self.path, self.path / "dist")
        self.assertFalse((self.path / "dist").exists())

    def test_corrupt_download(self):
        tagged = self.packages()
        next((self.path / "windows").glob("*.zip")).write_bytes(b"truncated")
        with self.assertRaisesRegex(ValueError, "Checksum"):
            release.collect(tagged, self.path, self.path / "dist")


if __name__ == "__main__":
    unittest.main()
