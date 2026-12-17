#!/usr/bin/env python3
"""Post-build gate: fail if any rendered page shows a Markdown-rendering defect.

Scans site/public/**/index.html against the md/ sources for signatures of
transcription notation colliding with Markdown (see tools/sanitize_content.py):
  1. truncation     — rendered <h3> count != source '### ' count (a stray code
                      fence / construct swallowed the rest of the doc)
  2. math corruption — a math <img> whose tag got mangled by Markdown
  3. blockquote      — a literal '>' line rendered as <blockquote>
  4. missing images  — any local image absent from the published files, including
                       generated visualizations and covers on the index pages

Exits non-zero (with a per-doc report) on any defect. Run via `make check-render`.
"""

import glob
import html
import os
import posixpath
import re
import sys
from urllib.parse import unquote, urlsplit

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MD_DIR = os.path.join(ROOT, "md")
PUBLIC = os.path.join(ROOT, "site", "public")

NON_DOC = {"index", "all"}
# Layout-only docs with zero '### ' remarks but a single layout <h3>.
H3_ALLOWLIST = {"ts-309-stonborough", "ts-310-redpath"}

# A well-formed rendered formula; anything else mentioning a math SVG is mangled.
MATH_IMG = re.compile(r'<img class="math[^"<>]*" src="/math/[^"/<>]+\.svg" alt="[^"<>]*" style="[^"<>]*">')
MATH_SRC = re.compile(r'/math/[^"/<>\s]+\.svg')
IMAGE_TAG = re.compile(r'<img\b[^>]*>', re.I)
IMAGE_SRC = re.compile(r"""\ssrc\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))""", re.I)


def missing_images(page, path):
    base = '/' + os.path.relpath(os.path.dirname(path), PUBLIC).replace(os.sep, '/')
    missing = set()
    for tag in IMAGE_TAG.findall(page):
        match = IMAGE_SRC.search(tag)
        src = html.unescape(match[match.lastindex]).strip() if match else ''
        url = urlsplit(src)
        if url.scheme or url.netloc:
            continue
        if not url.path:
            missing.add('empty src')
            continue
        # Resolve relative references from the page, including escaped filenames.
        local = posixpath.normpath(posixpath.join(base, unquote(url.path))).lstrip('/')
        if not os.path.isfile(os.path.join(PUBLIC, local)):
            missing.add(local)
    return sorted(missing)


def source_h3_counts():
    counts = {}
    for src in glob.glob(os.path.join(MD_DIR, "*.md")):
        stem = os.path.basename(src)[:-3]
        if stem in NON_DOC:
            continue
        with open(src) as f:
            counts[stem.lower()] = sum(1 for line in f if line.startswith("### "))
    return counts


def check_page(path, slug, src_h3):
    with open(path, encoding="utf-8") as f:
        page = f.read()
    problems = []
    missing = missing_images(page, path)
    if missing:
        problems.append(f"missing published images: {', '.join(missing)}")
    if slug not in src_h3:
        return problems
    if slug not in H3_ALLOWLIST:
        rendered = page.count("<h3")
        if rendered != src_h3[slug]:
            problems.append(f"truncation: rendered <h3>={rendered} vs source ###={src_h3[slug]}")
    imgs = MATH_IMG.findall(page)
    mangled = len(MATH_SRC.findall(page)) - len(imgs)
    if mangled:
        problems.append(f"math corruption: {mangled} mangled math <img> tag(s)")
    if "<blockquote" in page:
        problems.append(f"blockquote: {page.count('<blockquote')} unexpected <blockquote>")
    return problems


def main():
    src_h3 = source_h3_counts()
    failures = {}
    pages = sorted(glob.glob(os.path.join(PUBLIC, "**", "index.html"), recursive=True))
    if not pages:
        sys.exit("check-render FAILED: build site/public first")
    for path in pages:
        slug = os.path.basename(os.path.dirname(path))
        problems = check_page(path, slug, src_h3)
        if problems:
            failures[os.path.relpath(path, PUBLIC)] = problems

    if failures:
        print(f"check-render FAILED: {len(failures)} page(s) with rendering defects\n")
        for page, problems in failures.items():
            print(f"  {page}")
            for p in problems:
                print(f"    - {p}")
        sys.exit(1)
    print(f"check-render OK: {len(pages)} pages scanned, no defects")


if __name__ == "__main__":
    main()
