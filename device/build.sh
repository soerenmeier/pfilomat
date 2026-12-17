#!/bin/bash
# build.sh <buildroot host dir> <channel>
#
# gpui 0.3 needs a newer rust than buildroot's (1.88), so this builds with
# rustup's stable cargo but against the image's sysroot and with its
# compiler and pkg-config, like gliss/build.sh.
set -e
HOST=$1
SYSROOT=$HOST/x86_64-buildroot-linux-gnu/sysroot
# rustup's cargo first, buildroot has its own (too old) cargo in host/bin
export PATH="$HOME/.cargo/bin:$HOST/bin:/usr/bin:/bin"
export BUILD_CHANNEL=$2
export PKG_CONFIG_SYSROOT_DIR=$SYSROOT
export CARGO_BUILD_TARGET=x86_64-unknown-linux-gnu
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-buildroot-linux-gnu-gcc
cd "$(dirname "$0")/.."
cargo +stable build --release -p pfilomat-device
mkdir -p target/rust_build
cp target/x86_64-unknown-linux-gnu/release/pfilomat-device target/rust_build/
