#!/usr/bin/env python3
"""Neutralize Markdown accidentally triggered by transcription notation.

Reads a document body on stdin, writes the sanitized body to stdout. Only
emphasis/strong and the parser's deliberate scaffolding (headings, links,
images, --- rules, raw HTML) stay live; notation that collides with Markdown
syntax is neutralized:
  - leading ~~~ / ``` runs (code fences, e.g. ~~~~p ⊃ p) -> backslash-escaped
  - leading > (blockquote, Wittgenstein's angle-mark)   -> backslash-escaped
  - * _ ` in math image alt text                       -> HTML entities

Passages in code or in another language (`[so]{.coded}`, `[so]{lang="la"}`, which Hugo doesn't
read) become elements (coded.py).

It also makes the relative asset paths the parser writes (../math/, ../graphics/)
site-absolute, so they resolve on nested pages such as /en/<doc>/ as well.

Entities (not backslashes) are used in the alt text, as a backslash would show
literally, whereas an entity always renders as the bare character.
"""

import re
import sys

import coded

# In a formula's alt text, these chars must never be parsed as Markdown (emphasis/code).
MATH_ENTITIES = {"*": "&#42;", "_": "&#95;", "`": "&#96;"}
# Rendered LaTeX formulas: <img class="math ..." src="../math/115,153-1.svg" alt="<latex>" ...>
MATH_ALT = re.compile(r'(<img class="math[^"]*"[^>]*? alt=")([^"]*)(")')
ASSET_PATH = re.compile(r'(src="|\]\()\.\./(math|graphics)/')


def _encode_math(match):
    body = match.group(2)
    for ch, ent in MATH_ENTITIES.items():
        body = body.replace(ch, ent)
    return match.group(1) + body + match.group(3)


def sanitize(text):
    text = re.sub(r"(?m)^( {0,3})(~{3,}|`{3,})", r"\1\\\2", text)
    text = re.sub(r"(?m)^( {0,3})>", r"\1\\>", text)
    text = coded.html(text)
    text = MATH_ALT.sub(_encode_math, text)
    return ASSET_PATH.sub(r"\1/\2/", text)


if __name__ == "__main__":
    sys.stdout.write(sanitize(sys.stdin.read()))
