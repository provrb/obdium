#!/usr/bin/env bash
# Read-only check of the actual branch commits, not a synthetic PR merge ref.
set -euo pipefail
# Inspect stored commit objects, not local replacement history.
export GIT_NO_REPLACE_OBJECTS=1
if [[ $# != 2 || ! $1 =~ ^[0-9a-f]{40}$ || ! $2 =~ ^[0-9a-f]{40}$ ]]; then
    echo 'Usage: bash scripts/check-stacked-base.sh <base commit SHA> <head commit SHA>' >&2
    exit 2
fi
base=$1
head=$2
if [[ $(git rev-parse --is-shallow-repository) != false ]]; then
    echo 'Full Git history is required; ancestry cannot be certified.' >&2
    exit 2
fi
if [[ -s $(git rev-parse --git-path info/grafts) ]]; then
    echo 'Legacy grafts prevent raw ancestry certification.' >&2
    exit 2
fi
for sha in "$base" "$head"; do
    if [[ $(git cat-file -t "$sha" 2>/dev/null) != commit ]]; then
        echo "Missing or non-commit object: $sha" >&2
        exit 2
    fi
done
if git merge-base --is-ancestor "$base" "$head"; then
    echo "Stack ancestry verified: $base -> $head"
else
    status=$?
    if [[ $status == 1 ]]; then
        echo "Stale stack: $head does not contain $base" >&2
        exit 1
    fi
    echo 'Unable to verify ancestry.' >&2
    exit 2
fi
