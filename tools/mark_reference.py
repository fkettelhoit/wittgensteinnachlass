"""The public key and the vector symbols shared with the Reading text."""
import csv
from html import escape
import re

URL = '/marginal-marks/'
ROTATIONS = {'down': 0, 'left': 90, 'right': -90}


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
        raise ValueError(f'Symbols and descriptions disagree: {sorted(different)}')
    for key, entry in entries.items():
        if not entry['shape'].strip() or not entry['description'].strip():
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


def periods(years):
    """Keep gaps and shorten the second year as in the document list."""
    groups = []
    for year in sorted(set(map(int, years.split()))):
        if groups and groups[-1][-1] + 1 == year:
            groups[-1].append(year)
        else:
            groups.append([year])
    ranges = []
    for group in groups:
        start, end = group[0], group[-1]
        if start == end:
            ranges.append(str(start))
        else:
            last = str(end)[-2:] if start // 100 == end // 100 else str(end)
            ranges.append(f'<bdi style="white-space:nowrap">{start}–{last}</bdi>')
    return ', '.join(ranges)


def document_counts(row):
    docs = []
    for item in row['documents'].split():
        doc, _, n = item.partition('=')
        if not re.fullmatch(r'(?:Ms|Ts)-[0-9a-z]+', doc) or int(n) < 1:
            raise ValueError(f'Check document count {item}')
        docs.append((doc, int(n)))
    return docs


def summary(row):
    docs = document_counts(row)
    count = sum(n for _, n in docs)
    noun = 'remark' if count == 1 else 'remarks'
    dates = periods(row['years'])
    if int(row['undated']):
        dates += (', ' if dates else '') + f"{int(row['undated'])}\u00a0undated"

    def link(doc):
        # The same partial as on the homepage adds the format icon in Hugo.
        return f'<a href="/{doc.lower()}/">{doc}</a>'

    # Keep short date lists together on narrow screens. Longer ones can
    # still wrap at a comma. A lone document uses the same roman link.
    when = f'<span style="display:inline-block;vertical-align:top">({dates})</span>'
    remarks = f'<a href="{URL}{row["id"]}/">{count:,} {noun}</a>'
    if len(docs) == 1:
        return f'<div><em>{remarks}</em> in {link(docs[0][0])} {when}</div>'
    total = f'<div><em>{remarks} in {len(docs)}\u00a0documents</em> {when}</div>'
    # Follow the cutoff used in the document headers by tools/add_versions.py.
    shown = docs if len(docs) <= 5 else docs[:4]
    breakdown = [f'{link(doc)}\u00a0({n:,})' for doc, n in shown]
    if len(shown) < len(docs):
        breakdown.append(f'<span style="white-space:nowrap">and {len(docs) - len(shown)} more</span>')
    return total + f'<div>{", ".join(breakdown)}</div>'


def page(entries, totals):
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

    for key in sorted(entries, key=frequency, reverse=True):
        entry = entries[key]
        shape = escape(entry['shape'])
        description = re.sub(r'\b(Ms|Ts)-(?=\d)', r'\1‑', escape(entry['description']))
        yield (f'<dt id="{key}" aria-label="{shape}" style="scroll-margin-top:2rem">{svg(entry)}</dt>'
               f'<dd>{summary(totals[key])}<div>{description}</div></dd>')
    yield '</dl>'
