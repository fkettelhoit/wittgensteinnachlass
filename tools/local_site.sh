#!/bin/bash
# The site with a search of its own, all on this computer (`make local`), to try out changes
# without deploying: http://localhost:1314/. Unlike `make serve`, whose search asks the live
# index, this one searches an index made from the files as they are here. Stop it with Ctrl-C.
#
# Everything it needs is kept in .local/ (git-ignored; delete it to start afresh): Meilisearch
# (downloaded the first time, about 350 MB), its index, and the rendered site. It neither reads
# nor changes the live index, and can run next to `make serve`.
#
# Changes to the layouts, styles and scripts show at once; after changes to the texts or to
# tools/search-index, start it again (indexing takes about ten seconds).

set -euo pipefail

cd "$(dirname "$0")/.."
LOCAL="$PWD/.local"
SITE_PORT="${SITE_PORT:-1314}"
SEARCH_PORT="${SEARCH_PORT:-7710}"
SEARCH_URL="http://127.0.0.1:$SEARCH_PORT"

VERSION="v1.60.2"
case "$(uname -s) $(uname -m)" in
  "Darwin arm64") BUILD="macos-apple-silicon" SHA256="c257a00aa20fe22ed13830ba613849e6aa688a8a20fd29bbcb503a11a2c2156d" ;;
  "Darwin x86_64") BUILD="macos-amd64" SHA256="a111d334571d8d38c4ad5966eb23c57cd1226efe2142ea7ffffab1e88138e20e" ;;
  "Linux x86_64") BUILD="linux-amd64" SHA256="81c44a22db2181fe85df5374ebf3869dc48fc2d04783fae3d170b25d1fab9f0d" ;;
  "Linux aarch64") BUILD="linux-aarch64" SHA256="4a0ee80921333870ec1fee190da86f365b6495a67f25c3842a04eca5569ec234" ;;
  *) echo "No Meilisearch build for this computer." >&2; exit 1 ;;
esac

MEILISEARCH="$LOCAL/meilisearch-$VERSION"
if [ ! -x "$MEILISEARCH" ]; then
  echo "Downloading Meilisearch $VERSION…"
  mkdir -p "$LOCAL"
  curl -fL --progress-bar -o "$MEILISEARCH.part" \
    "https://github.com/meilisearch/meilisearch/releases/download/$VERSION/meilisearch-$BUILD"
  echo "$SHA256  $MEILISEARCH.part" | shasum -a 256 -c - >/dev/null || { echo "The download is damaged." >&2; exit 1; }
  chmod +x "$MEILISEARCH.part"
  mv "$MEILISEARCH.part" "$MEILISEARCH"
fi

if curl -s -o /dev/null "$SEARCH_URL/health"; then
  echo "Port $SEARCH_PORT is taken: is the local site running already? (Or set SEARCH_PORT.)" >&2
  exit 1
fi

# site/public/ is left alone, as a running `make serve` serves its pages from there.
KEEP_PUBLIC=1 make content

trap 'kill $(jobs -p) 2>/dev/null || true' EXIT
trap 'exit 0' INT TERM

# Without a master key it takes any key; only this computer can reach it.
"$MEILISEARCH" --no-analytics --http-addr "127.0.0.1:$SEARCH_PORT" --db-path "$LOCAL/index" --log-level ERROR >/dev/null &
for _ in $(seq 100); do
  curl -s -o /dev/null "$SEARCH_URL/health" && break
  sleep 0.1
done
# These options take precedence over the live index's in .env.
(cd tools/search-index && cargo run --release -- --meili-host "$SEARCH_URL" --meili-key local --index-prefix local)

HUGO_PARAMS_MEILIHOST="$SEARCH_URL" HUGO_PARAMS_MEILISEARCHKEY=local HUGO_PARAMS_MEILIINDEX=local \
  hugo server -s site -e staging -p "$SITE_PORT" -d "$LOCAL/public" --noHTTPCache &
wait $!
