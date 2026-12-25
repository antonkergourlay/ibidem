#!/usr/bin/env bash
# Smoke test of a Mbox Viewer Docker image. Usage, from the repository root:
#   scripts/docker-smoke.sh <image> <version>
# Run by the headless job of .github/workflows/ci.yml and the docker job of release.yml. Needs
# docker and jq. Spec: docs/superpowers/specs/2026-12-07-headless-build-and-docker-design.md.
set -euo pipefail

IMAGE="${1:?usage: scripts/docker-smoke.sh <image> <version>}"
VERSION="${2:?usage: scripts/docker-smoke.sh <image> <version>}"
DATA="/state/com.mboxviewer.viewer"
FIXTURES="$(pwd)/src-tauri/tests/fixtures"
VOLUME="mbox-viewer-smoke-$$"

fail() { echo "docker-smoke: $*" >&2; exit 1; }
run() { docker run --rm -v "$VOLUME:/state" -v "$FIXTURES:/data:ro" "$IMAGE" "$@"; }

docker volume create "$VOLUME" >/dev/null
trap 'docker volume rm -f "$VOLUME" >/dev/null' EXIT

# --version names the version and the headless build.
got="$(docker run --rm "$IMAGE" --version)" || fail "--version exited $?"
[[ "$got" == "mbox-viewer $VERSION (headless)" ]] || fail "--version printed \"$got\""

# --help and the default command (CMD ["--help"]) exit 0 and print the usage. The output is
# captured first: `grep -q` in a pipeline could close it early and, under pipefail, turn a
# SIGPIPE of the docker client into a false failure.
out="$(docker run --rm "$IMAGE" --help)" || fail "--help exited $?"
grep -q '^Usage:' <<<"$out" || fail "--help printed no usage"
out="$(docker run --rm "$IMAGE")" || fail "the default command exited $?"
grep -q '^Usage:' <<<"$out" || fail "the default command printed no usage"

# Without a command, the headless build exits 2 and points to --help.
set +e
err="$(docker run --rm --entrypoint mbox-viewer "$IMAGE" 2>&1 >/dev/null)"
code=$?
set -e
[[ "$code" == 2 && "$err" == *"--help"* ]] || fail "no command: exit $code, \"$err\""

# The container runs as uid 1000.
[[ "$(docker run --rm --entrypoint id "$IMAGE" -u)" == 1000 ]] || fail "not uid 1000"

# Every folder of the app is under /state.
paths="$(run --paths --json)" || fail "--paths exited $?"
jq -e --arg d "$DATA" '
  .data_dir == $d and .logs_dir == ($d + "/logs") and .settings_file == ($d + "/settings.json")
  and (.audit_log | startswith($d + "/logs/")) and (.model_dir | startswith($d + "/"))
  and .executable == "/usr/local/bin/mbox-viewer"' <<<"$paths" >/dev/null \
  || fail "--paths: $paths"

# Index a fixture into the volume as uid 1000, then read it back.
run --index /data/gmail-takeout-sample.mbox --json --progress none \
  | jq -e '.results[0].action == "indexed"' >/dev/null || fail "--index"
count="$(run --count /data/gmail-takeout-sample.mbox)" || fail "--count exited $?"
[[ "$count" =~ ^[0-9]+$ && "$count" -gt 0 ]] || fail "--count printed \"$count\""
run --list-mailboxes --json \
  | jq -e '(.mailboxes | length) == 1 and .mailboxes[0].status == "ready"' >/dev/null \
  || fail "--list-mailboxes"

echo "docker-smoke: $IMAGE passed"
