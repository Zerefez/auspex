#!/usr/bin/env bash
# Opens the pull request that gives winget a version:
#   packaging/send-winget.sh <version> <folder with the filled in files>
# GH_TOKEN belongs to the account with the fork of winget-pkgs. It may be a classic one
# with public_repo. Works through GitHub's API, since that repository is too large to clone.
set -euo pipefail

version=$1 folder=$2
title="New version: Zerefez.Zervitor version $version"
branch="Zerefez.Zervitor-$version"
upstream=repos/microsoft/winget-pkgs

read -r owner id < <(gh api user --jq '"\(.login) \(.id)"')
fork="repos/$owner/winget-pkgs"

sent=$(gh api "$upstream/pulls?state=all&head=$owner:$branch" --jq '.[0].html_url // empty')
if [ -n "$sent" ]; then
  echo "Already sent: $sent"
  exit
fi

# The branch is there without a request if an earlier try stopped halfway.
if ! gh api "$fork/git/ref/heads/$branch" --silent 2>/dev/null; then
  read -r parent base < <(gh api "$upstream/commits/master" --jq '"\(.sha) \(.commit.tree.sha)"')
  tree=$(
    for file in "$folder"/*.yaml; do
      jq -n --rawfile content "$file" --arg path "manifests/z/Zerefez/Zervitor/$version/$(basename "$file")" \
        '{path: $path, mode: "100644", type: "blob", content: $content}'
    done | jq -s --arg base "$base" '{base_tree: $base, tree: .}' | gh api "$fork/git/trees" --input - --jq .sha
  )
  commit=$(
    jq -n --arg message "$title" --arg tree "$tree" --arg parent "$parent" \
      --arg name "$owner" --arg email "$id+$owner@users.noreply.github.com" \
      '{message: $message, tree: $tree, parents: [$parent], author: {name: $name, email: $email}}' |
      gh api "$fork/git/commits" --input - --jq .sha
  )
  gh api "$fork/git/refs" -f ref="refs/heads/$branch" -f sha="$commit" --silent
fi

body="## 📖 Description

Updates Zervitor to $version. Zervitor is a small open source (MIT) system monitor that hides in the screen edge.

- What is new: https://github.com/Zerefez/zervitor/releases/tag/v$version
- I maintain Zervitor. Its release workflow opened this request.
- The programs aren't signed yet. GitHub Actions builds them from the public code, and \`gh attestation verify zervitor.exe --repo Zerefez/zervitor\` confirms it.
- Zervitor asks for administrator rights when it starts, because Windows has no other way to read CPU temperature and fan speeds. Installing it doesn't need them.

## ✅ Checklist

- [x] Signed the [Contributor License Agreement](https://cla.opensource.microsoft.com)
- [ ] Linked to an issue (if applicable)

## 📦 Manifest Checklist

- [x] Checked that there aren't other open [pull requests](https://github.com/microsoft/winget-pkgs/pulls) for the same manifest update/change
- [x] This PR only modifies one (1) manifest
- [x] Validated manifest locally with \`winget validate --manifest <path>\`
- [ ] Tested manifest locally with \`winget install --manifest <path>\`
- [x] Manifest conforms to the [1.28 schema](https://github.com/microsoft/winget-pkgs/tree/master/doc/manifest/schema/1.28.0)"

gh api "$upstream/pulls" -f title="$title" -f head="$owner:$branch" -f base=master -f body="$body" --jq .html_url
