#!/usr/bin/env python3
"""Check the marginal apparatus against the actual German text emitted by Hugo."""
import argparse
from collections import Counter
from pathlib import Path
import re

from marginal_marks import (ROOT, URL, VIEWS, artwork, field, headings, index_marks, load, pattern,
                            placements, reading_signs)
from mark_anchors import document, locate
import mark_reference as reference


def check_page(directory, doc, view, bilingual, marks, expected):
    scope = ('en/' if bilingual else '') + ('genetic/' if view == 'genetic' else '') + doc.lower()
    inserted = {}
    bodies = document(directory, doc.lower(), view, bilingual, inserted)
    offsets = {}
    count = 0
    for m in marks:
        selector = field(m, view)
        if selector == '-':
            continue
        fragment = m['target'].split('#')[1]
        try:
            offset = locate(bodies[fragment], selector, field(m, view, '_text'))
        except (KeyError, ValueError) as error:
            raise ValueError(f'{scope}/#{fragment}, {m["key"]}: {error}') from error
        offsets[fragment, pattern(selector)] = offset
        count += 1
    # Compare complete insertions, including sides, ordering, ink, and links.
    # Comparing visible text alone would miss a displaced or duplicated mark.
    for fragment, entries in expected.items():
        wanted = []
        for expression, html in entries:
            if bilingual:
                html = html.replace('href="/genetic/', 'href="/en/genetic/')
            wanted.append((offsets[fragment, expression], html))
        if sorted(wanted) != sorted(inserted.pop(fragment, [])):
            raise ValueError(f'{scope}/#{fragment}: misplaced or altered marginal marks')
    if inserted:
        raise ValueError(f'{scope}: unexpected marks in {list(inserted)[:3]}')
    return count, bodies.keys()


def check_reference(directory, forms, refs, totals, shown, targets):
    root = directory / URL.strip('/')
    page = (root / 'index.html').read_text(encoding='utf-8')
    for key in [*forms, 'other']:
        if page.count(f'id="{key}"') != 1:
            raise ValueError(f'Missing or repeated marginal mark reference #{key}')
    # Undo the document icons added by Hugo, including in single-document totals.
    page = re.sub(r'<span class="doc-link">(<a href="/(?:ms|ts)-[0-9a-z]+/">[^<]+</a>)'
                  r'<a class="doc-format [^>]+></a></span>', r'\1', page)
    entries = [row for row in reference.page(forms, totals, shown) if row.startswith('<dt ')]
    if entries != re.findall(r'<dt id="[^"]+"[^\n]*?</dd>', page):
        raise ValueError('Stale or misplaced marginal mark reference entry')
    count = 0
    for sign, docs in refs.items():
        path = f'{URL}{sign}/'
        listing = (root / sign / 'index.html').read_text(encoding='utf-8')
        actual = re.findall(r'href="(/(?:genetic/)?(?:ms|ts)-[^"/]+/#[^"]+)"', listing)
        expected = {('/genetic' if kind == 1 else '') + url
                    for links in docs.values() for url, kind in links.items()}
        if len(actual) != len(expected) or set(actual) != expected:
            raise ValueError(f'{path}: wrong or duplicated occurrence links')
        missing = expected - targets
        if missing:
            raise ValueError(f'{path}: unresolved occurrence {min(missing)}')
        count += len(expected)
    return count


def check(directory):
    forms, drawings = artwork()
    grouped = load(drawings)
    refs, totals = index_marks(grouped, drawings, headings(grouped))
    targets = set()
    counts = Counter()
    for doc, marks in grouped.items():
        for view in VIEWS:
            expected = placements(marks, view, forms, drawings)
            for bilingual in (False, True):
                number, ids = check_page(directory, doc, view, bilingual, marks, expected)
                counts[view] += number
                if not bilingual:
                    prefix = '/genetic' if view == 'genetic' else ''
                    targets.update(f'{prefix}/{doc.lower()}/#{fragment}' for fragment in ids)
    shown = set().union(*reading_signs(grouped, drawings).values())
    links = check_reference(directory, forms, refs, totals, shown, targets)
    print(f'Marginal marks: {sum(counts.values()):,} positions across four views, '
          f'{links:,} links under {len(refs)} signs.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', nargs='?', type=Path, default=ROOT / 'site/public')
    check(parser.parse_args().directory)
