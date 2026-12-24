#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build --release --locked
rm -rf dist
mkdir dist
for variant in utf8 ansi java8; do
  cp "target/x86_64-pc-windows-msvc/release/$variant.exe" "dist/javaw-$variant.exe"
done

cd dist
for exe in *.exe; do
  sha1sum --text "$exe" > "$exe.sha1"
  sha256sum --text "$exe" > "$exe.sha256"
done
cat ./*.sha256
