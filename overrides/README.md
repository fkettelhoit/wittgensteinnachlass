# Overrides

Edit the source manuscript or typescript. A published work selects whole remarks
and can supply its own series numbers. Changes to a remark carry through to
every work that selects it.

## German corrections

Fix recurring conversion errors in the parser. For a single transcription error,
use `readings.json` in the parser repository. For a formula, drawing or blank,
use `notation-fixer/`. Both leave the surrounding prose to the parser.

Reserve [de/](de/) for a layout that requires reconstructing a whole remark.
Use `<DocName>_<anchor>.md`, with `.N` for `[N]` and `et` between pages.
Begin with a comment giving the source hash and the reason, then write the
Markdown body without its `###` heading. See [the poem in Ms-120](de/Ms-120_144v.3.md).

The FNV-1a hash covers the original `<ab>…</ab>` in UTF-8, including both tags.
For a new reconstruction, start with `0000000000000000` and run
`./run.sh --check-overrides` in the parser repository. Review the source
before entering the reported hash. Rerun the check, then regenerate `md/` with `./run.sh`.

### Formulas

Use `$…$` for inline LaTeX and `$$…$$` for a displayed formula on its own
line. A single `$…$` formula on a line by itself also displays as a block.
The parser renders formulas to SVG and keeps the LaTeX in `alt`.

## English corrections

Edit the corresponding `Ms-` or `Ts-` file in `md-en/`. To keep a translation
through future translation runs, put its Markdown body in `en/<DocName>_<anchor>.md`
using the same naming convention as `de/`. Use the original image paths.

## Translated images

Both languages share images by default. To translate a label or table, add an
English file beside the original in `graphics/` or `math/`. Add an entry to the
array in [images.json](images.json) using paths relative to the repository root.

```json
{"source": "graphics/103,43r.svg", "english": "graphics/103,43r-en.svg"}
```

The mapping applies wherever the original appears. Each source can have one
target. Several sources can share a target. A target cannot itself be a source.
For formulas, use a name like `<hash>-en.svg` so the parser keeps it when
pruning generated SVGs. Optional `alt` and `style` fields replace the corresponding
HTML attributes. Supply plain text or LaTeX for `alt`, with JSON escaping only.

If a formula’s hash changes, update its `source` path. Run `make fix` from the
output repository to apply the mappings and rebuild the English works. Inspect
the diff and run `make check` to catch missing files, mismatched image tags
and images in the wrong order.

## Recording a reviewed translation

If a German correction leaves the English accurate, review both complete files.
Record their SHA-256 hashes in [reviewed.json](reviewed.json), with one entry
per `document` (e.g. `Ms-101.md`). Compute the hashes from the repository root.

```sh
shasum -a 256 md/Ms-101.md md-en/Ms-101.md
```

Use the first digest for `german` and the second for `english`. While both
match, the review satisfies the Git check for stale translations. Any byte
change to either file restores the usual Git comparison. All other checks still run.
