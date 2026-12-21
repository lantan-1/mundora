#!/usr/bin/env bash
# Linux compiler and standalone WebGL 2 runtime. Cargo never goes online implicitly.
set -euo pipefail
caller="$PWD"
here="$(cd -- "$(dirname -- "$0")" && pwd)"
cd "$here"
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$here/target/linux}"
[[ "$CARGO_TARGET_DIR" = /* ]] || export CARGO_TARGET_DIR="$caller/$CARGO_TARGET_DIR"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
manifest=linux/Cargo.toml
mode=release
test_first=1
while (( $# )); do
    case "$1" in
        --debug) mode=debug ;;
        --skip-tests) test_first=0 ;;
        --) shift; break ;;
        *) printf 'Usage: ./build.sh [--debug] [--skip-tests] [-- SPEC OUTPUT [OPTIONS]]\n' >&2; exit 2 ;;
    esac
    shift
done
if (( $# == 1 )); then printf 'Both SPEC and a new OUTPUT directory are required.\n' >&2; exit 2; fi
opts=(--offline --locked --manifest-path "$manifest")
if ((test_first)); then cargo test "${opts[@]}" --quiet >&2; fi
if [[ "$mode" == release ]]; then opts+=(--release); fi
cargo build "${opts[@]}" --bin specforge >&2
cargo build "${opts[@]}" --bin Voyager >&2
bin="$CARGO_TARGET_DIR/$mode"
# Replace the compiler's own runtime only after a successful build.
tmp="$bin/voyager.wasm.$$.new"
trap 'rm -f -- "$tmp"' EXIT
rustc --edition 2021 src/voyager_web.rs --target wasm32-unknown-unknown --crate-type cdylib \
      -C opt-level=3 -C codegen-units=2 -C panic=abort -C strip=symbols -o "$tmp"
mv -f -- "$tmp" "$bin/voyager.wasm"
"$bin/specforge" --version >&2
if (( $# )); then
    cd "$caller"
    exec "$bin/specforge" build "$@"
fi
