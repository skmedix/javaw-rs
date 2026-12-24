#!/usr/bin/env bash
# Needs JAVA8 (a JRE), JAVA17 and JAVA21.
set -euo pipefail
cd "$(dirname "$0")/.."

temp=$(mktemp -d)
trap 'rm -rf "$temp"' EXIT

starts() { # <variant> <Java folder> <version prefix>
  local output
  output=$(MINECRAFT_JRE_LOCATION="$(cygpath -w "$2")" "dist/javaw-$1.exe" -version 2>&1) || {
    echo "FAIL $1 exited with an error: $output"
    exit 1
  }
  grep -q "version \"$3" <<<"$output" || {
    echo "FAIL $1 did not start Java $3: $output"
    exit 1
  }
  echo "ok   $1: $(head -n1 <<<"$output")"
}

starts java8 "$JAVA8" 1.8
starts ansi "$JAVA17" 17
starts utf8 "$JAVA21" 21

cp -r "$JAVA21" "$temp/Danilović Иван"
starts utf8 "$temp/Danilović Иван" 21

for variant in utf8 ansi java8; do
  code=0
  MINECRAFT_JRE_LOCATION='C:\missing' "dist/javaw-$variant.exe" -version 2>/dev/null || code=$?
  [ "$code" = 86 ] || { echo "FAIL $variant exited with $code without Java"; exit 1; }

  for export in NvOptimusEnablement AmdPowerXpressRequestHighPerformance; do
    grep -qa "$export" "dist/javaw-$variant.exe" || { echo "FAIL $variant lacks $export"; exit 1; }
  done
done
echo "ok   a missing Java exits with 86, and the GPU exports are there"
