#!/usr/bin/env python3
"""Merge German and English markdown files into a bilingual side-by-side format.

Splits both files by ### (h3) section markers, then outputs each section with
the German and English content wrapped in <div class="de"> and <div class="en">.
Blank lines around div tags are required for Goldmark to process markdown inside.

The links to other versions of a remark (tools/add_versions.py), which open the German
remark body, are kept between the heading and the two columns, as in the German
document, so that the layout moves them into the margin in the same way.

A remark whose English is the German (written in English, a formula, a number, Latin)
gets no English column: it is shown once, in the German column. A document whose
remarks are all like that (Ts-309, W-BBB, …) is written as the German document, which
layouts/_default/bilingual.html then shows like the German page (one column), but with
links to the German/English pages.
"""

import re
import sys

from genetic_display import same_apart_from_revisions

VERSIONS_NAV = re.compile(r'^<nav class="versions[^"]*">.*?</nav>\n')


def split_sections(text):
    """Split markdown text into sections by ### headings."""
    return re.split(r"(?=^### )", text, flags=re.MULTILINE)


def main():
    if len(sys.argv) != 3:
        print(f"Usage: {sys.argv[0]} <german.md> <english.md>", file=sys.stderr)
        sys.exit(1)

    de_text = open(sys.argv[1]).read()
    en_text = open(sys.argv[2]).read()

    de_parts = split_sections(de_text)
    en_parts = split_sections(en_text)

    # First part is the preamble (# Title + any content before first ###)
    de_preamble = de_parts[0] if de_parts else ""
    en_preamble = en_parts[0] if en_parts else ""

    de_sections = de_parts[1:] if len(de_parts) > 1 else []
    en_sections = en_parts[1:] if len(en_parts) > 1 else []

    # Overview pages (no ### remark sections) are pure navigation — a table of
    # contents, with nothing to show side by side. Render the English overview
    # directly so the /en/ page has an English title and links to the English
    # part pages (the German /w-…/ page already links to the German parts).
    if not de_sections and not en_sections:
        sys.stdout.write(en_text.rstrip("\n") + "\n")
        return

    def body(sec):
        lines = sec.split("\n", 1)
        b = lines[1].strip() if len(lines) > 1 else ""
        nav = VERSIONS_NAV.match(b + "\n")
        return b[nav.end():].strip() if nav else b

    # Nothing translated: the German document as it is.
    if len(de_sections) == len(en_sections) and all(
        same_apart_from_revisions(body(de), body(en)) for de, en in zip(de_sections, en_sections)
    ):
        sys.stdout.write(de_text.rstrip("\n") + "\n")
        return

    # Output the German preamble: title line first, then any remaining
    # preamble content (e.g. <details> with viz) wrapped in a .de div
    preamble_lines = de_preamble.rstrip("\n").split("\n")
    # Find the title line (# ...)
    title_end = 0
    for j, line in enumerate(preamble_lines):
        if line.startswith("# "):
            title_end = j + 1
            break
    sys.stdout.write("\n".join(preamble_lines[:title_end]) + "\n")
    remaining = "\n".join(preamble_lines[title_end:]).strip()
    if remaining:
        sys.stdout.write(f'\n<div class="preamble" lang="de">\n\n{remaining}\n\n</div>\n')

    count = max(len(de_sections), len(en_sections))
    for i in range(count):
        de_sec = de_sections[i] if i < len(de_sections) else ""
        en_sec = en_sections[i] if i < len(en_sections) else ""

        # Extract heading line and body from each section
        de_lines = de_sec.split("\n", 1)
        en_lines = en_sec.split("\n", 1)

        heading = de_lines[0]  # Use German heading (identical in both)
        de_body = de_lines[1].strip() if len(de_lines) > 1 else ""
        en_body = en_lines[1].strip() if len(en_lines) > 1 else ""

        nav = VERSIONS_NAV.match(de_body + "\n")
        if nav:
            de_body = de_body[nav.end():].strip()

        sys.stdout.write(f"\n{heading}\n\n")
        if nav:
            sys.stdout.write(f"{nav.group(0)}\n")
        sys.stdout.write(f'<div class="de" lang="de">\n\n{de_body}\n\n</div>\n')
        if not en_sec or not same_apart_from_revisions(de_body, en_body):
            sys.stdout.write(f'<div class="en" lang="en">\n\n{en_body}\n\n</div>\n')


if __name__ == "__main__":
    main()
