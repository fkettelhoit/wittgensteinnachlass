SANGBLEU_DIR = site/fonts/sangbleu

# Directory holding SangBleu Empire TTFs for the covers tool (Inkscape text-to-path).
# Locally these come from the source font package; CI decompresses WOFF2 into a
# build-only dir and overrides this.
COVERS_FONT_DIR ?= ../../../sangbleu/web files

# Extra flags for the covers tool. CI sets COVERS_FLAGS=--no-font-face so Inkscape
# resolves SangBleu via fontconfig (headless Linux rejects @font-face file:// rules).
COVERS_FLAGS ?=

# Hugo environment for the quick and serve targets. Set ENV=production to
# preview the layouts with the language controls hidden.
ENV ?= staging

.PHONY: all production staging quick serve local deploy content check-fonts viz covers epub epub-reading epub-genetic pdf pdf-reading pdf-genetic graphics fix translate verify check check-html check-links check-render check-epub check-search index similar clean

# --- Full site builds -------------------------------------------------------
# Both environments generate the bilingual pages. Production hides the
# German/English links and the search language switcher.

all: production

production: check-fonts viz covers epub pdf content
	hugo -s site -e production

staging: check-fonts viz covers epub pdf content
	hugo -s site -e staging

# --- Local development ------------------------------------------------------
# Both assume the generated assets (viz, covers, epub, pdf, graphics-cropped) already
# exist from a prior full build — they only rebuild content and re-render Hugo.

# Fast static rebuild into site/public. Staging by default.
quick: content
	hugo -s site -e $(ENV)

# Live preview with auto-reload. Staging by default.
# Loads the git-ignored repo-root .env (the same file `make index` uses) and maps its
# MEILI_* values onto the HUGO_PARAMS_* names Hugo reads, so the /search page works locally
# without exporting anything by hand. Only the read-only search key reaches Hugo.
serve: content
	@[ -f .env ] && . ./.env; \
		HUGO_PARAMS_MEILIHOST="$$MEILI_HOST" \
		HUGO_PARAMS_MEILISEARCHKEY="$$MEILI_SEARCH_KEY" \
		HUGO_PARAMS_MEILIINDEX="$$MEILI_INDEX_PREFIX" \
		hugo server -s site -e $(ENV)

# The same with a search of its own instead of the live one, to try out changes to the search
# or the texts without deploying: http://localhost:1314/ (see tools/local_site.sh).
local:
	tools/local_site.sh

# --- Deploy -----------------------------------------------------------------
# Production Hugo build + lftp mirror to BunnyCDN. Does NOT regenerate assets —
# run `make production` first if covers, ebooks, PDFs, or visualizations changed.
deploy: content
	hugo -s site -e production
	tools/deploy_site.sh

# --- Build steps ------------------------------------------------------------

# Hugo content (needs md/ + md-en/, and similar/similar.tsv for the version links)
content: similar
	tools/build_site.sh

check-fonts:
	@if [ ! -f "$(SANGBLEU_DIR)/SangBleuEmpire-Regular-WebS.woff2" ]; then \
		echo "Error: SangBleu fonts not found in $(SANGBLEU_DIR)/"; \
		echo "These are licensed fonts that must be obtained separately."; \
		echo "See $(SANGBLEU_DIR)/README.md for details."; \
		exit 1; \
	fi

# Visualizations (needs md/ + similar/similar.tsv)
viz: similar
	cd tools/visualize && cargo run --release -- --all --all-docs --all-similar

# Covers (independent, needs only md/ and genetic/): for each document also one for its
# Genetic text, in covers/genetic/
covers:
	cd tools/covers && cargo run --release -- --all $(COVERS_FLAGS) \
		--font-bold "$(COVERS_FONT_DIR)/SangBleuEmpire-Bold-WebS.ttf" \
		--font-regular "$(COVERS_FONT_DIR)/SangBleuEmpire-Regular-WebS.ttf"
	# The works with their English titles, for the German/English home page.
	cd tools/covers && cargo run --release -- --all --english --output ../../covers/en $(COVERS_FLAGS) \
		--font-bold "$(COVERS_FONT_DIR)/SangBleuEmpire-Bold-WebS.ttf" \
		--font-regular "$(COVERS_FONT_DIR)/SangBleuEmpire-Regular-WebS.ttf"

# EPUBs (needs md/, genetic/ + covers/). The books of the Genetic texts stand next to those of
# the Reading texts: Ms-101.epub, Ms-101-genetic.epub.
epub: epub-reading epub-genetic

epub-reading: covers
	cd tools/ebooks && cargo run --release -- --all

epub-genetic: covers
	cd tools/ebooks && cargo run --release -- --all --input ../../genetic --covers ../../covers/genetic

# PDFs (likewise)
pdf: pdf-reading pdf-genetic

pdf-reading: covers
	cd tools/pdfs && cargo run --release -- --all

pdf-genetic: covers
	cd tools/pdfs && cargo run --release -- --all --input ../../genetic --covers ../../covers/genetic

# Graphics processing (manual, not part of default build)
graphics:
	cd tools/graphics && ./process_graphics.sh

# --- Translation pipeline ---------------------------------------------------

# Sync image overrides, headings and mechanical fixes, then assemble works (no LLM).
fix:
	cd tools/translate && cargo run --release -- translate --auto-fix-only

# Translate changed remarks (uses git history to detect changes, requires Ollama)
translate:
	cd tools/translate && cargo run --release -- translate --context-ratio=0.2 --num-ctx=4096

verify:
	cd tools/translate && cargo run --release -- verify

# Check HTML, links between remarks, image references, work selections and assembly, and translation quality.
# Exact reviewed pairs replace only the Git staleness check. Missing English remarks
# are checked within translated documents. Read-only, no LLM, needs full Git history.
check: check-html check-links check-search
	cd tools/translate && cargo run --release -- check

# --- Misc -------------------------------------------------------------------

# Find textually similar remarks across all manuscripts and typescripts and write them
# to similar/similar.tsv (generated, not committed). Derived from md/ alone, so `content`
# and `viz` regenerate it on every build (a few seconds) and it is never stale.
similar:
	cd tools/similar && cargo run --release


# Check local images, text, formulas, and the placement and links of marginal marks
# in site/public after `make quick`, `make production` or `make staging`.
check-render:
	python3 tools/verify_render.py
	python3 tools/check_marginal_marks.py

# Fail the build on raw HTML in md/ or md-en/ that isn't in tools/html-whitelist.txt, or that
# isn't well-formed enough to be copied into the EPUBs' XHTML. Part of `make check`.
check-html:
	python3 tools/check_html.py

# Fail the build on a link to a remark that doesn't exist, e.g. a reference to another remark
# (`[→ 386](/ts-228/#96.5)`). Part of `make check`.
check-links:
	python3 tools/check_links.py

# Test the search's query language (site/static/js/search-query.js). Part of `make check`.
check-search:
	node --test tools/search_query_test.js

# Fail the build on any invalid EPUB. pandoc copies the raw HTML of the sources into the
# EPUB's XHTML unchecked, so HTML-isms there (unclosed <img>, paragraph-spanning <s>, …)
# yield books that strict readers refuse to open while `make epub` still succeeds. Runs
# the official validator over every generated EPUB in parallel; set EPUBCHECK to how to
# invoke it (e.g. `java -jar path/to/epubcheck.jar`; `brew install epubcheck` locally).
EPUBCHECK ?= epubcheck
check-epub:
	@ls epub/*.epub >/dev/null || { echo "No EPUBs in epub/ (run make epub first)"; exit 1; }
	@ls epub/*.epub | xargs -P "$$(getconf _NPROCESSORS_ONLN)" -I{} \
		sh -c 'out=$$($(EPUBCHECK) --quiet "{}" 2>&1) || { echo "INVALID: {}"; echo "$$out"; exit 1; }'

# Push every remark to Meilisearch (full atomic reindex via index swap). Reads
# MEILI_HOST / MEILI_ADMIN_KEY / MEILI_INDEX_PREFIX from the environment or the git-ignored
# repo-root .env (dotenvy finds it by walking up). Add `--dry-run` to preview without a Meili
# instance, or `-- --verify-public ../../site/public` to cross-check anchors against the site.
index:
	cd tools/search-index && cargo run --release

clean:
	rm -rf site/content site/public
