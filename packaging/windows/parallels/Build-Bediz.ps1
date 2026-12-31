#requires -Version 7.0
# Runs on Windows, using the existing offline tool installation and a local checkout.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$drop = $env:BEDIZ_DROP
$tools = $env:BEDIZ_WINDOWS_TOOLS
$root = Join-Path $env:LOCALAPPDATA 'BedizBuild'
$target = 'x86_64-pc-windows-msvc'
$env:CARGO_HOME = "$tools\cache"
$env:CARGO_TARGET_DIR = "$root\src\target"
$env:CARGO_NET_OFFLINE = 'true'
$env:CARGO_BUILD_JOBS = '2'
$env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = '-C target-feature=+crt-static'
$env:CARGO_TERM_COLOR = 'never'
$env:GIT_CONFIG_NOSYSTEM = '1'
$env:GIT_CONFIG_GLOBAL = 'NUL'
$env:GIT_TERMINAL_PROMPT = '0'

function Report-Step([string]$message) {
    Write-Host $message -ForegroundColor Cyan
    Set-Content -LiteralPath "$drop\status.txt" -Value $message -Encoding utf8
}

function Confirm-Result([string]$step) {
    if ($LASTEXITCODE -ne 0) { throw "$step failed with exit code $LASTEXITCODE" }
}

function Set-WindowsTools {
    # Windows 11 on Arm can have either native Arm or emulated x64 host tools.
    $kitRoot = [Environment]::GetEnvironmentVariable('ProgramFiles(x86)')
    $tool = $null
    foreach ($base in @($env:ProgramFiles, $kitRoot, $env:ProgramW6432)) {
        $versions = Get-ChildItem "$base\Microsoft Visual Studio\*\*\VC\Tools\MSVC\*" -Directory -ErrorAction SilentlyContinue |
            Sort-Object Name -Descending
        foreach ($vs in $versions) {
            foreach ($hostArch in @('Hostarm64', 'Hostx64', 'Hostx86')) {
                $bin = Join-Path $vs.FullName "bin\$hostArch\x64"
                if ((Test-Path "$bin\link.exe") -and (Test-Path "$bin\cl.exe") -and
                    (Test-Path "$($vs.FullName)\lib\x64\libcmt.lib")) {
                    $tool = $vs.FullName
                    break
                }
            }
            if ($tool) { break }
        }
        if ($tool) { break }
    }
    if (!$tool) { throw 'Missing x64 Visual C++ compiler or libraries.' }
    $sdk = "$kitRoot\Windows Kits\10"
    $ver = Get-ChildItem "$sdk\Lib\10.*" -Directory | Where-Object {
        (Test-Path "$($_.FullName)\um\x64\kernel32.lib") -and (Test-Path "$($_.FullName)\ucrt\x64\libucrt.lib")
    } | Sort-Object { [version]$_.Name } -Descending | Select-Object -First 1 -ExpandProperty Name
    if (!$ver) { throw 'Missing Windows SDK x64 libraries.' }
    $env:LIB = "$tool\lib\x64;$sdk\Lib\$ver\um\x64;$sdk\Lib\$ver\ucrt\x64"
    $env:INCLUDE = "$tool\include;$sdk\Include\$ver\ucrt;$sdk\Include\$ver\shared;$sdk\Include\$ver\um;$sdk\Include\$ver\winrt"
    $env:Path = "$bin;$sdk\bin\$ver\x64;$env:Path"
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER = "$bin\link.exe"
    $env:VSCMD_ARG_TGT_ARCH = 'x64'
    $env:VCToolsInstallDir = "$tool\"
    $env:WindowsSdkDir = "$sdk\"
    $env:WindowsSDKVersion = "$ver\"
}

function Open-ReleaseSource($release) {
    $tag = $release.tag
    if ($tag -cnotmatch '^v[0-9]+\.[0-9]+\.[0-9]+-build[0-9]+$' -or $release.sha -cnotmatch '^[a-f0-9]{40}$') {
        throw 'Invalid release tag or commit.'
    }
    $bundle = "$drop\bediz.bundle"
    if ((Get-FileHash -LiteralPath $bundle).Hash -ne $release.bundleHash) { throw 'Damaged release source.' }
    if (!(Test-Path "$root\src\.git")) {
        git.exe init -q "$root\src"
        Confirm-Result 'Initialize checkout'
    }
    Set-Location -LiteralPath "$root\src"
    git.exe config --local core.autocrlf false
    Confirm-Result 'Set checkout line endings'
    $dirty = git.exe status --porcelain
    Confirm-Result 'Inspect checkout'
    if ($dirty) { throw 'Local changes in the Windows build checkout. No files replaced.' }
    git.exe fetch -q --no-tags $bundle "refs/tags/$($tag):refs/tags/$tag"
    Confirm-Result 'Read release bundle'
    git.exe checkout -q --detach "refs/tags/$tag"
    Confirm-Result 'Check out release'
    $rev = git.exe rev-parse HEAD
    Confirm-Result 'Read revision'
    if ($rev -ne $release.sha) { throw 'Release commit mismatch.' }
    Write-Host "Verified source $rev"
}

$null = New-Item -ItemType Directory -Force $root
# Only one release may use this checkout and its compiled dependencies at a time.
$lock = [IO.File]::Open("$root\build.lock", 'OpenOrCreate', 'ReadWrite', 'None')
$code = 1
try {
    Start-Transcript -LiteralPath "$root\build.log" -Force | Out-Null
    $release = Get-Content -LiteralPath "$drop\release.json" -Raw | ConvertFrom-Json
    Report-Step "Checking $($release.tag) and Windows tools"
    if ($release.rust -cnotmatch '^[0-9]+\.[0-9]+\.[0-9]+$') { throw 'Invalid Rust version.' }
    # Keep earlier releases buildable with the original offline compiler.
    $compiler = "rust-$($release.rust)"
    if (!(Test-Path -LiteralPath "$tools\$compiler")) { $compiler = 'rust' }
    $env:Path = "$tools\$compiler\bin;$tools\git\cmd;$env:Path"
    foreach ($file in @("$compiler\bin\rustc.exe", "$compiler\bin\cargo.exe", 'git\cmd\git.exe')) {
        if (!(Test-Path -LiteralPath "$tools\$file")) { throw "Missing offline tool $file." }
    }
    Set-WindowsTools
    Open-ReleaseSource $release
    $rust = rustc.exe --version
    Confirm-Result 'Rust'
    if ($rust.Split(' ')[1] -ne $release.rust) { throw "Offline tools need Rust $($release.rust)." }
    $options = @('--release', '--locked', '--offline', '--target', $target, '--bin', 'myimage')
    Report-Step "Compiling $($release.tag) for Windows x64"
    cargo.exe build @options --example msix_assets 2>&1 | Out-Host
    Confirm-Result 'Offline Windows build'
    foreach ($test in @('native_windows_edit', 'capture_cleanup_recovers_frees_skipped_during_presentation')) {
        Report-Step "Testing $test"
        $lines = cargo.exe test @options $test -- --test-threads=1 2>&1
        $lines | Out-Host
        Confirm-Result $test
        if (!($lines -match 'test result: ok\. [1-9][0-9]* passed')) { throw "No passing tests for $test" }
    }
    $out = Join-Path $root ("out\" + [guid]::NewGuid().ToString('N'))
    Report-Step 'Building and validating the Microsoft Store package'
    $identity = $release.identity
    $package = @{
        IdentityName = $identity.name
        Publisher = $identity.publisher
        PublisherDisplayName = $identity.publisherDisplayName
        DisplayName = $identity.displayName
        PackageDisplayName = $identity.packageDisplayName
        PackageVersion = $release.store
    }
    & .\scripts\package-msix.ps1 @package -SkipBuild -OutputDirectory "$out\store"
    & .\scripts\test-msix.ps1
    Report-Step 'Packaging the installer and portable ZIP'
    & .\scripts\package-windows.ps1 -SkipBuild -OutputDirectory "$out\windows"
    $dirty = git.exe status --porcelain --untracked-files=no
    Confirm-Result 'Check release source'
    if ($dirty) { throw 'Tracked files changed while building.' }
    $stage = "$drop\pending-$([guid]::NewGuid().ToString('N'))"
    Copy-Item -LiteralPath $out -Destination $stage -Recurse
    Rename-Item -LiteralPath $stage -NewName 'result'
    Report-Step "Ready $($release.sha)"
    $code = 0
} catch {
    Write-Host $_.Exception.Message -ForegroundColor Red
    Write-Host $_.ScriptStackTrace
    Report-Step 'Stopped. Check build.log.'
} finally {
    Stop-Transcript | Out-Null
    Get-Content -LiteralPath "$root\build.log" |
        Where-Object { $_ -notmatch '^(Username|RunAs User|Machine|Host Application|Configuration Name|Process ID):' } |
        ForEach-Object { $_.Replace($env:USERPROFILE, '%USERPROFILE%') } |
        Set-Content -LiteralPath "$drop\build.log" -Encoding utf8
    $lock.Dispose()
}
exit $code
