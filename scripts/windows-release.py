#!/usr/bin/env python3
"""Prepare a tagged offline build for Parallels and check its Windows outputs."""
import argparse
import hashlib
import json
import plistlib
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import tomllib
import xml.etree.ElementTree as ET
import zipfile
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SHARE = Path.home() / "Desktop" / "Bediz-Windows"
IDENTITY = {
    "name": "OrhanGkl.MyImageOG",
    "publisher": "CN=A9F0208B-CC43-472D-AE82-9FE4556DC935",
    "publisherDisplayName": "Orhan Gökçöl",
    "displayName": "Bediz",
    "packageDisplayName": "Bediz – Screenshot & Screen Recorder",
}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


def digest(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


@dataclass(frozen=True)
class Release:
    tag: str
    sha: str
    version: str
    build: str
    store: str
    rust: str

    @classmethod
    def read(cls, tag):
        require(re.fullmatch(r"v\d+\.\d+\.\d+-build\d+", tag, re.ASCII),
                "Use a tag such as v6.0.0-build286.")
        sha = git("rev-parse", "--verify", f"refs/tags/{tag}^{{commit}}").decode().strip()

        def source(path):
            return git("show", f"{sha}:{path}").decode()

        version = tomllib.loads(source("Cargo.toml"))["package"]["version"]
        info = plistlib.loads(source("packaging/macos/Info.plist").encode())
        build = str(info["CFBundleVersion"])
        require(info["CFBundleShortVersionString"] == version and tag == f"v{version}-build{build}",
                "Tag, app version and build number disagree.")
        store = source("packaging/windows/msix/version.txt").strip()
        require(re.fullmatch(r"[1-9]\d*\.\d+\.\d+\.0", store, re.ASCII)
                and max(map(int, store.split("."))) <= 65535, "Invalid Store version.")
        notes = json.loads(source("release-notes.json"))
        require((notes["version"], str(notes["build"]), notes["store_version"]) == (version, build, store),
                "Release notes disagree with the app or Store version.")
        rust = tomllib.loads(source("rust-toolchain.toml"))["toolchain"]["channel"]
        return cls(tag, sha, version, build, store, rust)

    @property
    def prefix(self):
        return f"Bediz-{self.version}-build{self.build}"


def prepare(release, folder):
    require(not folder.exists(), f"Already prepared at {folder}. Reuse the existing launcher.")
    folder.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=folder.parent) as temp:
        stage = Path(temp) / "kit"
        stage.mkdir()
        bundle = stage / "bediz.bundle"
        git("bundle", "create", str(bundle), "refs/tags/" + release.tag)
        git("bundle", "verify", str(bundle))
        require(Release.read(release.tag) == release, "Tag changed during preparation.")
        manifest = {**vars(release), "identity": IDENTITY, "bundleHash": digest(bundle)}
        (stage / "release.json").write_text(json.dumps(manifest, indent=2), encoding="utf-8")
        for name in ["Build-Bediz.cmd", "Build-Bediz.ps1"]:
            data = (ROOT / "packaging/windows/parallels" / name).read_text(encoding="utf-8")
            (stage / name).write_text(data, encoding="utf-8", newline="\r\n")
        stage.rename(folder)
    print("In Windows, double-click", folder / "Build-Bediz.cmd")


def metadata(path):
    return json.loads(path.read_text(encoding="utf-8-sig"))


def check_hash(path):
    checksum = path.with_name(path.name + ".sha256").read_text(encoding="ascii").split()
    actual = digest(path)
    require(checksum == [actual, path.name], f"Checksum mismatch for {path.name}")
    return actual


def check_x64(data):
    require(data[:2] == b"MZ", "Missing Windows executable.")
    offset = struct.unpack_from("<I", data, 60)[0]
    require(data[offset:offset + 6] == b"PE\0\0\x64\x86", "Expected an x64 executable.")


def check_downloads(release, folder):
    prefix = folder / release.prefix
    setup = Path(f"{prefix}-Setup.exe")
    portable = Path(f"{prefix}-windows-x64.zip")
    info = metadata(Path(f"{prefix}-windows.json"))
    require(info["applicationCommit"] == info["packagingCommit"] == release.sha
            and info["version"] == release.version and str(info["build"]) == release.build
            and info["architecture"] == "x64" and info["authenticode"] == "NotSigned",
            "Unexpected installer manifest or source commit.")
    check_hash(setup)
    check_hash(portable)
    major, minor, patch = map(int, release.version.split("."))
    # VS_FIXEDFILEINFO has the file version in two pairs of 16-bit words.
    version = struct.pack("<IIHHHH", 0xFEEF04BD, 0x10000, minor, major, int(release.build), patch)
    data = setup.read_bytes()
    require(data.startswith(b"MZ") and version in data, "Unexpected Setup version.")
    with zipfile.ZipFile(portable) as archive:
        require(archive.testzip() is None, "Invalid portable ZIP.")
        exe = archive.read("Bediz/Bediz.exe")
        check_x64(exe)
        require(hashlib.sha256(exe).hexdigest() == info["executableSha256"],
                "Portable app differs from the installer manifest.")
        return exe


def check_store(release, folder, exe):
    package = folder / f"Bediz-{release.store}-store-x64.msix"
    info = metadata(package.with_suffix(".msix.json"))
    expected = dict(IDENTITY, sourceCommit=release.sha, architecture="x64", identityMode="store",
                    appVersion=release.version, version=release.store, sha256=check_hash(package))
    require(all(info[key] == value for key, value in expected.items()) and info["signed"] is False,
            "Unexpected Store metadata, identity or source commit.")
    with zipfile.ZipFile(package) as archive:
        require("AppxSignature.p7x" not in archive.namelist()
                and archive.testzip() is None and archive.read("Bediz.exe") == exe,
                "Store app differs from the portable app.")
        xml = ET.fromstring(archive.read("AppxManifest.xml"))
        ident = xml.find("{*}Identity")
        require(ident is not None and ident.get("Name") == IDENTITY["name"]
                and ident.get("Publisher") == IDENTITY["publisher"]
                and ident.get("Version") == release.store
                and ident.get("ProcessorArchitecture") == "x64"
                and xml.findtext("{*}Properties/{*}DisplayName") == IDENTITY["packageDisplayName"]
                and xml.findtext("{*}Properties/{*}PublisherDisplayName") == IDENTITY["publisherDisplayName"]
                and {cap.get("Name") for cap in xml.findall("{*}Capabilities/*")} == {"runFullTrust"},
                "Unexpected Store manifest.")


def collect(release, result, dist):
    windows, store = result / "windows", result / "store"
    require(not result.is_symlink(), "Unexpected result link.")
    for folder in (windows, store):
        require(not folder.is_symlink() and all(f.is_file() and not f.is_symlink() for f in folder.iterdir()),
                f"Unexpected files in {folder}")
    exe = check_downloads(release, windows)
    check_store(release, store, exe)
    outputs = {windows: dist / f"release-{release.tag}",
               store: dist / f"store-v{release.store}-build{release.build}"}
    # Copy only the validated release files, never the build log or source bundle.
    files = [(windows, release.prefix + suffix) for suffix in
             ("-Setup.exe", "-Setup.exe.sha256", "-windows-x64.zip", "-windows-x64.zip.sha256", "-windows.json")]
    files += [(store, f"Bediz-{release.store}-store-x64.msix" + suffix) for suffix in ("", ".json", ".sha256")]
    for src, name in files:
        dst = outputs[src] / name
        require(not dst.is_symlink() and (not dst.exists() or digest(dst) == digest(src / name)),
                f"Refusing to overwrite a different file at {dst}")
    for src, name in files:
        dst = outputs[src] / name
        dst.parent.mkdir(parents=True, exist_ok=True)
        if not dst.exists():
            with (src / name).open("rb") as source, dst.open("xb") as target:
                shutil.copyfileobj(source, target)
    check_store(release, outputs[store], check_downloads(release, outputs[windows]))
    print("Verified GitHub files in", outputs[windows])
    print("Verified Partner Center package in", outputs[store])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("prepare", "collect", "verify-downloads"))
    parser.add_argument("tag")
    parser.add_argument("--share", type=Path, default=SHARE, help="Shared Desktop folder")
    parser.add_argument("--downloads", type=Path, help="Published files to verify in GitHub Actions")
    args = parser.parse_args()
    release = Release.read(args.tag)
    folder = args.share.resolve() / release.tag
    if args.action == "prepare":
        prepare(release, folder)
    elif args.action == "collect":
        require((folder / "status.txt").read_text(encoding="utf-8-sig").strip() == f"Ready {release.sha}",
                "Wait for the Windows build to finish successfully.")
        collect(release, folder / "result", ROOT / "dist")
    elif args.downloads:
        require(git("rev-parse", "HEAD").decode().strip() == release.sha,
                "Check out the release tag before testing published downloads.")
        check_downloads(release, args.downloads)
    else:
        parser.error("verify-downloads needs --downloads")


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, OSError, subprocess.CalledProcessError, zipfile.BadZipFile,
            ET.ParseError, struct.error) as error:
        sys.exit(f"Windows release failed: {error}")
