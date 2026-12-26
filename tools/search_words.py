#!/usr/bin/env python3
"""The words of the edition, for `*` in a search (site/static/js/search-query.js).

Usage: search_words.py <md dir> > words.txt

The search index finds whole words and their beginnings, but not `*spiel` or `*farb*`. The
browser therefore looks these up in this list and searches for the words it finds. One word per
line, in lower case and without accents, as the index compares them (it keeps the ß).
"""

import glob
import os
import re
import sys
import unicodedata

import coded

STRUCK = re.compile(r"(?s)<s\b[^>]*>.*?</s>")
TAG = re.compile(r"<[^>]+>")
IMAGE = re.compile(r"!\[[^\]]*\]\([^)]*\)")
LINK_URL = re.compile(r"(?<=\])\([^)\s]*\)")
INTRAWORD = re.compile(r"(?<=\w)\*|\*(?=\w)")
WORD = re.compile(r"[^\W_]+")


def fold(word):
    decomposed = unicodedata.normalize("NFD", word.lower())
    return "".join(c for c in decomposed if not unicodedata.combining(c))


def words(text):
    text = TAG.sub("", STRUCK.sub("", IMAGE.sub(" ", coded.plain(text))))
    text = INTRAWORD.sub("", LINK_URL.sub(" ", text))
    return {fold(w) for w in WORD.findall(text) if len(w) > 1 and w[0].isalpha()}


def main():
    found = set()
    for path in glob.glob(os.path.join(sys.argv[1], "[MT]s-*.md")):
        with open(path, encoding="utf-8") as f:
            remarks = f.read().split("\n### ")[1:]
        for remark in remarks:
            found |= words(remark.partition("\n")[2])
    sys.stdout.write("\n".join(sorted(found)) + "\n")


if __name__ == "__main__":
    main()
