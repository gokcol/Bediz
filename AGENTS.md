# Bediz releases

Default to **Windows 11 in Parallels** for Windows x64 releases. Follow the
[Windows release guide](packaging/windows/README.md) and use
`python3 scripts/windows-release.py prepare <tag>`, then `collect <tag>`.
Reuse the installed offline tools. Prepare the Mac build in parallel when requested.

GitHub Actions provides independent checks. A queued job alone does not delay
publication of verified local packages. Investigate actual failures. Keep
installation and removal tests on disposable runners. Never send the Store
MSIX to GitHub Releases. Preserve the user's download approval requirements,
including downloads triggered by pushing changes.
