#!/bin/bash
# Build taskboard-release and print its path. Its own target folder, whatever CARGO_TARGET_DIR says.
set -euo pipefail
DIR="$(cd "$(dirname "$0")" && pwd)"
cargo build --release --locked -q --manifest-path "$DIR/Cargo.toml" --target-dir "$DIR/target" >&2
echo "$DIR/target/release/taskboard-release"
