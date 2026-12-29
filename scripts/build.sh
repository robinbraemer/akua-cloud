#!/bin/sh
# Builds cello and then akua, which carries it inside, for the machine this runs on. The result: akua/target/release/akua
# Needs Rust (rustup picks the version named in cello/rust-toolchain.toml) and a C compiler.
set -eu
cd "$(dirname "$0")/.."
jobs=${JOBS:-4}
target=$PWD/akua/target
mkdir -p "$target"
# ARM servers come with memory pages of 4, 16 or 64 KB. This fits all of them.
[ "$(uname -sm)" != "Linux aarch64" ] || export JEMALLOC_SYS_WITH_LG_PAGE=16
(cd cello && cargo build --locked -j "$jobs" --profile ci -p cello)
gzip -1 -c cello/target/ci/cello > "$target/cello.gz"
(cd akua && AKUA_CELLO=$target/cello.gz cargo build --release --locked -j "$jobs")
ls -lh "$target/release/akua"
