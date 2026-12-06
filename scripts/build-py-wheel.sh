#!/usr/bin/env bash
# Builds the PyPI wheels into target/wheels and checks them: `twine
# check`, the files they must contain, and no internal documents or local
# paths. Publishing is a separate, manual step. Needs a virtualenv in .venv
# (or $VIRTUAL_ENV) with maturin and twine, and wasm-pack.
#
#   scripts/build-py-wheel.sh          the wheel of this platform
#   scripts/build-py-wheel.sh --all    the released set: macOS arm64 and
#       x86_64, manylinux2014 x86_64 and aarch64 (cross-built with zig),
#       Windows x86_64 (cross-built with cargo-xwin). Run on macOS; needs
#       `uv pip install ziglang cargo-xwin` in the virtualenv and the five
#       rustup targets.
set -euo pipefail
cd "$(dirname "$0")/.."

venv=${VIRTUAL_ENV:-$PWD/.venv}
out=$PWD/target/wheels
# The Jupyter front end, built with the same flags.
scripts/build-py-static.sh

. scripts/release-env.sh
rm -rf "$out"
build() {
    (cd crates/ferrochart-py && VIRTUAL_ENV="$venv" PATH="$venv/bin:$PATH" \
        "$venv/bin/maturin" build --release -o "$out" "$@")
}
if [ "${1:-}" = "--all" ]; then
    build --target aarch64-apple-darwin
    build --target x86_64-apple-darwin
    build --target x86_64-unknown-linux-gnu --zig --compatibility manylinux2014
    build --target aarch64-unknown-linux-gnu --zig --compatibility manylinux2014
    build --target x86_64-pc-windows-msvc
    [ "$(ls "$out"/*.whl | wc -l)" -eq 5 ] || { echo "error: expected 5 wheels" >&2; exit 1; }
else
    build
fi
"$venv/bin/twine" check --strict "$out"/*.whl

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
for w in "$out"/*.whl; do
    dir="$tmp/$(basename "$w")"
    unzip -q "$w" -d "$dir"
    for f in ferrochart/__init__.py ferrochart/static/widget.js ferrochart/static/ferrochart_wasm.js \
        ferrochart/static/ferrochart_wasm_bg.wasm ferrochart/py.typed; do
        [ -f "$dir/$f" ] || { echo "error: $w lacks $f" >&2; exit 1; }
    done
    ls "$dir"/ferrochart/_native.* >/dev/null
    ls "$dir"/*.dist-info/licenses/LICENSE-APACHE >/dev/null
    if find "$dir" -name '__pycache__' -o -name '*.pyc' -o -name 'sboms' | grep -q .; then
        echo "error: $w contains byte code or an SBOM" >&2
        exit 1
    fi
done
scripts/check-shipped.sh "$tmp"
ls -l "$out"
