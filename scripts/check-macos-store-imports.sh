#!/bin/sh
# Stripped binaries can have chained imports invisible to nm and strings.
set -eu
binary=${1:?Pass the Mach-O executable to check}
imports=$(xcrun dyld_info -imports "$binary")
case "$imports" in
    *"_CGSSetWindowBackgroundBlurRadius"*|*"_CGSMainConnectionID"*)
        echo "Private window blur API linked in $binary" >&2
        exit 1 ;;
    *" (from "*) ;;
    *) echo "No readable Mach-O imports in $binary" >&2; exit 1 ;;
esac
if LC_ALL=C grep -aEq 'CGS(SetWindowBackgroundBlurRadius|MainConnectionID)' "$binary"; then
    echo "Private window blur reference in $binary" >&2
    exit 1
fi
