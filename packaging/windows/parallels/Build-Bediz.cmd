@echo off
setlocal EnableExtensions DisableDelayedExpansion
title Bediz - Windows x64 release
rem Map a Windows drive for the shared Mac Desktop, even on a UNC share.
pushd "%~dp0" || goto failed
set "BEDIZ_DROP=%CD%"
if exist "result\" goto complete
if not defined BEDIZ_WINDOWS_TOOLS set "BEDIZ_WINDOWS_TOOLS=%LOCALAPPDATA%\BedizTools"
rem Reuse the original offline tool installation on the release VM.
if not exist "%BEDIZ_WINDOWS_TOOLS%\ps\pwsh.exe" if exist "%LOCALAPPDATA%\Bediz286-6c096a7\bediz-ready.txt" set "BEDIZ_WINDOWS_TOOLS=%LOCALAPPDATA%\Bediz286-6c096a7"
if not exist "%BEDIZ_WINDOWS_TOOLS%\ps\pwsh.exe" goto missing
set "POWERSHELL_TELEMETRY_OPTOUT=1"
set "POWERSHELL_UPDATECHECK=Off"
set "DOTNET_CLI_TELEMETRY_OPTOUT=1"
echo Building offline. Leave this window open until the build finishes.
"%BEDIZ_WINDOWS_TOOLS%\ps\pwsh.exe" -NoLogo -NoProfile -File "%BEDIZ_DROP%\Build-Bediz.ps1"
if errorlevel 1 goto failed
:complete
echo Build complete. The result folder is ready for verification on the Mac.
popd
pause
exit /b 0
:missing
echo Offline tools missing. Set BEDIZ_WINDOWS_TOOLS to the installed kit.
:failed
echo Windows build stopped. Check the last message above.
pause
exit /b 1
