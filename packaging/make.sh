#!/usr/bin/env bash
# Fills in the files that tell Scoop, winget and Chocolatey about a version:
#   packaging/make.sh <version> <SHA256SUMS.txt> <new folder> [address of the programs]
set -euo pipefail

version=$1 sums=$2 folder=$3
address=${4:-https://github.com/Zerefez/zervitor/releases/download/v$version}

checksum() {
  local found
  found=$(awk -v name="$1" '{ sub(/^\*/, "", $2) } $2 == name { print $1 }' "$sums")
  [ -n "$found" ] || { echo "$sums has no $1" >&2; return 1; }
  echo "$found"
}
x64=$(checksum zervitor.exe)
x86=$(checksum zervitor-x86.exe)
arm64=$(checksum zervitor-arm64.exe)

mkdir "$folder"
cp -R "$(dirname "$0")"/{zervitor.json,winget,chocolatey} "$folder"
sed -i -e "s|@VERSION@|$version|" -e "s|@ADDRESS@|$address|" -e "s|@X64@|$x64|" -e "s|@X86@|$x86|" -e "s|@ARM64@|$arm64|" \
  "$folder"/zervitor.json "$folder"/winget/*.yaml "$folder"/chocolatey/{*.nuspec,tools/*.ps1}
