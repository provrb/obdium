#!/usr/bin/env bash
# Execute the actual inline workflow body using an isolated fake gh and sleep.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
awk '/^        run: \|$/ {capture=1; next}
     capture && /^          / {sub(/^          /, ""); print; next}
     capture {exit}' "$root/.github/workflows/main-push-evidence.yml" > "$tmp/evidence.sh"
test -s "$tmp/evidence.sh"
bash -n "$tmp/evidence.sh"
mkdir "$tmp/bin"
export BASE_SHA=1111111111111111111111111111111111111111
export GITHUB_REPOSITORY=fixture/repository RUNNER_TEMP="$tmp"
export PATH="$tmp/bin:$PATH"
cat > "$tmp/bin/sleep" <<'MOCK'
#!/usr/bin/env bash
test "$1" = 30
MOCK
cat > "$tmp/bin/gh" <<'MOCK'
#!/usr/bin/env bash
set -euo pipefail
if [[ "$*" == *git/ref/heads/main* ]]; then
  if [[ "$SCENARIO" == moved && $(cat "$RUNNER_TEMP/count") -gt 0 ]]; then
    echo 2222222222222222222222222222222222222222
  else
    echo "$BASE_SHA"
  fi
  exit
fi
[[ "$*" == *head_sha="$BASE_SHA"* && "$*" == *event=push* && "$*" == *branch=main* ]]
n=$(($(cat "$RUNNER_TEMP/count")+1))
echo "$n" > "$RUNNER_TEMP/count"
if [[ "$SCENARIO" == api_error ]]; then exit 22; fi
for path in ci house-rules rust-format-preflight; do
  status=completed conclusion=success sha="$BASE_SHA" event=push branch=main id=1 attempt=1
  if [[ "$path" == ci ]]; then
    case "$SCENARIO" in
      queued) if [[ "$n" -eq 1 ]]; then status=queued; conclusion=null; fi ;;
      timeout|moved) status=in_progress; conclusion=null ;;
      missing) if [[ "$n" -eq 1 ]]; then continue; fi ;;
      missing_forever) continue ;;
      failed) conclusion=failure ;;
      cancelled) conclusion=cancelled ;;
      wrong_sha) sha=2222222222222222222222222222222222222222 ;;
      wrong_event) event=pull_request ;;
      wrong_branch) branch=other ;;
      newer_failure)
        jq -nc --arg sha "$sha" '{path:".github/workflows/ci.yml",id:1,run_attempt:1,head_sha:$sha,head_branch:"main",event:"push",status:"completed",conclusion:"success"}'
        id=2; conclusion=failure ;;
      rerun_success)
        jq -nc --arg sha "$sha" '{path:".github/workflows/ci.yml",id:1,run_attempt:1,head_sha:$sha,head_branch:"main",event:"push",status:"completed",conclusion:"failure"}'
        attempt=2 ;;
    esac
  fi
  if [[ "$path" == rust-format-preflight && "$SCENARIO" == fmt_failed ]]; then conclusion=failure; fi
  jq -nc --arg path ".github/workflows/$path.yml" --arg sha "$sha" --arg event "$event" --arg branch "$branch" --arg status "$status" --arg conclusion "$conclusion" --argjson id "$id" --argjson attempt "$attempt" '{path:$path,id:$id,run_attempt:$attempt,head_sha:$sha,head_branch:$branch,event:$event,status:$status,conclusion:(if $conclusion=="null" then null else $conclusion end)}'
done
if [[ "$SCENARIO" == additional_runs ]]; then
  jq -nc --arg sha "$BASE_SHA" '
    {path:".github/workflows/core-probe.yml",id:10,run_attempt:1,head_sha:$sha,head_branch:"main",event:"push",status:"completed",conclusion:"failure"},
    {path:".github/workflows/core-probe.yml",id:10,run_attempt:2,head_sha:$sha,head_branch:"main",event:"push",status:"completed",conclusion:"success"},
    {path:".github/workflows/core-probe.yml",id:11,run_attempt:1,head_sha:"2222222222222222222222222222222222222222",head_branch:"main",event:"push",status:"completed",conclusion:"failure"},
    {path:".github/workflows/core-probe.yml",id:12,run_attempt:1,head_sha:$sha,head_branch:"main",event:"pull_request",status:"completed",conclusion:"failure"},
    {path:".github/workflows/core-probe.yml",id:13,run_attempt:1,head_sha:$sha,head_branch:"other",event:"push",status:"completed",conclusion:"failure"},
    {path:".github/workflows/other-check.yml",id:14,run_attempt:1,head_sha:$sha,head_branch:"main",event:"push",status:"completed",conclusion:"failure"}'
fi
MOCK
chmod +x "$tmp/bin/gh" "$tmp/bin/sleep"
check() {
  export SCENARIO=$1
  printf '0\n' > "$tmp/count"
  local actual=0
  bash "$tmp/evidence.sh" > "$tmp/result" 2>&1 || actual=$?
  if [[ "$2" == pass ]]; then test "$actual" -eq 0; else test "$actual" -ne 0; fi
  if [[ $(cat "$tmp/count") != "$3" ]]; then
    cat "$tmp/result" >&2
    echo "Unexpected polling count for $SCENARIO" >&2
    exit 1
  fi
  echo "$SCENARIO: $2 (expected; $3 API samples)"
}
check success pass 1
check queued pass 2
check missing pass 2
check rerun_success pass 1
check failed fail 1
check cancelled fail 1
check fmt_failed fail 1
check newer_failure fail 1
check api_error fail 1
check moved fail 1
check timeout fail 20
check missing_forever fail 20
check wrong_sha fail 20
check wrong_event fail 20
check wrong_branch fail 20
check additional_runs pass 1
# The report retains extra failed workflows for manual review and ignores wrong SHA/event/branch.
jq -e --arg sha "$BASE_SHA" '
  length == 5 and
  ([.[] | select(.path == ".github/workflows/core-probe.yml")] ==
    [{path:".github/workflows/core-probe.yml",id:10,attempt:2,head_sha:$sha,event:"push",status:"completed",conclusion:"success"}]) and
  any(.[]; .path == ".github/workflows/other-check.yml" and .conclusion == "failure")
' "$tmp/main-observed-push-runs.json" > /dev/null
