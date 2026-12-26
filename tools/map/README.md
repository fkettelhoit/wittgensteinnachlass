# map

Generates the **Nachlass Map** at `/map/`: every remark of the Nachlass (all `md/Ms-*.md` and `md/Ts-*.md`) as a small block, so that one can see at a glance where in the Nachlass something occurs. Run by `tools/build_site.sh`:

```
python3 map.py ../../md ../../site/content
```

## Output

`site/content/map/`, as a static Hugo page (layout: `site/layouts/partials/map.html`, styles: `site/static/css/map.css`):

- `_index.html`: the map (`/map/`): every remark, nothing highlighted until a search marks its results, and the list of ready-made searches,
- `themes/<key>.html`, `published.html`, `works/<code>.html`: the addresses that some of these searches had as pages of their own (e.g. `/map/themes/math/`, `/map/works/pi/`), which lead to them,
- `data.json`: the orderings, the remarks' heading ids and page references, and the documents' descriptions, for the scripts (`map.js`, and `search.js`, which can show search results as a map),
- `preview.svg`: the beginning of the map of the search for Mathematics (by date), for the home page.

Without JavaScript the map shows every remark: the blocks are in date order, the ordering of the home page's "By date" list, and each block's reference shows in a popover when the pointer rests on it (`data-t`, drawn by CSS). With JavaScript, the search and the line of switchers (`site/layouts/partials/search.html`, put in place of `#map-search` by `map.html`; `site/static/js/search.js`) add the search (marking its results on the map, or as a list), the orderings by name and by format and the bars layout ("As bars": one document per line, as long as its number of remarks); `site/static/js/map.js` links each block to its remark on the document page and puts a ready-made search into the search box.

## Layout

Each remark is a block of 3×3 px (plus a 1 px gap). Blocks fill columns of four, top to bottom, so that each line of the map is as high as a line of the 14 px labels, and the browser wraps the lines like text. Each document is a run of blocks after its number (without Ms-/Ts-); a group's label (a year; with JavaScript also Manuscripts/Typescripts or a format) precedes its first document, divided from it like the document and page columns of the document pages.

## What is highlighted

The results of a search, in two ways. This is done in the browser, for any search (`mark` in `site/static/js/search.js`), and in the same way for the home page's picture (`marked` in `map.py`).

- **Peach** shows how dense the results are around a remark, compared with the densest place of the same search. Every result in the document counts, the less the further away it is (one 8 remarks away about a third). A remark that is no result counts only as far as there are results on both sides of it, so nothing shows around a lone one. If a search has only lone results, all are in full peach. There is no rule for where a stretch of results begins or ends: the peach fades where they thin out. It is a guide for the eye, not a finding: the number 8 is a choice, and the length of a dense stretch makes no difference to its strength.
- **Dark blocks** are the results themselves, ½ + ½ · the share of results among the 5 remarks on either side. The fewer results there are, the darker they are and the wider their peach, to be found among all the remarks: up to 30 results are black on a disc of 9 px, which shrinks gradually to the usual 5 px square at 600 results.

## Ready-made searches

A click puts the query into the search box, where it can be read and changed.

**Themes** (`presets.py`) consist of the words that Wittgenstein's remarks on a subject use, and for Mathematics and Logic also of the remarks with such notation (`has:maths`, `has:logic`).

**Published remarks and works** (`version:published`, `version:PI`, …; the works whose covers the home page shows directly) are the remarks that appear in an edited work, plus their versions: the remarks connected to them through pairs of similar remarks (`similar/similar.tsv`) at or above the site-wide minimum score (`similar/min-score.txt`), i.e. the pairs that the document pages link as versions, and the versions of those. The index has the works of each remark's versions (`tools/search-index/src/versions.rs`).

**Marginal marks** (`mark:slash`, …) are the remarks with the mark in the margin of the Reading text, the most frequent marks first. This includes signs identified within a tracing, and every remark that a mark spans, but not marks that only the Genetic text shows or that have no place beside the text (`reading_signs` in `tools/marginal_marks.py`), so the reference at `/marginal-marks/` counts a few more for some marks. There is no search for a mark that the Reading text never shows.

## Choice of themes

The themes are defined structurally, without using the editors' selections, so that the map can be compared with them. A theme is kept if

1. it is a family of terms, not a single word (that would be better served by a search),
2. its terms occur near each other in the manuscripts (within a few remarks), i.e. it is one investigation,
3. it occupies different stretches of the manuscripts than the other themes (otherwise the two are merged; e.g. sensation, emotion, meaning-experience and pretence form one region, Psychology, whereas aspect-seeing is a region of its own; logic and mathematics are separate regions),
4. it is defined by a subject, not by a register or an editorial collection (e.g. not "Culture & Art"),
5. it has a few hundred remarks or more.

A word is included if its ordinary meaning is clearly about the subject; words with an everyday second meaning (Satz, Regel, weiß, gewiß, Gefühl, …) are left out, and so are words that add hardly any remarks to those found by the others, to keep the queries short. There are also English words for the documents written or dictated in English.
