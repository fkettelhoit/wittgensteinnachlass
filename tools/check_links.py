"""Build gate: the links between remarks must lead to a remark that exists.

Checks every link to a remark in the texts: Wittgenstein's references to other remarks
(`[→ 386](/ts-228/#96.5)`), the sources and works in the headings (`[OC](/w-oc/#ms-172-1.1)`),
and links within a page (`#102-3--103-1`), but not those to a facsimile (`#fac-Ts-237-92top`) or
within the generated lists (index.md, all.md). A misspelt target would only show when a reader
clicks on it: browsers open the page at the top, and Hugo doesn't notice.

Usage: python3 tools/check_links.py [md md-en genetic genetic-en]
"""
import glob
import os
import re
import sys

from add_versions import FAC_SPAN, WORK_SOURCE, remark_id

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LINK = re.compile(r'(?:\]\(|href=")(?:/(?:en/)?([\w-]+)/)?#(?!fac-)([^)"\s]+)')


def anchors(text):
    """The heading ids of a file, as render-heading.html gives them to the remarks."""
    ids = set()
    for heading in re.findall(r'^### .*$', text, re.M):
        if fac := FAC_SPAN.search(heading):
            source = WORK_SOURCE.match(heading)
            ids.add((f'{source[1].lower()}-' if source else '') + (remark_id(fac[1]) or ''))
    return ids


def target(fragment):
    """The id that a readable fragment stands for (render-link.html): `96.5+97.1` → `96-5--97-1`."""
    return fragment.replace('.', '-').replace('+', '--').lower()


def main():
    dirs = sys.argv[1:] or ['md', 'md-en', 'genetic', 'genetic-en']
    pages = {}  # the links of all texts lead to the pages of md/, by slug
    for path in glob.glob(os.path.join(ROOT, 'md', '*.md')):
        with open(path, encoding='utf-8') as f:
            pages[os.path.basename(path)[:-3].lower()] = anchors(f.read())
    errors, count = [], 0
    for d in dirs:
        for path in sorted(glob.glob(os.path.join(ROOT, d, '*.md'))):
            own = os.path.basename(path)[:-3].lower()
            if own in ('index', 'all'):
                continue
            with open(path, encoding='utf-8') as f:
                for number, line in enumerate(f, 1):
                    for slug, fragment in LINK.findall(line):
                        count += 1
                        if target(fragment) not in pages.get(slug or own, ()):
                            link = f'/{slug}/#{fragment}' if slug else f'#{fragment}'
                            errors.append(f'{os.path.relpath(path, ROOT)}:{number}: no remark {link}')
    for e in errors:
        print(e)
    if errors:
        print(f'\n{len(errors)} link(s) to a remark that does not exist.')
        sys.exit(1)
    print(f'check-links OK: the {count} links to remarks in {", ".join(dirs)} lead to a remark.')


if __name__ == '__main__':
    main()
