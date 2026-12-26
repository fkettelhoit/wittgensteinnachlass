# Marginal marks

The Genetic text shows tracings in their original margins. The Reading text groups signs on the left, using symbols for identifiable signs and tracings for the rest. In bilingual views the marks accompany the German text.

A single **mark** can contain several **signs**. In Ms-137, 82b[5], the strokes traced together as `Ms-137_82b.5-L01` give three symbols in Reading. The entry `2=question:red 1=c 3=double-slash:red` puts a red question mark above a black C and a red double slash.

## Which table to edit

| File | What it records |
| --- | --- |
| [positions.tsv](positions.tsv) | The remark and the words beside the mark in each view |
| [marks.tsv](marks.tsv) | The page, side, size, components, display order, ink and cancellations |
| [tracings.tsv](tracings.tsv) | The filled outline and any red areas |
| [fragments.tsv](fragments.tsv) | The part of a tracing to retain alongside identified signs |
| [reading-symbols.tsv](reading-symbols.tsv) | The drawing of each symbol |
| [reference.tsv](reference.tsv) | The name and the accessible label of each sign |

The tables use UTF-8, tabs and no quoting. The first four share a mark `key`. Use `target` in `positions.tsv` for the remark URL, since a key can retain an earlier number. The last two tables share a sign `id`.

## Placing a mark

In `positions.tsv`, `reading` and `genetic` locate the mark independently. A dash (`-`) means no placement in that view. In either Genetic field, `=` repeats the corresponding Reading value. A mark beside an omitted alternative can appear in Genetic alone.

| Selector | Where the mark appears |
| --- | --- |
| `start` | At the first paragraph |
| `paragraph …` | At a paragraph beginning with the given words |
| `line …` | Beside the given words within a paragraph, without adding a line break |
| `break …` | Beside the given words after a hard line break |
| `image …` | Beside the graphic with the given filename |
| `paragraph-image …` | Beside that graphic at the start of a paragraph |
| `table` | Beside the only table in the remark |

Use `¦` to separate preceding words from the words at the insertion point when a phrase occurs twice. Each selector must match exactly once. The columns `reading_text` and `genetic_text` record up to 28 characters of normalised text or the image filename, as returned by [`witness`](../tools/mark_anchors.py).

Only marks with status `reviewed` or `checked` appear in the margins. Use `context` for a related passage without a separate insertion point and `withheld` where no reliable placement is possible. The `basis` column records the reason.

## Reading a mark

In `marks.tsv`, the `reading` column lists components in display order. A plus joins strokes of one sign. A comma groups components that share an unresolved outline. Black is the default. Use `:red` for red ink and `:both` for a sign in both inks.

Each component occurs exactly once across `reading`, `cancelled` and `outside`. Reserve `cancelled` for clear cancellations and `outside` for strokes that do not belong to a marginal sign. Genetic keeps the full tracing.

- `trace` keeps an inseparable outline. List identified signs within it in `contained` so they count in the index without being drawn twice.
- `fragment` uses the clip in `fragments.tsv` to show the unresolved part beside the symbols.
- `detail` links to the full tracing in Genetic when the remainder cannot be isolated.

Mirrored slashes in opposite margins share one symbol only when they mark the same words on the same page in the same ink.

## Tracing a mark

In `marks.tsv`, `scan` identifies the facsimile page, `side` is `L` or `R`, and `box` gives `x,y,width,height` in scan pixels. The `width` column sets the display width in em for Genetic.

In `tracings.tsv`, `path` preserves the varying width of the strokes as a filled outline. Coordinates run from the lower left in tenths of a pixel, with two pixels of padding on each side. The `red` field holds `-` for black, `all` for red, or a red area clipped to the outline. Its coordinates run from the upper left in pixels. Ink boundaries at crossings are approximate.

## Reference and checks

[The build script](../tools/marginal_marks.py) generates `/marginal-marks/` and the lists of occurrences. Each remark counts once under each identified sign. For a mark spanning several remarks, list the additional URLs in `also`. The mark appears once. The bars show the years from [dates.tsv](../md/dates.tsv), relative to the most frequent year of each sign. An entry links to its search on the Nachlass Map (`mark:slash`), which finds only the remarks where Reading shows the sign, so its number can be lower. The Reference V, which Reading never shows, comes last and has no search.

Occurrence links lead to Reading when possible and otherwise to Genetic. Parentheses identify passages where the edition shows no separate mark.

Build and check the site from the repository root.

```sh
make quick
make check-render
```

To check only the marks, run `python3 tools/check_marginal_marks.py` after a build. An optional path selects another Hugo output directory. The check verifies the wording, placement and signs in all four views, the reference and the occurrence links.

If a match fails, compare the passage with the facsimile before changing the selector or text sample.
