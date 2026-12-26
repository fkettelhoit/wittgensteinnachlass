#!/usr/bin/env python3
"""Nachlass Map: every remark of the Nachlass as a small block, as a static Hugo page.

Usage: map.py <md dir> <content dir>

Writes <content dir>/map/: the map (_index.html), on which a search marks its results, with
links to ready-made searches (themes, published remarks, marginal marks; see presets.py);
data.json for the scripts (site/static/js/search.js: the search, orderings by name and format,
the bars layout; site/static/js/map.js: links on the blocks, the ready-made searches);
preview.svg for the home page; and at the addresses that the ready-made searches had as pages
of their own, pages that lead to them. Without JavaScript the map shows all remarks in date
order, with their reference as a popover (data-t, shown by CSS). See README.md.
"""

import html
import json
import math
import os
import re
import sys
from collections import Counter, defaultdict
from urllib.parse import quote

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))
import marginal_marks  # noqa: E402
import mark_reference  # noqa: E402
import search_words  # noqa: E402
from add_versions import parse_remarks  # noqa: E402
from presets import PRESETS  # noqa: E402

ROWS = 4  # blocks per column, i.e. per line of the map
# The home page's preview: the first preset's map, by date, up to the line after this document.
PREVIEW_END = "Ts-211"
# As in site/static/js/search.js.
NEAR = 5  # the remarks on either side whose hits make a hit darker
FADE = math.exp(-1 / 8)  # how much less a hit counts for the peach, for each remark further away

# --- Remarks -----------------------------------------------------------------------------

TAG = re.compile(r"<[^>]+>")


def read_remarks(md_dir):
    """[document] and {document: [remark]} in document order, a remark being a dict with
    siglum, fragment (heading id on the document page) and body (its Markdown)."""
    names = sorted(f[:-3] for f in os.listdir(md_dir) if re.match(r"^(Ms|Ts)-.*\.md$", f))
    sigla = parse_remarks(md_dir, names)
    by_doc = defaultdict(list)
    for siglum, r in sorted(sigla.items(), key=lambda e: e[1]["pos"]):
        by_doc[r["doc"]].append({"siglum": siglum, "fragment": r["fragment"]})
    for name in names:
        bodies = []
        with open(os.path.join(md_dir, name + ".md"), encoding="utf-8") as f:
            for line in f:
                if line.startswith("### "):
                    bodies.append("")
                elif bodies:
                    bodies[-1] += line
        assert len(bodies) == len(by_doc[name]), name
        for r, body in zip(by_doc[name], bodies):
            r["body"] = body
    return names, by_doc


def page_ref(siglum):
    """`Ms-115,118[2]et119[1]` → `Ms-115,118[2]` (the first page reference)."""
    return siglum.split("et")[0]


# --- The home page: major works, orderings, document descriptions -----------------------

def read_index(md_dir):
    idx = open(os.path.join(md_dir, "index.md"), encoding="utf-8").read()
    # Major works: the covers shown directly (not the collapsed "shorter works").
    shown = idx.split('<details class="shorter-works">')[0]
    works = [(code.upper(), html.unescape(title)) for code, title in re.findall(
        r'<a class="cover" href="/w-([a-z0-9]+)/"><img [^>]*data-alt-en="([^"]*)"', shown)]

    def ordering(cls):
        start = idx.index(f'class="index doc-list {cls}"')
        end = idx.find('class="index doc-list', start + 10)
        groups = []
        for line in idx[start:end if end > 0 else len(idx)].splitlines():
            h = re.match(r"## ([^{]+?)\s*(\{.*\})?$", line)
            if h:
                groups.append([h.group(1).strip(), []])
            d = re.match(r"### \[([^\]]+)\]", line)
            if d and groups:
                groups[-1][1].append(d.group(1))
        return groups

    orders = {k: ordering("by-" + k) for k in ("date", "name", "format")}
    info = {}
    for d, rest in re.findall(r'^### \[([^\]]+)\]\([^)]*\)(?: <a class="doc-format[^>]*></a>)? <span class="doc-info">(.*)</span>',
                              idx, re.M):
        info.setdefault(d, html.unescape(TAG.sub("", rest)).strip())
    return works, orders, info


# --- The preview's search ----------------------------------------------------------------

def find(query, md_dir):
    """A test whether a remark is a result of `query`, for the home page's preview (the search
    itself is site/static/js/search-query.js and the index). Knows only what the presets for
    Mathematics and Logic use of the search's language: has:, words with "*", "-" and "|"."""
    with open(os.path.join(md_dir, "notation.tsv"), encoding="utf-8") as f:
        kinds = dict(line.rstrip("\n").split("\t") for line in f)

    def term(t):
        if t.startswith("has:"):
            kind = t[len("has:"):]
            # As in tools/search-index/src/notation.rs.
            return lambda r, words: (kind in r["kinds"].split(",") if r["kinds"]
                                     else kind == "maths" and 'class="math' in r["body"])
        assert re.fullmatch(r"[\w*]+", t), f"the preview can't search for {t}"
        rx = re.compile(".*".join(map(re.escape, search_words.fold(t).split("*"))))
        return lambda r, words: any(rx.fullmatch(w) for w in words)

    alternatives = [[(t.startswith("-"), term(t.lstrip("-"))) for t in a.split()] for a in query.split("|")]

    def found(r):
        r["kinds"] = kinds.get(re.sub(r"\]\.\d+$", "]", r["siglum"]), "")
        words = search_words.words(r["body"])
        return any(all(test(r, words) != excluded for excluded, test in a) for a in alternatives)
    return found


def density(hits):
    """How dense the hits are around each of a document's remarks (js/search.js, density)."""
    before, after = [0.0] * len(hits), [0.0] * len(hits)
    for i in range(1, len(hits)):
        before[i] = (before[i - 1] + hits[i - 1]) * FADE
    for i in range(len(hits) - 2, -1, -1):
        after[i] = (after[i + 1] + hits[i + 1]) * FADE
    return [1 + b + a if hit else 2 * min(b, a) for hit, b, a in zip(hits, before, after)]


def marked(docs):
    """{document: [(shade, peach)]} for {document: [whether a remark is a hit]}, both 0 to 10,
    as js/search.js marks a search's map (see mark there); only hits have a shade."""
    dense = {doc: density(hits) for doc, hits in docs.items()}
    most = max(map(max, dense.values()))

    def tenths(v):
        return int(10 * v + 0.5)

    def mark(hits, i, v):
        peach = tenths(v / most)
        if not hits[i]:
            return 0, peach
        around = hits[max(0, i - NEAR):i] + hits[i + 1:i + 1 + NEAR]
        return tenths(0.5 + (0.5 * sum(around) / len(around) if around else 0)), max(1, peach)
    return {doc: [mark(hits, i, v) for i, v in enumerate(dense[doc])] for doc, hits in docs.items()}


# --- HTML --------------------------------------------------------------------------------

def short_name(doc):
    return re.sub(r"^(Ms|Ts)-", "", doc)


def render_map(by_doc, order, info):
    """The blocks, in the given ordering: a run per document (its sigil, then columns of
    ROWS blocks), a group's label before its first document."""
    out = []
    for label, docs in order:
        for k, doc in enumerate(docs):
            if doc not in by_doc:
                continue
            group = f'<b class="g">{html.escape(label)}</b>' if k == 0 else ""
            title = html.escape(f"{doc} {info.get(doc, '')}".strip(), quote=True)
            cells = [f'<i data-t="{html.escape(page_ref(r["siglum"]), quote=True)}"></i>' for r in by_doc[doc]]
            cols = "".join("<span class=c>" + "".join(cells[j:j + ROWS]) + "</span>"
                           for j in range(0, len(cells), ROWS))
            out.append(f'<span class="d" data-doc="{doc}">{group}<a class="l" href="/{doc.lower()}/" '
                       f'data-t="{title}">{short_name(doc)}</a>{cols}</span>')
    return " ".join(out)


# --- Ready-made searches -----------------------------------------------------------------

def mark_presets():
    """[(label, query, description)] of the marginal marks that the Reading text shows, the
    most frequent first (equally frequent ones as in reference.tsv); the label is the mark
    itself, over a space (map.css)."""
    forms, drawings = marginal_marks.artwork()
    signs = marginal_marks.reading_signs(marginal_marks.load(drawings), drawings)
    count = Counter(sign for found in signs.values() for sign in found)
    def symbol(form):
        return ('<svg class="icon-mark" viewBox="0 0 40 40" fill="none" stroke="currentColor" '
                f'stroke-width="2.9" aria-hidden="true">{mark_reference.ink(form)}</svg>&emsp;&NoBreak;')
    return [(symbol(forms[sign]), f"mark:{sign}", forms[sign]["shape"])
            for sign in sorted((s for s in forms if count[s]), key=count.get, reverse=True)]


def search_url(query):
    return f"/map/?q={quote(query, safe='')}"


def nav(works, marks):
    """The searches as one list: one's own | the themes | the published remarks | the major
    works | the marginal marks. js/map.js puts the query of a ready-made
    one (data-preset) into the search box."""
    def link(label, query, title=""):
        about = f' title="{html.escape(title)}"' if title else ""
        name = f' aria-label="{html.escape(title)}"' if label.startswith("<svg") else ""
        return (f'<a class="switch" href="{search_url(query)}"{about}{name} '
                f'data-preset="{html.escape(query)}">{label}</a>')
    links = ([f'<a class="switch" href="/map/" aria-current="page">{mark_reference.SEARCH_ICON}Search</a>']
             + [link(html.escape(label), query) for _, label, query in PRESETS]
             + [link("All published remarks", "version:published")]
             + [link(code, f"version:{code}", title) for code, title in works]
             + [link(*mark) for mark in marks])
    # The bar stays with the item before it (no-break space), so a line never starts with one.
    return '<p class="view-switcher map-views">' + "\u00a0| ".join(links) + "</p>"


# Colours of map.css (light mode): blocks from CELL (0) to HIT (1), a hit's frame.
CELL, HIT, PEACH, PAPER = (0xe3, 0xe3, 0xe3), (0x22, 0x22, 0x22), (0xfb, 0xcb, 0xa4), (0xff, 0xff, 0xff)


def mix(a, b, t):
    return "#" + "".join(f"{round(x + (y - x) * t):02x}" for x, y in zip(a, b))


def layout_preview(order, by_doc, marks, last, width):
    """The page's layout (map.css: columns of ROWS blocks of 3×3px in 16px lines, 14px
    labels, a group's label divided from its first document) up to one line after the
    document `last`. Label widths are estimated: Palatino's figures are about half an em
    wide. Returns the full columns, side by side, the blocks to draw, the labels, the
    dividers, and the height."""
    line, size = 16, 4
    char, bold_char, pad, space = 7.0, 7.6, 3, 4
    columns, texts, dividers = [], [], []
    cells = defaultdict(list)  # (shade, peach) → [(x, y)]; (0, 0): blocks of a partial column
    x = y = 0
    end = None
    for group, docs in order:
        for k, doc in enumerate(d for d in docs if d in by_doc):
            if end is not None and y > end:
                return columns, cells, texts, dividers, end + line
            sigil = short_name(doc)
            sigil_w = len(sigil) * char
            group_w = len(group) * bold_char if k == 0 else 0
            if x > 0:
                x += space
            if x + (group_w + pad + 1 if k == 0 else 0) + sigil_w + 2 * pad + size > width:
                x, y = 0, y + line
            if k == 0:
                texts.append((x, y, group, group_w, True))
                x += group_w + pad
                dividers.append((x, y))
                x += 1
            texts.append((x + pad, y, sigil, sigil_w, False))
            x = -(-(x + sigil_w + 2 * pad) // size) * size  # snap the blocks to the grid
            n = len(by_doc[doc])
            for j in range(0, n, ROWS):
                if x + size > width:
                    x, y = 0, y + line
                m = min(ROWS, n - j)
                if m == ROWS:
                    if columns and columns[-1][1] == y and columns[-1][0] + columns[-1][2] == x:
                        columns[-1][2] += size
                    else:
                        columns.append([x, y, size])
                for r in range(m):
                    if any(marks[doc][j + r]) or m < ROWS:
                        cells[marks[doc][j + r]].append((x, y + r * size))
                x += size
            if doc == last:
                end = y + line
    return columns, cells, texts, dividers, y + line


def preview_svg(order, by_doc, marks, last, aspect=1.39):
    """The beginning of a search's map as a picture for the home page: up to one line after
    the document `last`, at the width that gives the picture the aspect of the home page's
    preview (two cells of the cover grid wide, a cover high). Labels are set with textLength,
    so that they never run into the blocks whatever font renders them; full columns of blocks
    are a pattern, so that only the marked blocks are drawn one by one. `marks`: the shade
    and the peach of each document's remarks (see `marked`)."""
    width = min(range(560, 1201, 8),
                key=lambda w: abs(w / layout_preview(order, by_doc, marks, last, w)[4] - aspect))
    columns, cells, texts, dividers, height = layout_preview(order, by_doc, marks, last, width)
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">',
           f'<defs><pattern id="b" width="4" height="4" patternUnits="userSpaceOnUse"><rect width="3" height="3" fill="{mix(CELL, CELL, 0)}"/></pattern></defs>',
           '<rect width="100%" height="100%" fill="#fff"/>']
    # The peach behind all the blocks (as in map.css).
    for peach in sorted({peach for _, peach in cells if peach}):
        d = "".join(f"M{px - 1} {py - 1}h5v5h-5z" for (_, p), places in cells.items() if p == peach
                    for px, py in places if py < height)
        out.append(f'<path fill="{mix(PAPER, PEACH, peach / 10)}" d="{d}"/>')
    out += [f'<rect x="{rx}" y="{ry}" width="{rw}" height="16" fill="url(#b)"/>' for rx, ry, rw in columns]
    blocks = defaultdict(str)
    for (shade, peach), places in sorted(cells.items()):
        colour = mix(CELL, HIT, shade / 10) if shade else mix(CELL, PEACH, peach / 10)
        blocks[colour] += "".join(f"M{px} {py}h3v3h-3z" for px, py in places)
    out += [f'<path fill="{colour}" d="{d}"/>' for colour, d in blocks.items()]
    out += [f'<rect x="{dx:.1f}" y="{dy}" width="1" height="15" fill="#777"/>' for dx, dy in dividers]
    font = "'TeX Gyre Pagella','Palatino Linotype',Palatino,'Book Antiqua',serif"
    out.append(f'<g font-family="{font}" font-size="14" fill="#999">')
    for tx, ty, text, tw, bold in texts:
        attrs = ' font-weight="bold"' if bold else ""
        out.append(f'<text x="{tx:.1f}" y="{ty + 12}" textLength="{tw:.1f}" lengthAdjust="spacingAndGlyphs"{attrs}>'
                   f"{html.escape(text)}</text>")
    out.append("</g>")
    return "\n".join(out + ["</svg>"]) + "\n"


def main():
    md_dir, content_dir = sys.argv[1:3]
    out_dir = os.path.join(content_dir, "map")
    names, by_doc = read_remarks(md_dir)
    works, orders, info = read_index(md_dir)
    signs = mark_presets()
    total = sum(map(len, by_doc.values()))

    def write(path, text):
        path = os.path.join(out_dir, path)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)

    # Every remark, nothing highlighted until a search marks its results (js/search.js). The
    # search and the switchers (site/layouts/partials/search.html) go in place of #map-search.
    write("_index.html", f"""---
title: "Nachlass Map"
remarks: {total}
documents: {len(names)}
---
{nav(works, signs)}
<div id="map-search"></div>
<div class="map">{render_map(by_doc, orders["date"], info)}</div>
""")

    # The addresses that ready-made searches had as pages of their own.
    moved = ([(f"themes/{key}", label, query) for key, label, query in PRESETS]
             + [("published", "All published remarks", "version:published")]
             + [(f"works/{code.lower()}", code, f"version:{code}") for code, _ in works])
    for path, label, query in moved:
        write(path + ".html", f"""---
title: "Nachlass Map: {label}"
layout: redirect
to: "{search_url(query)}"
build:
  list: never
---
""")

    # The home page's preview.
    found = find(PRESETS[0][2], md_dir)
    marks = marked({doc: [found(r) for r in by_doc[doc]] for doc in by_doc})
    write("preview.svg", preview_svg(orders["date"], by_doc, marks, PREVIEW_END))

    # Data for the scripts (js/map.js, and js/search.js, which shows search results
    # as a map): the orderings, the blocks' heading ids and page references (without the
    # document's name), and the documents' descriptions.
    data = {"orders": orders,
            "anchors": {d: [r["fragment"] or "" for r in by_doc[d]] for d in names},
            "refs": {d: [page_ref(r["siglum"]).split(",", 1)[-1] for r in by_doc[d]] for d in names},
            "info": {d: f"{d} {info.get(d, '')}".strip() for d in names}}
    write("data.json", json.dumps(data, ensure_ascii=False, separators=(",", ":")))
    print(f"Nachlass Map: {total} remarks, {len(PRESETS) + 1 + len(works) + len(signs)} ready-made searches.")


if __name__ == "__main__":
    main()
