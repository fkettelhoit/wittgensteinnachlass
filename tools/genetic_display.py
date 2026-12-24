#!/usr/bin/env python3
"""Show a Genetic text (output/genetic/) on the site.

Reads a document body on stdin, writes it to stdout with
  - the notation marks of undecided alternatives (⟦ ⟧, the ` // ` between readings, the
    `/` of a single-word alternative such as `Regel/Regeln`) in <span class="gm">, so
    they can be set apart from Wittgenstein's text, and
  - doubt marks (⌞ ⌟) as <span class="doubt">, as on the Reading pages, and
  - a group whose readings are all the same (English `is/is` for German `ist/sei`) as that
    one reading (`collapse_identical`).

The marks are recognised as the parser's projection recognises them
(src/main.rs, `reading_projection`): a ` // ` has a space or bracket on both sides, and
each reading of a single-word alternative begins and ends with a letter (inside a
doubt mark or emphasis that covers the whole word). Headings, tags
and link targets are left alone. The spans exist only in the built page.
"""

import re
import sys

MARK = '<span class="gm">{}</span>'
LETTER = r"(?:[^\W\d_]|&)"
WORD = rf"{LETTER}(?:[^\s/⟦⟧<>_*⌞⌟\[\]()]*{LETTER})?"
# A reading may carry a doubt mark or emphasis over the whole word (`sagt/⌞heißt⌟`).
READING = rf"(?:_⌞{WORD}⌟_|⌞_{WORD}_⌟|⌞{WORD}⌟|_{WORD}_|{WORD})"
BARE = re.compile(rf"{READING}(?:/{READING})+")
PROTECTED = re.compile(r"<[A-Za-z/!][^>]*>|\]\([^)]*\)|^#.*$", re.M)
DOUBT = re.compile(r"⌞(.*?)⌟", re.S)


def wordlike(c):
    return c is not None and (c.isalnum() or c in "&/")


def collapse_identical(text):
    """A group whose readings are all the same is shown once: in the English Genetic text
    a German alternative English can't render (ist/sei → is/is) keeps its group in the file,
    so that it matches the German group for group, but the reader sees just the word. The
    German Genetic text never has such groups (the parser shows identical readings once)."""
    inner = re.compile(r"⟦([^⟦⟧]*)⟧")
    while True:
        def one(m):
            readings = [r.strip() for r in m.group(1).split("//")]
            return readings[0] if len(readings) > 1 and readings[0] and len(set(readings)) == 1 else m.group(0)
        collapsed = inner.sub(one, text)
        if collapsed == text:
            break
        text = collapsed
    protected = [False] * len(text)
    for m in PROTECTED.finditer(text):
        for i in range(m.start(), m.end()):
            protected[i] = True
    out, last = [], 0
    for m in BARE.finditer(text):
        readings = m.group(0).split("/")
        if len(set(readings)) != 1 or any(protected[m.start():m.end()]):
            continue
        before = text[: m.start()].rstrip("_*⌞")
        after = text[m.end():].lstrip("_*⌟")
        if wordlike(before[-1] if before else None) or wordlike(after[0] if after else None):
            continue
        out.append(text[last:m.start()] + readings[0])
        last = m.end()
    return "".join(out) + text[last:]


def display(text):
    text = collapse_identical(text)
    protected = [False] * len(text)
    for m in PROTECTED.finditer(text):
        for i in range(m.start(), m.end()):
            protected[i] = True
    # The slashes of single-word alternatives.
    bare_slash = set()
    for m in BARE.finditer(text):
        if any(protected[m.start():m.end()]):
            continue
        before = text[: m.start()].rstrip("_*⌞")
        after = text[m.end():].lstrip("_*⌟")
        if wordlike(before[-1] if before else None) or wordlike(after[0] if after else None):
            continue
        bare_slash.update(m.start() + i for i, c in enumerate(m.group(0)) if c == "/")
    out = []
    i = 0
    while i < len(text):
        c = text[i]
        if protected[i]:
            out.append(c)
        elif c in "⟦⟧":
            out.append(MARK.format(c))
        elif (
            c == "/"
            and text[i + 1 : i + 2] == "/"
            and i > 0
            and text[i - 1] in " ⟦"
            and text[i + 2 : i + 3] in (" ", "⟧")
        ):
            out.append(MARK.format("//"))
            i += 2
            continue
        elif i in bare_slash:
            out.append(MARK.format("/"))
        else:
            out.append(c)
        i += 1
    return DOUBT.sub(r'<span class="doubt">\1</span>', "".join(out))


if __name__ == "__main__":
    sys.stdout.write(display(sys.stdin.read()))
