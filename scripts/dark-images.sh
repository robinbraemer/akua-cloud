#!/bin/sh
# The pictures in docs/images are drawn for a light page. This writes the same ones for a dark page next to them.
set -eu
cd "$(dirname "$0")/../docs/images"
rm -f ./*-dark.svg
for file in *.svg; do
  sed 's/^svg{.*}$/svg{--ink:#e6edf3;--soft:#9198a1;--line:#6e7681;--fill:#161b22;--paper:#0d1117;--go:#4cc3cc;--gofill:#0f2b2e;--bad:#ff8b73}/' "$file" > "${file%.svg}-dark.svg"
done
