#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
check_script="$root/scripts/check-stacked-base.sh"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
git init -q "$tmp/repo"
cd "$tmp/repo"
git config user.name Fixture
git config user.email fixture@example.invalid
git commit -q --allow-empty -m root
root_sha=$(git rev-parse HEAD)
git commit -q --allow-empty -m base
base=$(git rev-parse HEAD)
git commit -q --allow-empty -m head
head=$(git rev-parse HEAD)
git checkout -q --detach "$root_sha"
git commit -q --allow-empty -m divergent
divergent=$(git rev-parse HEAD)
blob=$(printf fixture | git hash-object -w --stdin)
expect() {
    local expected=$1 label=$2 actual=0
    shift 2
    bash "$check_script" "$@" > "$tmp/result" 2>&1 || actual=$?
    if [[ $actual != "$expected" ]]; then
        cat "$tmp/result" >&2
        echo "$label: expected $expected, got $actual" >&2
        exit 1
    fi
    echo "$label: exit $actual (expected)"
}
expect 0 ancestor "$base" "$head"
expect 0 equal "$base" "$base"
expect 1 stale "$head" "$base"
expect 1 divergent "$base" "$divergent"
expect 2 ref-name HEAD "$head"
expect 2 missing 1111111111111111111111111111111111111111 "$head"
expect 2 non-commit "$blob" "$head"
expect 2 missing-argument "$base"
git clone -q --depth 1 "file://$tmp/repo" "$tmp/shallow"
cd "$tmp/shallow"
expect 2 shallow "$divergent" "$divergent"
