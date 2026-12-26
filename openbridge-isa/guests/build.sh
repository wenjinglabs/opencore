#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Run with Zig 0.14.1. Different compiler releases can change the ISA subset used.
set -euo pipefail
source_file=""
output=custom
if [[ $# == 1 && $1 == --large-image ]]; then
    source_file=validation/large_image.c
    output=large-image
elif (( $# )); then
    if [[ $# != 1 || $1 != *.c || ! -f $1 ]]; then
        echo "usage: bash guests/build.sh [PROGRAM.c | --large-image]" >&2
        exit 2
    fi
    case "$1" in
        /*) source_file="$1" ;;
        *) source_file="$PWD/$1" ;;
    esac
fi
cd "$(dirname "$0")/.."

build() {
    local dir="build/guests/$1" target="$2" name
    mkdir -p "$dir"
    local flags=(-target "$target" -mcpu=baseline -Oz -g0 -ffreestanding
        -fno-vectorize -fno-slp-vectorize -fno-stack-protector -fno-builtin
        -fno-sanitize=all -nostdlib -fno-pie -no-pie -static -Wall -Wextra -Werror)
    if [[ -n "$source_file" ]]; then
        "${ZIG:-zig}" cc "${flags[@]}" -Iguests "guests/$1.S" "$source_file" -o "$dir/$output"
        return
    fi
    for name in cat upper lower tr wc echo sum; do
        "${ZIG:-zig}" cc "${flags[@]}" "guests/$1.S" "guests/$name.c" -o "$dir/$name"
    done
}

build x64 x86_64-linux-musl
build arm64 aarch64-linux-musl
