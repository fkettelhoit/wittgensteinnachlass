# Overrides

## German corrections

The site and books use the corrected text in [md/](../md/).
[de/](de/) holds complete replacement remarks without their headings.
For the filename and source comment, see the [poem in Ms-120](de/Ms-120_144v.3.md).

## English corrections

Edit the source document in `md-en/`. To preserve a complete remark across
retranslations, save its body in `en/` using the same filename convention as `de/`.

## Translated images

Both languages share an image unless it has an `-en.svg` sibling.
For example, `graphics/154,25r-en.svg` replaces `graphics/154,25r.svg` in English.

[images.json](images.json) holds English `alt` text and `style` where needed.
For each translated formula, record the original SVG’s path as `source` and
its SHA-256 hash as `source_sha256` to detect renumbering.

To share an image again, remove its `-en.svg` file and any entry in `images.json`.

Run `make fix` to update English images and works, then `make check`.

## Recording a reviewed translation

If the English still matches a revised German document, record the `document`
filename and both files’ SHA-256 hashes as `german` and `english` in
[reviewed.json](reviewed.json). Changing either file invalidates that review.
