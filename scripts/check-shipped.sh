#!/usr/bin/env bash
# Fails if shipped files contain the build machine's paths. Usage: scripts/check-shipped.sh FILE_OR_DIR...
#
# Every file is read through `strings`: grep alone may skip matches inside
# binaries (.wasm, .so), which embed shader sources and panic locations.
# Missing paths, an empty input, and `strings`/`grep` errors fail the check
# instead of passing it.
set -euo pipefail

if [ "$#" -eq 0 ]; then
    echo 'usage: scripts/check-shipped.sh FILE_OR_DIR...' >&2
    exit 2
fi

root=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd -P)

# Fixed strings: `.` or `+` in a path must not act as a regex.
grep_args=(-F)
home=${HOME:-}
while [ "${home%/}" != "$home" ]; do
    home=${home%/}
done
if [ -n "$home" ]; then
    grep_args+=(-e "$home/")
fi
grep_args+=(-e "$root")

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# Listed first so that a missing path stops the script (set -e).
find "$@" -type f -print0 > "$tmp/files.nul"

found=0
checked=0
while IFS= read -r -d '' f; do
    checked=$((checked + 1))
    if ! LC_ALL=C strings -a "$f" > "$tmp/strings.out"; then
        printf 'error: strings failed on %s\n' "$f" >&2
        exit 1
    fi
    # grep: 0 = matches, 1 = none, anything else = error.
    rc=0
    LC_ALL=C grep "${grep_args[@]}" -- "$tmp/strings.out" > "$tmp/hits.out" || rc=$?
    if [ "$rc" -eq 0 ]; then
        printf 'error: %s (%s matches), e.g.:\n%s\n' "$f" "$(wc -l < "$tmp/hits.out" | tr -d ' ')" \
            "$(LC_ALL=C sed -n 1,3p "$tmp/hits.out")" >&2
        found=1
    elif [ "$rc" -ne 1 ]; then
        printf 'error: grep failed (%s) while scanning %s\n' "$rc" "$f" >&2
        exit 1
    fi
done < "$tmp/files.nul"

if [ "$checked" -eq 0 ]; then
    printf 'error: no files found in %s\n' "$*" >&2
    exit 1
fi
if [ "$found" -ne 0 ]; then
    echo 'error: shipped files contain local paths' >&2
    exit 1
fi
printf 'checked: no local paths in %s\n' "$*"
