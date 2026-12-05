#!/usr/bin/env bash
# Require identical declarations for each core dependency; desktop-only dependencies may be omitted.
set -euo pipefail
if [[ $# -ne 2 || ! -s "$1" || ! -s "$2" ]]; then
    echo 'Usage: check-core-manifest.sh DESKTOP_METADATA CORE_METADATA' >&2
    exit 2
fi

jq -n -e --slurpfile desktop "$1" --slurpfile core "$2" '
    def fail($message): error($message);
    def root($document; $name):
        if ($document | length) != 1 then fail("Expected exactly one metadata document")
        else $document[0] end
        | if .version != 1 or (.packages | type) != "array"
             or (.packages | length) != 1 or .packages[0].name != $name
          then fail("Unexpected Cargo metadata root: " + $name)
          else .packages[0] end
        | if (.dependencies | type) != "array" then fail("Missing dependency declarations")
          else .dependencies end;
    def normal:
        map(
            if (.name | type) != "string" or (.req | type) != "string"
               or (.features | type) != "array"
               or (.features | all(type == "string")) != true
               or (.optional | type) != "boolean"
               or (.uses_default_features | type) != "boolean"
               or (.kind != null and .kind != "dev" and .kind != "build")
            then fail("Malformed dependency declaration") else . end
        )
        | map(select(.kind == null));
    def desktop_only:
        .name == "tauri" or .name == "tauri-plugin-shell"
        or .name == "tauri-plugin-fs" or .name == "tauri-plugin-dialog";
    def canonical:
        if length == 0 then fail("Empty core dependency set") else . end
        | map(
            if .path != null then fail("Path dependency needs explicit extraction review")
            else {
                name, req, source, registry, rename, target, optional,
                uses_default_features, features: (.features | sort)
            } end
        )
        | sort_by([.name, .rename, .target, .req, .source, .registry, .optional,
                   .uses_default_features, .features])
        | if length == (unique_by([.name, .rename, .target]) | length) then .
          else fail("Duplicate dependency declaration") end;
    (root($desktop; "obdium") | normal | map(select(desktop_only | not)) | canonical) as $expected
    | (root($core; "obdium-core-probe") | normal | canonical) as $actual
    | if all($actual[]; . as $dependency | any($expected[]; . == $dependency)) then true
      else fail("Core dependencies must match desktop declarations; review and synchronize manifests")
      end
' >/dev/null
echo 'Headless core dependencies match desktop declarations'
