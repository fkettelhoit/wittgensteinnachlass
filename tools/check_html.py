"""Build gate: the raw HTML in md/ and md-en/ must be whitelisted and well-formed.

Checks every raw HTML tag against tools/html-whitelist.txt (tag, exact class set, allowed
attributes, optionally restricted to certain files), and that the HTML is well-formed enough
to be copied as-is into the XHTML of the EPUBs:

- attribute values are double-quoted and contain no raw `<` (not allowed in XML),
- `<img>` / `<br>` are the only void tags and are never closed with `</img>` / `</br>`,
- inline tags open and close within one Markdown paragraph (block-level tags, whose content
  spans paragraphs, within the file),
- attribute values use no named entities but the five XML ones (`&nbsp;` etc. don't exist
  in XHTML; in text, pandoc and Hugo decode entities, so they are harmless there).

epubcheck validates the finished EPUBs as well, but only after the whole build, only for
md/ (there are no English EPUBs), and with errors that point into the EPUB rather than the
source. This runs in a second, before anything is built, and names the source line.

Usage: python3 tools/check_html.py [md md-en]
"""
import glob
import os
import re
import sys
from html.parser import HTMLParser

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
WHITELIST = os.path.join(ROOT, 'tools', 'html-whitelist.txt')

VOID = {'img', 'br'}
# Tags whose content is Markdown spanning several paragraphs (CommonMark HTML blocks).
BLOCK = {'details', 'div', 'section', 'table', 'tr', 'th', 'td'}
XML_ENTITIES = {'amp', 'lt', 'gt', 'quot', 'apos'}

ENTITY_RE = re.compile(r'&([A-Za-z][A-Za-z0-9]*);')
TAG_SYNTAX_RE = re.compile(r'<[a-z][a-z0-9]*(?:\s+[a-z][a-z0-9-]*="[^"<]*")*\s*/?>$')
PARAGRAPH_RE = re.compile(r'\n[ \t]*\n')


def load_whitelist(path):
    """[(file names or None for all files, tag, frozenset(classes), set(attributes))]."""
    entries, files = [], None
    with open(path, encoding='utf-8') as f:
        for line in f:
            line = line.split('#', 1)[0].strip()
            if not line:
                continue
            if line.startswith('['):
                files = {name.strip() for name in line.strip('[]').split(',')}
                continue
            spec, *attrs = line.split()
            tag, *classes = spec.split('.')
            entries.append((files, tag, frozenset(classes), set(attrs)))
    return entries


def allowed(entries, filename, tag, classes, attrs):
    for files, e_tag, e_classes, e_attrs in entries:
        if (files is None or filename in files) and e_tag == tag and e_classes == classes \
                and attrs <= e_attrs:
            return True
    return False


def describe(tag, classes, attrs):
    cls = f' class="{" ".join(sorted(classes))}"' if classes else ''
    return f'<{tag}{cls}{"".join(f" {a}=…" for a in sorted(attrs))}>'


class Checker(HTMLParser):
    def __init__(self, path, entries):
        super().__init__(convert_charrefs=False)
        self.path, self.filename, self.entries = path, os.path.basename(path), entries
        self.errors = []
        self.line_offset = 0
        self.inline = []  # open inline tags in the current paragraph: (tag, line)
        self.block = []   # open block tags in the file: (tag, line)

    def error(self, line, message):
        self.errors.append(f'{self.path}:{line}: {message}')

    def line(self):
        return self.line_offset + self.getpos()[0]

    def paragraph(self, text, first_line):
        self.line_offset = first_line - 1
        self.feed(text)
        self.close()
        self.reset()
        for tag, line in self.inline:
            self.error(line, f'<{tag}> is not closed in its paragraph')
        self.inline = []

    def finish(self):
        for tag, line in self.block:
            self.error(line, f'<{tag}> is never closed')

    def handle_starttag(self, tag, attrs):
        self.start(tag, attrs, self_closing=False)

    def handle_startendtag(self, tag, attrs):
        self.start(tag, attrs, self_closing=True)

    def start(self, tag, attrs, self_closing):
        line = self.line()
        raw = self.get_starttag_text()
        if not TAG_SYNTAX_RE.match(raw):
            self.error(line, f'{raw[:80]}: attributes must be name="value" (double quotes, '
                             f'no raw "<" in the value)')
        for name in ENTITY_RE.findall(raw):
            if name not in XML_ENTITIES:
                self.error(line, f'&{name}; in an attribute is not an XML entity (write the '
                                 f'character itself)')
        names = {name for name, _ in attrs}
        if tag == 'img' and not (dict(attrs).get('src') or '').strip():
            self.error(line, 'image needs a non-empty src')
        classes = frozenset((dict(attrs).get('class') or '').split())
        if not allowed(self.entries, self.filename, tag, classes, names - {'class'}):
            self.error(line, f'{describe(tag, classes, names - {"class"})} is not in the HTML '
                             f'whitelist (tools/html-whitelist.txt)')
        if tag in VOID:
            return
        if self_closing:
            self.error(line, f'<{tag} /> must be written <{tag}>…</{tag}>')
            return
        (self.block if tag in BLOCK else self.inline).append((tag, line))

    def handle_endtag(self, tag):
        line = self.line()
        if tag in VOID:
            self.error(line, f'</{tag}>: <{tag}> is a void tag and has no closing tag')
            return
        stack = self.block if tag in BLOCK else self.inline
        if not stack or stack[-1][0] != tag:
            where = 'in its file' if tag in BLOCK else 'in its paragraph'
            open_tag = f' (<{stack[-1][0]}> is still open)' if stack else ''
            self.error(line, f'</{tag}> closes no open <{tag}> {where}{open_tag}')
            if any(t == tag for t, _ in stack):  # resync on a mis-nested close
                while stack.pop()[0] != tag:
                    pass
            return
        stack.pop()

    def handle_comment(self, data):
        self.error(self.line(), 'HTML comments are not allowed')

    def handle_decl(self, decl):
        self.error(self.line(), f'<!{decl}> is not allowed')

    def handle_pi(self, data):
        self.error(self.line(), f'<?{data}> is not allowed')


def check_file(path, entries):
    text = open(path, encoding='utf-8').read()
    checker = Checker(os.path.relpath(path, ROOT), entries)
    pos, line = 0, 1
    for m in list(PARAGRAPH_RE.finditer(text)) + [None]:
        end = m.start() if m else len(text)
        checker.paragraph(text[pos:end], line)
        if m:
            line += text.count('\n', pos, m.end())
            pos = m.end()
    checker.finish()
    return checker.errors


def main():
    dirs = sys.argv[1:] or ['md', 'md-en']
    entries = load_whitelist(WHITELIST)
    errors = []
    for d in dirs:
        for path in sorted(glob.glob(os.path.join(ROOT, d, '*.md'))):
            errors += check_file(path, entries)
    for e in errors:
        print(e)
    if errors:
        print(f'\n{len(errors)} HTML problem(s) in {", ".join(dirs)}.')
        print('The HTML whitelist is closed: do not add entries to tools/html-whitelist.txt to '
              'make this pass.\nUse markdown, LaTeX formulas or images instead, or ask the '
              'maintainer if that is impossible.')
        sys.exit(1)
    print(f'check-html OK: raw HTML in {", ".join(dirs)} is whitelisted and well-formed.')


if __name__ == '__main__':
    main()
