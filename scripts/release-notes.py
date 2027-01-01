#!/usr/bin/env python3
"""Render the bundled release notes for GitHub or Partner Center (stdout only)."""
import argparse
import json
from pathlib import Path

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("channel", choices=("github", "store"))
args = parser.parse_args()
notes = json.loads((Path(__file__).resolve().parent.parent / "release-notes.json").read_text())
name = "Bediz"
print(f"{name} {notes['version']} — build {notes['build']}")
if args.channel == "store":
    print(f"Microsoft Store package: {notes['store_version']}")
print()
platforms = ("macos", "windows") if args.channel == "github" else ("windows",)
for group in ("new", "improved", "fixed"):
    entries = list(notes["changes"].get(group, []))
    for platform in platforms:
        prefix = {"macos": "Mac — ", "windows": "Windows — "}[platform] if args.channel == "github" else ""
        entries.extend(prefix + line for line in notes[platform].get(group, []))
    if entries:
        print(group.title())
        for line in entries:
            print(f"- {line}")
print("\nWebsite — https://bediz.gokcol.online/")
print("Short address — https://capture.gokcol.online/")
print("Tutorials — https://bediz.gokcol.online/help/")
print("Support — https://bediz.gokcol.online/support/")
