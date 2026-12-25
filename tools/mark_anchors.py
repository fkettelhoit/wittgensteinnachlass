"""Verify a marginal mark's position against the German column of built pages.

A selector refers to the first paragraph, a paragraph opening, words inside
a paragraph, an existing break, or a displayed image or table. Text selectors
use the visible text, without depending on the spans for emphasis, doubt and
alternatives. A vertical broken bar separates optional left context from the
words at the anchor. No approximate matching or first-hit fallback.
"""
from html import unescape
from pathlib import Path
import re


PARA = re.compile(r'<p(?: [^>]*)?>(.*?)</p>', re.S)
TOKEN = re.compile(r'<[^>]*>|&(?:#x[0-9A-Fa-f]+|#[0-9]+|[a-zA-Z0-9]+);|\s+|[^<&\s]+|.', re.S)
IMAGE = re.compile(r'<img\b[^>]*?\bsrc="([^"]+)"[^>]*>')
MARK = re.compile(
    r'<span class="mark-anchor(?: block-anchor)?">'
    r'(?:<span class="marks [LR]">'
    r'(?:<(?:span|a) class="mark [^>]+>(?:<svg [^\n]*?</svg>|detail)</(?:span|a)>)+'
    r'</span>)+</span>')


def column(section):
    """Take the same original column in all four renderings."""
    opening = re.search(r'<div(?: title="[^"]*")?>', section)
    if not opening:
        raise ValueError('Missing remark body')
    body = section[opening.end():].split('<div class="en"', 1)[0].strip()
    if body.startswith('<div class="de"'):
        body = body.split('>', 1)[1]
    return re.sub(r'(?:\s*</div>)+\s*$', '', body).strip()


def document(directory, slug, view, bilingual=False, inserted=None):
    """Return the unmarked German column. Optionally record actual insertions.

    Measure offsets in the unmarked text so that one insertion cannot
    displace the next. Never count the link text as a word.
    """
    folder = Path(directory) / ('en' if bilingual else '') / ('genetic' if view == 'genetic' else '')
    if not re.fullmatch(r'(?:ms|ts)-[a-z0-9-]+', slug):
        raise ValueError(f'Bad document slug {slug!r}')
    page = (folder / slug / 'index.html').read_text(encoding='utf-8')
    remarks = {}
    count = 0
    for part in page.split('<section>')[1:]:
        head = re.match(r'<h3 id="([^"]+)"', part)
        if not head:
            continue
        key = head[1]
        if key in remarks:
            raise ValueError(f'Duplicate remark {slug}/#{key}')
        body = column(part.split('</section>', 1)[0])
        if 'class="mark-anchor' in body:
            chunks = []
            last = removed = 0
            for match in MARK.finditer(body):
                if inserted is not None:
                    inserted.setdefault(key, []).append((match.start() - removed, match[0]))
                chunks.append(body[last:match.start()])
                last = match.end()
                removed += len(match[0])
                count += 1
            body = ''.join(chunks) + body[last:]
        remarks[key] = body
    if page.count('class="mark-anchor') != count:
        raise ValueError(f'{folder / slug}: malformed mark or mark outside the German text')
    return remarks


def visible(markup):
    """Return normalised text and source offsets of the word starts.

    Keep the opening emphasis or doubt span with the word it belongs to.
    Treat images as atomic, and a hard break as a separate boundary.
    """
    starts = {0: 0}
    parts = []
    pos = 0
    space = False
    for m in TOKEN.finditer(markup):
        token = m[0]
        if token.startswith('<'):
            if token.startswith('<br'):
                token = '\n'
            elif token.startswith('<img'):
                token = '\ufffc'
            elif token.startswith('</') and space:
                starts[pos] = m.end()
                continue
            else:
                continue
        else:
            token = unescape(token)
            if token.isspace():
                if not pos or space:
                    starts[pos] = m.end()
                    continue
                token = ' '
        parts.append(token)
        pos += len(token)
        space = token in (' ', '\n')
        if space:
            starts[pos] = m.end()
    return ''.join(parts), starts


def matches(body, selector):
    kind, _, phrase = selector.partition(' ')
    if selector == 'start':
        first = PARA.search(body)
        if first:
            yield first.start(1)
    elif selector == 'table':
        for table in re.finditer(r'<table\b', body):
            yield table.start()
    elif kind in ('image', 'paragraph-image') and phrase:
        for img in IMAGE.finditer(body):
            if (unescape(img[1]).split('/')[-1] == phrase
                    and (kind == 'image' or body[:img.start()].endswith('<p>'))):
                yield img.start()
    elif kind in ('paragraph', 'line', 'break') and phrase:
        before, _, after = phrase.rpartition('¦')
        if not after:
            raise ValueError(f'No text after {selector!r}')
        for para in PARA.finditer(body):
            text, starts = visible(para[1])
            for index, offset in starts.items():
                if not text.startswith(after, index) or not text[:index].endswith(before):
                    continue
                if kind == 'paragraph' and index == 0:
                    yield para.start(1)
                elif kind == 'break' and index and text[index-1] == '\n':
                    yield para.start(1) + offset
                elif kind == 'line' and index and text[index-1] == ' ':
                    yield para.start(1) + offset
    else:
        raise ValueError(f'Bad text selector {selector!r}')


def resolve(body, selector):
    hits = list(matches(body, selector))
    if len(hits) != 1:
        raise ValueError(f'{len(hits)} matches for {selector!r}')
    pos = hits[0]
    if body.rfind('<a ', 0, pos) > body.rfind('</a>', 0, pos):
        raise ValueError(f'Inside a link at {selector!r}')
    return pos


def witness(body, selector):
    """Keep enough of the actual text to detect a silently displaced opening.

    Styling may change. The start of a different sentence, a replacement
    formula or a newly prefixed number should trigger another look.
    """
    offset = resolve(body, selector)
    sample = body[offset:]
    first = IMAGE.match(sample)
    if first:
        return 'image ' + unescape(first[1]).split('/')[-1]
    sample = re.sub(r'</(?:p|td|th)>', ' ', sample)
    snippet = ' '.join(visible(sample)[0].split())[:28].strip()
    if not snippet:
        raise ValueError(f'Empty text at {selector!r}')
    return snippet


def locate(body, selector, expected):
    """Resolve a saved position only when its text still agrees."""
    actual = witness(body, selector)
    if actual != expected:
        raise ValueError(f'{selector!r} now opens with {actual!r}, expected {expected!r}')
    return resolve(body, selector)
