#!/usr/bin/env bash
set -euo pipefail
repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
check="$repo/scripts/check-core-source.sh"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cat > "$tmp/desktop" <<'JSON'
{"version":1,"packages":[{"name":"obdium","manifest_path":"/repo/backend/Cargo.toml","targets":[{"name":"obdium","kind":["lib"],"src_path":"/repo/backend/core/src/lib.rs"}]}]}
JSON
jq '.packages[0].name="obdium-core-probe" | .packages[0].manifest_path="/repo/backend/core/Cargo.toml"' "$tmp/desktop" > "$tmp/core"
cat > "$tmp/native" <<'JSON'
{"version":1,"packages":[{"name":"obdium-slint-preview","dependencies":[{"name":"obdium-core-probe","rename":"obdium","kind":null,"target":null,"optional":false,"path":"/repo/backend/core"}]}]}
JSON
bash "$check" "$tmp/desktop" "$tmp/core" "$tmp/native"
jq '.packages[0].manifest_path="C:\\Users\\runner\\repo\\backend\\Cargo.toml" | .packages[0].targets[0].src_path="C:\\Users\\runner\\repo\\backend\\core\\src\\lib.rs"' "$tmp/desktop" > "$tmp/windows-desktop"
jq '.packages[0].manifest_path="C:\\Users\\runner\\repo\\backend\\core\\Cargo.toml" | .packages[0].targets[0].src_path="C:\\Users\\runner\\repo\\backend\\core\\src\\lib.rs"' "$tmp/core" > "$tmp/windows-core"
jq '.packages[0].dependencies[0].path="C:\\Users\\runner\\repo\\backend\\core"' "$tmp/native" > "$tmp/windows-native"
bash "$check" "$tmp/windows-desktop" "$tmp/windows-core" "$tmp/windows-native"
reject() {
    if bash "$check" "$1" "$2" "$3" >/dev/null 2>&1; then
        echo 'Unexpectedly accepted divergent core source' >&2
        exit 1
    fi
}
jq '.packages[0].targets[0].src_path="/repo/backend/src/lib.rs"' "$tmp/desktop" > "$tmp/bad"
reject "$tmp/bad" "$tmp/core" "$tmp/native"
jq '.packages[0].targets[0].src_path="/repo/other/lib.rs"' "$tmp/core" > "$tmp/bad"
reject "$tmp/desktop" "$tmp/bad" "$tmp/native"
for mutation in '.packages[0].dependencies[0].path="/repo/old-core"' '.packages[0].dependencies[0].rename="wrong"' '.packages[0].dependencies[0].optional=true' '.packages[0].dependencies=[]' '.packages[0].dependencies += [.packages[0].dependencies[0]]'; do
    jq "$mutation" "$tmp/native" > "$tmp/bad"
    reject "$tmp/desktop" "$tmp/core" "$tmp/bad"
done
for target in 'cfg(windows)' 'cfg(unix)' 'x86_64-pc-windows-msvc'; do
    jq --arg target "$target" '.packages[0].dependencies[0].target=$target' "$tmp/native" > "$tmp/bad"
    reject "$tmp/desktop" "$tmp/core" "$tmp/bad"
done
jq 'del(.packages[0].dependencies[0].target)' "$tmp/native" > "$tmp/bad"
reject "$tmp/desktop" "$tmp/core" "$tmp/bad"
reject "$tmp/desktop" "$tmp/core" "$tmp/missing"
echo 'Core source positive and negative controls passed'
