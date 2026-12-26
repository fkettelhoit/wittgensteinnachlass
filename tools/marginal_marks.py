#!/usr/bin/env python3
"""Build the marginal marks, reference page and lists of occurrences.

Each Hugo page loads just its own list of insertions. The German text of
the two bilingual views uses exactly the same data as the German-only pages.
Hugo inserts marks only in the web edition.
"""
import argparse
from collections import Counter, defaultdict
import csv
from html import escape
import json
import math
from pathlib import Path
import re

from add_versions import parse_remarks
import mark_reference as reference

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / 'marginal-marks'

VIEWS = ('reading', 'genetic')
URL = reference.URL
POSITION = re.compile(r'\d+(?:\+\d+)*(?:,\d+(?:\+\d+)*)*')


def table(name):
    with (DATA / name).open(encoding='utf-8', newline='') as f:
        for i, row in enumerate(csv.DictReader(f, delimiter='\t', quoting=csv.QUOTE_NONE), 2):
            if None in row or None in row.values():
                raise ValueError(f'{name}:{i}: wrong number of columns')
            yield row


def indexed(name):
    result = {}
    for row in table(name):
        key = row.pop('key')
        if not re.fullmatch(r'(?:Ms|Ts)-[0-9a-z]+_[\w.,-]+', key) or key in result:
            raise ValueError(f'{name}: invalid or repeated key {key}')
        result[key] = row
    return result


def field(row, view, suffix=''):
    value = row[view + suffix]
    return row['reading' + suffix] if view == 'genetic' and value == '=' else value


def pattern(selector):
    """Two captures, the HTML immediately before and at the insertion.

    Match the words through emphasis and genetic markup. The independent
    check-render pass reads back the visible text at every actual insertion.
    """
    if selector == 'start':
        return ''
    if selector == 'table':
        return r'()(<table\b)'
    kind, _, phrase = selector.partition(' ')
    if kind in ('image', 'paragraph-image'):
        prefix = '<p>' if kind == 'paragraph-image' else ''
        return rf'({prefix})(<img\b[^>]*?src="[^"]*/{re.escape(phrase)}")'
    # RE2's \s is ASCII-only. Formulae also use nonbreaking spaces.
    space = r'[\s\p{Zs}]+'
    prefix = {'line': space + r'(?:</[a-z]+>)*', 'paragraph': r'<p(?: [^>]*)?>',
              'break': r'<br\s*/?>\s*'}[kind]

    def words(text):
        # Restrict the intervening markup to inline tags within a paragraph.
        tag = r'(?:</?(?:span|em|strong|a|sup|sub|bdi|i|b|u|s)(?: [^>]*)?>)*'
        special = {' ': space, '\ufffc': r'<img [^>]+>'}
        return ''.join(tag + special.get(c, re.escape(escape(c, quote=False))) for c in text)

    before, _, after = phrase.rpartition('¦')
    if before:
        prefix = words(before.rstrip()) + prefix
    return f'({prefix})({words(after)})'


def artwork():
    forms = reference.load(DATA)
    drawings = {key: (key, reference.svg(form)) for key, form in forms.items()}
    for tip in reference.ROTATIONS:
        for bars in ('1', '2', '3'):
            drawings[f'barred-v-{tip}-{bars}'] = (
                'barred-v', reference.svg(forms['barred-v'], tip, bars))
    return forms, drawings


def outline(mark, fragment=False):
    """Keep the original filled contour, including holes and variable stroke width.

    The colour boundary has no effect on the contour. A fragment has a
    separate clip, also in scan coordinates, to isolate the unresolved part.
    """
    _, _, w, h = mark['box']
    w, h = w + 4, h + 4  # the original tracing has two pixels of padding
    ident = 'ink-' + mark['key']
    path = f'<path transform="translate(0 {h}) scale(.1 -.1)" d="{mark["path"]}"'
    red = mark['red']
    if red in ('-', 'all'):
        paint = 'currentColor' if red == '-' else 'var(--red-ink)'
        body = f'{path} fill="{paint}"/>'
    else:
        body = (f'<defs><clipPath id="{ident}">{path}/></clipPath></defs>'
                f'<g clip-path="url(#{ident})">'
                f'<rect width="{w}" height="{h}" fill="currentColor"/>'
                f'<path fill="var(--red-ink)" fill-rule="evenodd" d="{red}"/></g>')
    width = mark['width']
    box = f'0 0 {w} {h}'
    if fragment:
        part = mark['fragment']
        box = part['view_box']
        clip = 'piece-' + mark['key']
        body = (f'<defs><clipPath id="{clip}"><path d="{part["clip"]}"/></clipPath></defs>'
                f'<g clip-path="url(#{clip})">{body}</g>')
        _, _, fw, fh = map(int, box.split())
        width, w, h = width * fw / w, fw, fh
    return (f'<svg aria-hidden="true" focusable="false" viewBox="{box}" '
            f'width="{width:.3f}em" height="{width*h/w:.3f}em">{body}</svg>')


def parts(mark, drawings):
    seen = []
    for token in mark['display'].split():
        positions, value = token.split('=')
        drawing, _, ink = value.partition(':')
        if not POSITION.fullmatch(positions) or ink not in ('', 'red', 'both'):
            raise ValueError(f'{mark["key"]}: invalid unit {token}')
        if drawing in ('fragment', 'detail'):
            frag = mark['fragment']
            if frag['positions'].split() != positions.split(',') or (
                    bool(frag['clip']) != (drawing == 'fragment')):
                raise ValueError(f'{mark["key"]}: check the isolated tracing')
        elif drawing not in drawings and drawing != 'trace':
            raise ValueError(f'{mark["key"]}: no artwork for {drawing}')
        seen.extend(re.split('[+,]', positions))
        yield positions, drawing, ink or 'black'
    for field in ('cancelled', 'outside'):
        for token in mark[field].split():
            seen.extend(token.split('+'))
    if not seen or sorted(map(int, seen)) != list(range(1, len(seen)+1)):
        raise ValueError(f'{mark["key"]}: repeated or missing components')


def load(drawings):
    """Join the tables by mark key. A single remark can have several marks."""
    positions = indexed('positions.tsv')
    outlines = indexed('tracings.tsv')
    pieces = indexed('fragments.tsv')
    grouped = defaultdict(list)
    for m in table('marks.tsv'):
        key = m['key']
        pos = positions.pop(key)
        m['display'] = m.pop('reading')
        m.update(outlines.pop(key))
        m.update(pos)
        doc = key.split('_')[0]
        # A supporting scan can belong to another witness (Ts-214a1/2).
        if (m['side'] not in ('L', 'R') or not m['scan']
                or not re.fullmatch(r'[Mclmz0-9 -]+', m['path'])
                or not re.fullmatch(r'all|-|[MZ0-9. -]+', m['red'])):
            raise ValueError(f'{key}: check the tracing')
        m['box'] = tuple(map(int, m['box'].split(',')))
        m['width'] = float(m['width'])
        if (len(m['box']) != 4 or min(m['box'][2:]) <= 0
                or not math.isfinite(m['width']) or m['width'] <= 0):
            raise ValueError(f'{key}: check the scan rectangle and width')
        if key in pieces:
            frag = m['fragment'] = pieces.pop(key)
            if frag['clip'] and not (re.fullmatch(r'[MLHVZ0-9. -]+', frag['clip'])
                    and re.fullmatch(r'\d+ \d+ \d+ \d+', frag['view_box'])):
                raise ValueError(f'{key}: check the fragment clip')
        m['parts'] = list(parts(m, drawings))
        eligible = m['status'] in ('reviewed', 'checked')
        if (m['status'] not in ('reviewed', 'checked', 'context', 'withheld')
                or eligible != (field(m, 'genetic') != '-')
                or (eligible and not m['target']) or (not eligible and m['reading'] != '-')):
            raise ValueError(f'{key}: inconsistent availability')
        for view in VIEWS:
            if (field(m, view) != '-') != bool(field(m, view, '_text')):
                raise ValueError(f'{key}: check {view} text')
        if any(not target.startswith(f'/{doc.lower()}/#')
               for target in [m['target'], *m['also'].split()] if target):
            raise ValueError(f'{key}: mark assigned to another document')
        grouped[doc].append(m)
    if positions or outlines or pieces:
        raise ValueError('Unmatched marginal mark data')
    return grouped


def link(mark, part, mirror, forms, drawings):
    pos, name, ink = part
    attr = f'data-mark="{mark["key"]}" data-positions="{pos}"'
    if mirror:
        attr += f' data-mirror="{mirror}"'
    kind = name
    href = URL + '#other'
    if name in drawings:
        kind = 'symbol'
        sign, body = drawings[name]
        href = URL + '#' + sign
        label = forms[sign]['shape']
        attr += f' data-ink="{ink}"'
        if ink == 'both':
            # One diagonal reinforced in a second ink (Ms-109, 139[2]).
            gid = 'both-' + mark['key']
            gradient = (f'<defs><linearGradient id="{gid}" x1="0" x2="0" y1="0" y2="1">'
                        '<stop offset=".5" stop-color="var(--red-ink)"/>'
                        '<stop offset=".5" stop-color="currentColor"/></linearGradient></defs>')
            body = body.replace('<path ', f'{gradient}<path stroke="url(#{gid})" ', 1)
        label += ' (' + ('black and red' if ink == 'both' else ink) + ')'
    elif name == 'detail':
        href = '/genetic' + mark['target']
        body = 'detail'
        label = 'See the complete tracing in the Genetic text'
    else:
        body = outline(mark, name == 'fragment')
        label = 'Unidentified part of a marginal mark' if name == 'fragment' else 'Unidentified marginal mark'
    return (f'<a class="mark {kind}" {attr} lang="en" aria-label="{escape(label)}" '
            f'href="{href}">{body}</a>')


def reading_links(group, forms, drawings):
    """Share one ordinary slash only across the same words, scan and ink."""
    items = [(m, part) for m in group for part in m['parts']]
    used = set()
    for i, (m, part) in enumerate(items):
        if i in used:
            continue
        mirror = None
        if m['side'] == 'L' and part[1] == 'slash':
            for j, (other, candidate) in enumerate(items):
                if (j not in used and other['side'] == 'R' and m['scan'] == other['scan']
                        and candidate[1:] == part[1:]):
                    mirror = other['key']
                    used.add(j)
                    break
        yield link(m, part, mirror, forms, drawings)


def placements(marks, view, forms, drawings):
    groups = defaultdict(list)
    for m in marks:
        selector = field(m, view)
        if selector != '-' and (view == 'genetic' or m['parts']):
            groups[m['target'].split('#')[1], selector].append(m)
    result = defaultdict(list)
    for (fragment, selector), group in groups.items():
        group.sort(key=lambda m: (m['side'], m['box'][0], m['box'][1]))
        sides = defaultdict(list)
        if view == 'reading':
            sides['L'].extend(reading_links(group, forms, drawings))
        else:
            for m in group:
                sides[m['side']].append(
                    f'<span class="mark full" data-mark="{m["key"]}" role="img" '
                    'lang="en" aria-label="Marginal mark traced from the facsimile">'
                    f'{outline(m)}</span>')
        rows = ''.join(f'<span class="marks {side}">{"".join(parts)}</span>'
                       for side, parts in sides.items())
        block = ' block-anchor' if selector.split()[0] in ('image', 'paragraph-image', 'table') else ''
        html = f'<span class="mark-anchor{block}">{rows}</span>'
        result[fragment].append([pattern(selector), html])
    return result


def headings(grouped):
    """Use the edition's own labels, sequence and date intervals, including splits."""
    with (ROOT / 'md/dates.tsv').open(encoding='utf-8', newline='') as file:
        dates = {r['siglum']: (int(r['start'][:4]), int(r['end'][:4]))
                 for r in csv.DictReader(file, delimiter='\t') if r['start'] and r['end']}
    result = {}
    for siglum, row in parse_remarks(ROOT / 'md', grouped).items():
        target = f'/{row["doc"].lower()}/#{row["fragment"]}'
        label = siglum.split(',', 1)[1].replace(']et', '] & ')
        result[target] = (row['pos'], label, dates.get(row['date_key']))
    return result


def index_marks(grouped, drawings, labels):
    """Count each remark once per sign. A shared mark is drawn only once.

    Include the positively identified components of an inseparable tracing.
    A sign at an earlier wording links to Genetic when it has no Reading
    position. A reference to a span extends the index, never the placement.
    """
    refs = defaultdict(lambda: defaultdict(dict))
    for doc, marks in grouped.items():
        for m in marks:
            signs = {drawings[d][0] for _, d, _ in m['parts'] if d in drawings}
            signs.update(m['contained'].split())
            targets = set(m['also'].split())
            if m['target']:
                targets.add(m['target'])
            if not targets:
                continue
            for url in targets:
                if url not in labels:
                    raise ValueError(f'{m["key"]}: no such remark {url}')
            for sign in signs:
                links = refs[sign][doc]
                for url in targets:
                    # Prefer an actual placement over a contextual reference.
                    priority = 2
                    if url == m['target'] and field(m, 'genetic') != '-':
                        priority = 0 if field(m, 'reading') != '-' else 1
                    links[url] = min(links.get(url, 2), priority)
    totals = {}
    for sign, docs in refs.items():
        years = Counter()  # a remark dated to several years counts in equal parts
        for links in docs.values():
            for url in links:
                dates = labels[url][2]
                if dates:
                    start, end = dates
                    if not 1800 <= start <= end <= 2000:
                        raise ValueError(f'Check dates for {url}')
                    for year in range(start, end + 1):
                        years[year] += 1 / (end - start + 1)
        ordered = sorted(docs, key=lambda doc: (-len(docs[doc]), doc))
        totals[sign] = dict(id=sign, documents=' '.join(f'{d}={len(docs[d])}' for d in ordered),
                            years=years)
    return refs, totals


def reading_signs(grouped, drawings):
    """{remark: its signs}, as the Reading text shows them, for the search and the map.

    Include signs identified in a tracing, and every remark that a mark spans.
    """
    signs = defaultdict(set)
    for marks in grouped.values():
        for m in marks:
            if field(m, 'reading') == '-':
                continue
            for url in [m['target'], *m['also'].split()]:
                signs[url].update(drawings[d][0] for _, d, _ in m['parts'] if d in drawings)
                signs[url].update(m['contained'].split())
    return {url: sorted(found) for url, found in signs.items() if found}


def occurrence_page(form, docs, labels):
    sign = form['id']
    # Keep the 31 lists out of the site's RSS feed.
    yield '---\ntitle: "Marginal Marks"\nlayout: about\nbuild:\n  list: local\n---\n'
    yield (f'<p><a href="{URL}#{sign}" aria-label="Back to the reference">'
           f'{reference.svg(form)}</a></p>\n')
    if any(2 in links.values() for links in docs.values()):
        yield '<p>References in parentheses point to passages where the mark is not shown separately.</p>\n'
    yield '<dl class="sigils mark-index">'
    for doc, links in docs.items():
        yield f'<dt><a href="/{doc.lower()}/">{doc}</a></dt>'
        items = []
        for url in sorted(links, key=lambda k: labels[k][0]):
            label = escape(labels[url][1])
            href = '/genetic' + url if links[url] == 1 else url
            title = ' title="Genetic text"' if links[url] == 1 else ''
            item = f'<a href="{href}"{title}>{label}</a>'
            items.append(f'({item})' if links[url] == 2 else item)
        yield '<dd>' + ', '.join(items) + '</dd>'
    yield '</dl>'


def write_pages(content, assets):
    forms, drawings = artwork()
    grouped = load(drawings)
    labels = headings(grouped)
    refs, totals = index_marks(grouped, drawings, labels)
    signs = reading_signs(grouped, drawings)
    directory = content / URL.strip('/')
    directory.mkdir(parents=True, exist_ok=True)
    (directory / '_index.md').write_text('\n'.join(reference.page(forms, totals, set().union(*signs.values()))) + '\n', encoding='utf-8')
    for sign, docs in refs.items():
        lines = occurrence_page(forms[sign], docs, labels)
        (directory / f'{sign}.md').write_text('\n'.join(lines) + '\n', encoding='utf-8')
    for view in VIEWS:
        dest = assets / view
        dest.mkdir(parents=True, exist_ok=True)
        for doc, marks in grouped.items():
            data = placements(marks, view, forms, drawings)
            if data:
                path = dest / f'{doc.lower()}.json'
                path.write_text(json.dumps(data, ensure_ascii=False, separators=(',', ':')) + '\n',
                                encoding='utf-8')
    # For `mark:` in a search (tools/search-index).
    (assets / 'signs.json').write_text(json.dumps(signs) + '\n', encoding='utf-8')
    print(f'Marginal marks: {len(grouped)} documents, {len(forms)} signs.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('content', type=Path)
    parser.add_argument('assets', type=Path)
    args = parser.parse_args()
    write_pages(args.content, args.assets)
