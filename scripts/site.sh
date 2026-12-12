#!/usr/bin/env bash
# Adapted from bunny-holes/saseon, scripts/site.sh (MIT).
# Build only. The domain and deployment method are still undecided.
set -euo pipefail
cd "$(dirname "$0")/.."

pnpm --dir site install --frozen-lockfile
pnpm --dir site check
pnpm --dir site build

if [[ -f design/package.json ]]; then
    pnpm --dir design install --frozen-lockfile
    pnpm --dir design build
fi

out=target/site
rm -rf "$out"
mkdir -p "$out"
cp -R site/build/. "$out/"
if [[ -f design/package.json ]]; then
    mkdir -p "$out/draft"
    cp design/build/index.html "$out/draft/"
fi
echo "Built $out"
