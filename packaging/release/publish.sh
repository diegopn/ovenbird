#!/bin/bash
set -euo pipefail

tag="v$VERSION"
test "$GITHUB_REF" = refs/heads/main
error=$(mktemp)
trap 'rm -f "$error"' EXIT

# Keep Store submissions in merge order even if builds finish out of order.
for attempt in $(seq 1 480); do
  pending=$(gh api --paginate --slurp \
    "repos/$GITHUB_REPOSITORY/actions/workflows/publish-release.yml/runs?branch=main&event=push&per_page=100" |
    jq --argjson number "$GITHUB_RUN_NUMBER" \
      '[.[].workflow_runs[] | select(.run_number < $number and .status != "completed")] | length')
  if [ "$pending" -eq 0 ]; then break; fi
  if [ "$attempt" -eq 480 ]; then
    echo "::error::Timed out waiting for earlier publications"
    exit 1
  fi
  sleep 30
done

if latest=$(gh api "repos/$GITHUB_REPOSITORY/releases/latest" --jq .tag_name 2>"$error"); then
  if ! [[ "$latest" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "::error::Latest release has an unexpected version"
    exit 1
  fi
  if [ "$tag" = "$latest" ] || [ "$(printf '%s\n%s\n' "$tag" "$latest" | sort -V | tail -1)" != "$tag" ]; then
    echo "::error::Refusing to publish $tag over $latest. Retry only failed jobs for an existing release."
    exit 1
  fi
elif ! grep -q 'HTTP 404' "$error"; then
  cat "$error" >&2
  exit 1
fi

if gh api "repos/$GITHUB_REPOSITORY/git/ref/tags/$tag" > /dev/null 2>"$error"; then
  :
elif grep -q 'HTTP 404' "$error"; then
  gh api --method POST "repos/$GITHUB_REPOSITORY/git/refs" \
    -f "ref=refs/tags/$tag" -f "sha=$GITHUB_SHA" > /dev/null
else
  cat "$error" >&2
  exit 1
fi

test "$(gh api "repos/$GITHUB_REPOSITORY/commits/$tag" --jq .sha)" = "$GITHUB_SHA"

if release=$(gh api "repos/$GITHUB_REPOSITORY/releases/tags/$tag" 2>"$error"); then
  if [ "$(jq -r .draft <<< "$release")" != true ] ||
     [ "$(jq -r .target_commitish <<< "$release")" != "$GITHUB_SHA" ]; then
    echo "::error::Release $tag already exists or targets another commit"
    exit 1
  fi
elif grep -q 'HTTP 404' "$error"; then
  gh release create "$tag" --verify-tag --target "$GITHUB_SHA" --draft --generate-notes --title "Ovenbird $VERSION"
else
  cat "$error" >&2
  exit 1
fi

gh release upload "$tag" release-assets/* --clobber
gh release edit "$tag" --draft=false --latest
echo "tag=$tag" >> "$GITHUB_OUTPUT"
