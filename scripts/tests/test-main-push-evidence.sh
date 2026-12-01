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
  if [[ ( "$SCENARIO" == moved || "$SCENARIO" == transition_moved ) && $(cat "$RUNNER_TEMP/count") -gt 0 ]]; then
    echo 2222222222222222222222222222222222222222
  else
    echo "$BASE_SHA"
  fi
  exit
fi
if [[ "$SCENARIO" == transition_* ]]; then
  if [[ "$*" == *actions/runs/1/jobs* ]]; then
    [[ "$*" == *filter=latest* ]]
    for name in 'Frontend JavaScript syntax' 'Rust / ubuntu-24.04' 'Rust / windows-latest' 'Rust / macos-latest'; do
      sha="$BASE_SHA" status=completed conclusion=success run=1
      if [[ "$name" == 'Rust / macos-latest' ]]; then
        case "$SCENARIO" in
          transition_queued) status=queued; conclusion=null ;;
          transition_mac_failed) conclusion=failure ;;
          transition_mac_success) ;;
          *) conclusion=cancelled ;;
        esac
      elif [[ "$name" == 'Rust / windows-latest' ]]; then
        case "$SCENARIO" in
          transition_active_failed) conclusion=failure ;;
          transition_active_pending) status=in_progress; conclusion=null ;;
          transition_active_missing) continue ;;
          transition_job_sha) sha=2222222222222222222222222222222222222222 ;;
          transition_job_run) run=2 ;;
        esac
      fi
      jq -nc --arg name "$name" --arg sha "$sha" --arg status "$status" --arg conclusion "$conclusion" --argjson run "$run" '{name:$name,id:5,run_id:$run,head_sha:$sha,status:$status,conclusion:(if $conclusion=="null" then null else $conclusion end)}'
    done
    if [[ "$SCENARIO" == transition_extra_job ]]; then
      jq -nc --arg sha "$BASE_SHA" '{name:"Unexpected",id:6,run_id:1,head_sha:$sha,status:"completed",conclusion:"failure"}'
    fi
    exit
  fi
  if [[ "$*" == *actions/runs/1 ]]; then
    jq -nc --arg sha "$BASE_SHA" '{id:1,run_attempt:1,head_sha:$sha,head_branch:"main",event:"push",path:".github/workflows/ci.yml"}'
    exit
  fi
fi
[[ "$*" == *head_sha="$BASE_SHA"* && "$*" == *event=push* && "$*" == *branch=main* ]]
n=$(($(cat "$RUNNER_TEMP/count")+1))
echo "$n" > "$RUNNER_TEMP/count"
if [[ "$SCENARIO" == api_error ]]; then exit 22; fi
paths=(ci house-rules rust-format-preflight)
if [[ "$SCENARIO" == transition_* ]]; then paths+=(core-probe); fi
for path in "${paths[@]}"; do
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
  if [[ "$SCENARIO" == transition_* ]]; then
    if [[ "$path" == ci ]]; then
      case "$SCENARIO" in
        transition_queued) status=queued; conclusion=null ;;
        transition_mac_success) ;;
        *) conclusion=failure ;;
      esac
      if [[ "$SCENARIO" == transition_new_attempt && "$n" -gt 1 ]]; then attempt=2; fi
    elif [[ "$path" == core-probe ]]; then
      case "$SCENARIO" in
        transition_core_failed) conclusion=failure ;;
        transition_core_missing) continue ;;
        transition_core_changed) if [[ "$n" -gt 1 ]]; then attempt=2; conclusion=failure; fi ;;
      esac
    fi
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

# Exact, one-time governance transition; the default branch above remains strict.
export BASE_SHA=42fb4d096aec374f6b13ad7d129c83a9560f73bc
export GITHUB_REPOSITORY=croquete1/obdium PR_NUMBER=93
check transition_queued pass 2
check transition_cancelled pass 2
check transition_mac_success pass 2
check transition_mac_failed fail 1
check transition_active_failed fail 1
check transition_active_pending fail 1
check transition_active_missing fail 1
check transition_job_sha fail 1
check transition_job_run fail 1
check transition_extra_job fail 1
check transition_core_failed fail 1
check transition_core_missing fail 1
check transition_new_attempt fail 2
check transition_core_changed fail 2
check transition_moved fail 2
export PR_NUMBER=94
check transition_cancelled fail 1
export PR_NUMBER=93 GITHUB_REPOSITORY=fixture/repository
check transition_cancelled fail 1
export GITHUB_REPOSITORY=croquete1/obdium BASE_SHA=1111111111111111111111111111111111111111
check transition_cancelled fail 1
