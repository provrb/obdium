#!/usr/bin/env bash
# Verify both desktop consumers point to the relocated diagnostic sources.
set -euo pipefail
if [[ $# -ne 3 || ! -s "$1" || ! -s "$2" || ! -s "$3" ]]; then
    echo 'Usage: check-core-source.sh DESKTOP_METADATA CORE_METADATA NATIVE_METADATA' >&2
    exit 2
fi
jq -n -e --slurpfile desktop "$1" --slurpfile core "$2" --slurpfile native "$3" '
    def package($docs; $name):
        if ($docs | length) == 1 and $docs[0].version == 1
            and ($docs[0].packages | length) == 1
            and $docs[0].packages[0].name == $name
        then $docs[0].packages[0] else error("Unexpected metadata: " + $name) end;
    def portable_path: split("\\") | join("/");
    def lib_source:
        [.targets[] | select(.kind == ["lib"] and .name == "obdium") | .src_path | portable_path]
        | if length == 1 and (.[0] | type) == "string" then .[0]
          else error("Missing unique diagnostic library") end;
    package($desktop; "obdium") as $d
    | package($core; "obdium-core-probe") as $c
    | package($native; "obdium-slint-preview") as $n
    | ($d.manifest_path | portable_path | sub("/Cargo.toml$"; "")) as $backend
    | ($backend + "/core") as $root
    | ($root + "/src/lib.rs") as $source
    | if ($c.manifest_path | portable_path) == ($root + "/Cargo.toml")
        and ($d | lib_source) == $source and ($c | lib_source) == $source
        and ([$n.dependencies[] | select(.name == "obdium-core-probe")] | length) == 1
        and ([$n.dependencies[] | select(.name == "obdium-core-probe" and .rename == "obdium"
              and .kind == null and has("target") and .target == null
              and .optional == false and (.path | portable_path) == $root)] | length) == 1
      then true else error("Desktop consumers do not share the canonical diagnostic source") end
' >/dev/null
echo 'Canonical diagnostic source and native dependency verified'
