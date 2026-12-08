#!/usr/bin/env bash
# Check the native Cargo dependency tree or complete generated Cargo.lock.
set -euo pipefail

if [[ ( $# -ne 2 && $# -ne 3 ) || ( "$1" != core && "$1" != native ) ]]; then
    echo 'Usage: check-native-deps.sh core|native CARGO_TREE_FILE [CARGO_LOCK_FILE]' >&2
    exit 2
fi
mode=$1
tree=$2
if [[ ! -f "$tree" || ! -s "$tree" ]]; then
    echo 'Missing or empty dependency tree' >&2
    exit 2
fi

# Match whole package families, including bindings and runtime subcrates.
forbidden='^(tauri|wry|webkit2gtk|webview2-com|javascriptcore-rs)([-[:space:]]|$)'
if [[ "$mode" == core ]]; then
    forbidden='^(tauri|wry|webkit2gtk|webview2-com|javascriptcore-rs|slint|i-slint)([-[:space:]]|$)'
fi

if grep -E "$forbidden" "$tree"; then
    echo 'Forbidden GUI or legacy WebView dependency' >&2
    exit 1
else
    status=$?
    if [[ "$status" -ne 1 ]]; then
        exit "$status"
    fi
fi

grep -qE '^obdium-core-probe v' "$tree"
if [[ "$mode" == native ]]; then
    grep -qE '^slint v' "$tree"
fi

# Cargo's generated lockfile records packages from every resolved platform,
# feature and dependency kind. Check package names, not arbitrary text.
# Cargo's own --locked metadata/build validation remains mandatory.
if [[ $# -eq 3 ]]; then
    lock=$3
    if [[ ! -f "$lock" || ! -s "$lock" ]]; then
        echo 'Missing or empty Cargo.lock' >&2
        exit 2
    fi
    names=$(awk '
        /^\[\[package\]\][[:space:]]*$/ {
            if (in_package && !named) exit 1
            in_package = 1
            named = 0
            next
        }
        in_package && /^name[[:space:]]*=/ {
            if (named || $0 !~ /^name = "[A-Za-z0-9_-]+"[[:space:]]*$/) exit 1
            name = $0
            sub(/^name = "/, "", name)
            sub(/"[[:space:]]*$/, "", name)
            print name
            named = 1
        }
        END {
            if (!in_package || !named) exit 1
        }
    ' "$lock")
    if [[ -z "$names" ]]; then
        echo 'No package names in Cargo.lock' >&2
        exit 1
    fi
    if grep -E "$forbidden" <<< "$names"; then
        echo 'Forbidden GUI or legacy WebView package in Cargo.lock' >&2
        exit 1
    else
        status=$?
        if [[ "$status" -ne 1 ]]; then
            exit "$status"
        fi
    fi
    grep -qx 'obdium-core-probe' <<< "$names"
    if [[ "$mode" == native ]]; then
        grep -qx 'slint' <<< "$names"
    fi
fi
