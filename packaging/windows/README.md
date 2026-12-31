# Windows GitHub installers

The app and its executable are named **Bediz**. The installer keeps the
existing installation directory and AppId so upgrades can find the existing
installation and saved data.

## Default release workflow

Build the Windows x64 app in **Windows 11 in Parallels**. Prepare it alongside
the Mac build. Both Windows packages use one compiled executable. GitHub
Actions runs independent checks, so a runner queue does not delay publication.

1. Commit the intended source and create the release tag. Use a tag of the
   form `vX.Y.Z-buildN`. Check the Store version in `msix/version.txt` against
   the last submission. The script checks the tag against Cargo, the Mac bundle
   version and build, and the bundled release notes.
2. On the Mac, set `tag` to the intended tag and run
   `python3 scripts/windows-release.py prepare "$tag"` with Python 3.11 or newer.
   This creates `~/Desktop/Bediz-Windows/<tag>/` with a Git bundle, a release
   manifest and the launcher. It uses committed source only. An existing
   folder is left intact. Use `--share PATH` on both commands for a different
   shared folder.
3. In Windows, double-click **Build-Bediz.cmd** in that folder. Parallels
   Standard requires this manual start. Follow `status.txt` and check
   `build.log` after completion. The launcher tests native video export and
   capture cleanup, validates the MSIX, then creates Setup and the portable
   ZIP. It never installs or uninstalls Bediz on the VM.
4. On the Mac, run `python3 scripts/windows-release.py collect "$tag"`.
   Collection checks the source commit, versions, Windows architecture,
   checksums, Store identity and matching executables. It refuses to replace
   different files. Keep each output in its own channel.
   - **GitHub** gets Setup, portable ZIP, both checksum files and the Windows
     JSON manifest in `dist/release-<tag>/`, alongside the Mac downloads.
   - **Partner Center** gets only the real-identity MSIX from
     `dist/store-v<store-version>-build<N>/`. Keep its checksum and JSON locally.
5. Verify the draft assets before publishing. The helper never uploads or
   publishes. Investigate any failed local or hosted checks.

### Windows VM prerequisites

Keep the installed offline tools on the VM. The launcher recognizes the original
build 286 installation. Install updated Windows x64 compilers alongside it,
for example in `rust-1.100.1/bin` under the same tools directory. The launcher
first looks for `rust-<version>` matching the tag's `rust-toolchain.toml`, then
falls back to `rust` and checks the compiler version before building.

For a replacement kit set `BEDIZ_WINDOWS_TOOLS` to a
local directory containing `rust/bin` (pinned Windows x64 Rust and Cargo),
`git/cmd`, `ps/pwsh.exe` (PowerShell 7) and `cache` (offline Cargo home).
Install Visual C++ x64 tools, the Windows SDK with MakePri and MakeAppx,
and Inno Setup 6 in a standard location. The VM reuses the dedicated
`%LOCALAPPDATA%\BedizBuild` checkout and build cache. If Rust or the lockfile
changes, refresh missing offline tools or crates before retrying. The launcher
does not fetch dependencies.

### Independent GitHub validation

After publication, **Windows installer checks** verifies the five Windows
downloads against GitHub's digests and release metadata, then tests the
published installer on a disposable runner. The manual workflow can still
produce a separate validation build as an Actions artifact. It has read-only
repository access and cannot attach release files. Native checks and MSIX
validation continue independently. Keep installation, upgrade, certificate
and removal tests off the personal VM.

## Direct downloads

These downloads are **unsigned**, as requested to match MyPDF. The earlier
production-signature-only publishing rule was replaced explicitly for this
channel. They must not be described as trusted or Microsoft-signed downloads.
Windows may show an unknown publisher/SmartScreen warning. Do not disable security
protections. Store MSIX signing/distribution remains separate; no test certificate
is shipped. Production Authenticode signing can be added when a provider is configured.

Setup uses Inno Setup 6, installs for the current user into
`%LOCALAPPDATA%\Programs\MyImage`, and does not require administrator privileges.
It creates a Bediz Start menu shortcut and Add/Remove Programs entry. Upgrades
replace the old executable and remove the installer-owned legacy shortcuts from the Start menu
and desktop. Desktop and
Open with integration are optional; default image associations are not changed.
Startup remains off by default. Uninstall removes a login entry only when its
command points exactly to this installation. Projects, original images, settings,
recovery, unknown files and other copies' startup entries are preserved.

Save edits and quit the app, including its tray process, before updating or
uninstalling. Setup never requests a forced close. The portable ZIP contains the
same executable, icon, notices and licenses as Setup.

Local Windows build:

```powershell
./scripts/package-windows.ps1 -OutputDirectory dist/windows
```

Requires Rust from `rust-toolchain.toml`, Visual Studio C++ tools, and Inno Setup 6.
CI validates install, repeat installation, binary identity, migration of both
previous shortcut names, the optional Bediz desktop shortcut, Open with
quoting/cleanup, login startup and uninstall with project preservation on a
disposable Windows runner. This does not replace interactive capture, clipboard,
touch/pen, display scaling or tray tests.
