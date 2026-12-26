"""The public key and the vector symbols shared with the Reading text."""
import csv
from html import escape
import re

URL = '/marginal-marks/'
ROTATIONS = {'down': 0, 'left': 90, 'right': -90}
# Before a link to a search, in the colour of the text around it.
SEARCH_ICON = ('<svg class="icon-search" viewBox="0 0 16 16" aria-hidden="true">'
               '<circle cx="6.5" cy="6.5" r="4.75" fill="none" stroke="currentColor" stroke-width="1.5"/>'
               '<path d="M10 10l4.5 4.5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/></svg>')


def read_key(path):
    with path.open(encoding='utf-8', newline='') as file:
        entries = {}
        for row in csv.DictReader(file, delimiter='\t'):
            key = row['id']
            if (not re.fullmatch('[a-z]+(?:-[a-z]+)*', key) or key == 'other'
                    or key in entries or None in row or None in row.values()):
                raise ValueError(f'Check {key!r} in {path.name}')
            entries[key] = row
        return entries


def load(directory):
    entries = read_key(directory / 'reference.tsv')
    shapes = read_key(directory / 'reading-symbols.tsv')
    different = entries.keys() ^ shapes.keys()
    if different or not entries:
        raise ValueError(f'Symbols and names disagree: {sorted(different)}')
    for key, entry in entries.items():
        if not entry['shape'].strip():
            raise ValueError(f'Missing text for {key}')
        entry.update(shapes[key])
    return entries


def ink(entry, tip='', bars=''):
    """The same paths at every size. A rotated or multiply barred V keeps its id."""
    path, paint = entry['path'], entry['paint']
    if tip or bars:
        if entry['id'] != 'barred-v' or bars not in ('1', '2', '3') or tip not in ROTATIONS:
            raise ValueError(f'Invalid variant: {entry["id"]} {tip} {bars}')
        stem, bar = path.rsplit(' M', 1)
        if bar != '4 18 H36':
            raise ValueError('Check the bar geometry')
        levels = {'1': [18], '2': [13, 22], '3': [9, 16, 23]}[bars]
        path = stem + ''.join(f' M4 {y} H36' for y in levels)
    if (paint not in ('stroke', 'fill') or (paint == 'fill' and not path.endswith('Z'))
            or not re.fullmatch(r'[MLCHVZAqt 0-9.-]*', path)):
        raise ValueError(f'Invalid artwork for {entry["id"]}')
    fill = ' stroke="none" fill="currentColor"' if paint == 'fill' else ''
    drawing = f'<path d="{path}"{fill}/>' if path else ''
    points = list(map(float, entry['dot'].split()))
    for i in range(0, len(points), 3):
        x, y, radius = points[i:i + 3]
        if not (0 < radius <= x <= 40 - radius and radius <= y <= 40 - radius):
            raise ValueError(f'Invalid point for {entry["id"]}')
        drawing += (f'<circle cx="{x:g}" cy="{y:g}" r="{radius:g}" '
                    'stroke="none" fill="currentColor"/>')
    if not drawing:
        raise ValueError(f'Empty symbol for {entry["id"]}')
    if tip and ROTATIONS[tip]:
        drawing = f'<g transform="rotate({ROTATIONS[tip]} 20 20)">{drawing}</g>'
    return drawing


def svg(entry, tip='', bars=''):
    return ('<svg viewBox="0 0 40 40" width="1.6em" height="1.6em" '
            'style="vertical-align:middle" fill="none" stroke="currentColor" '
            'stroke-width="2.9" aria-hidden="true" focusable="false">'
            f'{ink(entry, tip, bars)}</svg>')


def chart(years, span):
    """A bar for each year of the span, as high as its share of the sign's most frequent year
    (as for the results of a search, site/static/js/search.js)."""
    most = max(years.values())
    bars = ''.join(f'M{3 * i} 16v-{max(2, round(16 * years[year] / most))}h2V16z'
                   for i, year in enumerate(span) if years.get(year))
    width = 3 * len(span) - 1
    label = f'{span[0]} to {span[-1]}, most in {max(years, key=years.get)}'
    return (f'<span class="year-bars" role="img" aria-label="{label}" title="{label}">'
            f'<svg viewBox="0 0 {width} 16" width="{width}" height="16" aria-hidden="true">'
            f'<path class="all" d="M0 15.5H{width}"/><path d="{bars}"/></svg></span>')


def document_counts(row):
    docs = []
    for item in row['documents'].split():
        doc, _, n = item.partition('=')
        if not re.fullmatch(r'(?:Ms|Ts)-[0-9a-z]+', doc) or int(n) < 1:
            raise ValueError(f'Check document count {item}')
        docs.append((doc, int(n)))
    return docs


def summary(row, span):
    """How many remarks and documents and when, then the documents."""
    docs = document_counts(row)
    count = sum(n for _, n in docs)
    remarks = f'{count:,} {"remark" if count == 1 else "remarks"}'
    documents = f'{len(docs)}\u00a0{"document" if len(docs) == 1 else "documents"}'
    first, last = min(row['years']), max(row['years'])
    years = f'{first}' if first == last else f'{first}–{last % 100}'
    total = (f'<div><em><a href="{URL}{row["id"]}/">{remarks}</a> in {documents}, {years}</em>\u2002'
             f'{chart(row["years"], span)}</div>')
    # Follow the cutoff used in the document headers by tools/add_versions.py. The same partial
    # as on the homepage adds the format icons in Hugo.
    shown = docs if len(docs) <= 5 else docs[:4]
    breakdown = [f'<a href="/{doc.lower()}/">{doc}</a>\u00a0({n:,})' for doc, n in shown]
    if len(shown) < len(docs):
        breakdown.append(f'<span style="white-space:nowrap">and {len(docs) - len(shown)} more</span>')
    return total + f'<div>{", ".join(breakdown)}</div>'


def page(entries, totals, shown):
    """The entries, with a search on the Nachlass Map for the signs that Reading shows."""
    if totals.keys() != entries.keys():
        raise ValueError('Check the marginal mark statistics')
    yield r"""---
title: "Marginal Marks"
layout: about
outputs: [HTML]
---

<p>Wittgenstein’s marginal marks are grouped here by form, the most frequent first. A slash in the left margin (/) and its mirror image in the right (\) share one entry. A remark that uses multiple overlapping signs is counted separately under each.</p>

<p id="other" style="scroll-margin-top:2rem">Marks that cannot be clearly identified are shown as tracings based on the facsimile.</p>

<dl class="sigils">"""
    # Rank by the displayed number of distinct remarks, keeping the catalogue
    # order for ties. The order of the artwork and the local index is separate.
    def frequency(key):
        return sum(n for _, n in document_counts(totals[key]))

    years = set().union(*(row['years'] for row in totals.values()))
    span = range(min(years), max(years) + 1)
    # The Reference V, which the Reading text never shows, comes last.
    for key in sorted(entries, key=lambda k: (k in shown, frequency(k)), reverse=True):
        entry = entries[key]
        shape = escape(entry['shape'])
        search = f'<div>{SEARCH_ICON}<em><a href="/map/?q=mark%3A{key}">mark:{key}</a></em></div>' if key in shown else (
            '<div>Used as a reference mark, not shown in the Reading text</div>')
        yield (f'<dt id="{key}" aria-label="{shape}" style="scroll-margin-top:2rem">{svg(entry)}</dt>'
               f'<dd>{summary(totals[key], span)}{search}</dd>')
    yield '</dl>'
