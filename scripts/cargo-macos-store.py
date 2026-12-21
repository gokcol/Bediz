#!/usr/bin/env python3
"""Build with a Store-only winit override. Leave Cargo.lock and the registry untouched."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[1]
os.chdir(root)
patch = (root / 'packaging/macos/store/winit-public-api.patch').read_bytes()
version = '0.30.13'
metadata = subprocess.check_output([
    'cargo', 'metadata', '--locked', '--offline', '--format-version=1',
    '--filter-platform', 'aarch64-apple-darwin', '--features', 'mac-app-store',
    '--no-default-features',
])
packages = [p for p in json.loads(metadata)['packages'] if p['name'] == 'winit']
if len(packages) != 1 or packages[0]['version'] != version:
    sys.exit('Review the winit Store patch before updating the window library.')
source = Path(packages[0]['manifest_path']).parent
base = root / 'target/mac-app-store/overrides'
base.mkdir(parents=True, exist_ok=True)
dest = base / ('winit-' + version + '-' + hashlib.sha256(patch).hexdigest()[:16])
if not dest.exists():
    with tempfile.TemporaryDirectory(dir=base) as staging:
        work = Path(staging) / 'winit'
        shutil.copytree(source, work)
        subprocess.run(['patch', '-p1', '-F', '0', '-s'], cwd=work, input=patch,
                       stdout=sys.stderr, check=True)
        try:
            work.rename(dest)
        except OSError:
            if not dest.is_dir():
                raise
# Cargo path overrides keep the dependency graph identical to the locked one.
os.execvp('cargo', ['cargo', '--config', 'paths=' + json.dumps([str(dest)]), *sys.argv[1:]])
