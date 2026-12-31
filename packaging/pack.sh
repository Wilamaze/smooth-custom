#!/usr/bin/env bash
# Puts together what people download: pack.sh <smooth.exe> <version> <owner/repo> <Gumdrop.zip>
set -euo pipefail
exe=$(realpath "$1"); version=$2; repo=$3; out=$(realpath -m "$4")
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
mkdir -p "$work/Gumdrop/App files"
# Windows wants its own line ends in these.
crlf() { sed -e 's/\r$//' -e "s#@VERSION@#$version#g" -e "s#@REPO@#$repo#g" -e 's/$/\r/' "$1" > "$2"; }
crlf "$here/Install or Update Gumdrop.bat" "$work/Gumdrop/Install or Update Gumdrop.bat"
crlf "$here/READ ME.txt" "$work/Gumdrop/READ ME.txt"
crlf "$here/Bring taskbar back.bat" "$work/Gumdrop/App files/Bring taskbar back.bat"
crlf "$here/../LICENSE" "$work/Gumdrop/App files/LICENSE.txt"
cp "$exe" "$work/Gumdrop/App files/smooth.exe"
rm -f "$out"
(cd "$work" && zip -qr "$out" Gumdrop)
