#!/usr/bin/env bash
# Adapted from bunny-holes/saseon, scripts/site.sh (MIT).
set -euo pipefail
cd "$(dirname "$0")/.."

repo=bunny-holes/burrow
release() {
    gh release view "$@" -R "$repo" --json tagName,publishedAt,isPrerelease,isDraft,assets \
        --jq '{tagName,publishedAt,isPrerelease,isDraft,assets:[.assets[]|{name,size,url,state}]}'
}

# Latest and a preview are independent channels. Never use the workspace version as a download.
mkdir -p target
preview=$(gh release list -R "$repo" --exclude-drafts --limit 1000 \
    --json tagName,isPrerelease,publishedAt \
    --jq '[.[] | select(.isPrerelease and (.tagName | test("^v2[.]0[.]0-next[.][0-9]+$")))] | sort_by(.publishedAt) | last | .tagName // empty')
{
    printf '{"stable":'
    release
    printf ',"preview":'
    if [[ -n "$preview" ]]; then
        release "$preview"
    else
        printf null
    fi
    printf '}\n'
} > target/releases.json.tmp
mv target/releases.json.tmp target/releases.json

pnpm --dir design install --frozen-lockfile
pnpm --dir site install --frozen-lockfile
pnpm --dir site check
pnpm --dir site build
pnpm --dir design build

out=target/site
rm -rf "$out"
mkdir -p "$out/draft"
cp -R site/build/. "$out/"
cp design/build/index.html "$out/draft/"
echo "Built $out"

if [[ ${1:-} == deploy ]]; then
    vpx wrangler@4 deploy
fi
