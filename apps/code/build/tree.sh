#!/bin/bash
# Makes everything around the program: VS Code compiled at the pinned commit, its extensions and the
# extension host. The same steps as .github/actions/setup of RSCode, with every download pinned.
#
#   apps/code/build/tree.sh <folder made by prepare.mjs>
set -euo pipefail
product=$(cd "$(dirname "$0")/.." && pwd)/product.json
cd "$1"
repository=$(jq -r .source.vscode.repository "$product")
commit=$(jq -r .source.vscode.commit "$product")

if [[ $(cat upstream/.commit 2> /dev/null) != "$commit" ]]; then
  rm -rf upstream
  git init -q upstream
  git -C upstream fetch -q --depth 1 "$repository" "$commit"
  git -C upstream checkout -q FETCH_HEAD
  (
    cd upstream
    VSCODE_SKIP_NODE_VERSION_CHECK=1 npx -y pnpm@12.26.0 install --frozen-lockfile
    npx -y pnpm@12.26.0 run compile
    # Nothing that the build or the tests read, and about half of all.
    rm -rf .git out build/node_modules \
      node_modules/.pnpm/{electron@,@openai+codex,@github+copilot,@anthropic-ai+claude-agent-sdk,@microsoft+copilot-sdk,foundry-local-sdk}*
  )
  echo "$commit" > upstream/.commit
fi
port/tools/build/fetch-builtin-extensions
bun port/tools/build/build-exthost
