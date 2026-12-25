"""Passages Wittgenstein wrote in code (`[so]{.coded}`) or in another language than the rest
of the remark (`[so]{lang="la"}`, or both: `[so]{.coded lang="en"}`) in the Markdown files (see
"Format reference" in README.md). tools/coded.rs is the same in Rust.

`html` makes them elements, for the site and the PDFs, and adds what the tint behind the text in
code needs (style.css, tools/pdfs/src/template.rs). A remark with more letters in code than in
clear looks like one that is all in code: its passages have the class `fill`, since the tint
fills the lines. Other elements mark where it changes:
- `<span class="clear">`: the first word in clear after such a passage,
- `<span class="rest">`: empty, at the end of a paragraph of such a remark, if it ends in code,
- `<span class="joined">`: empty, at the end of a paragraph from which the tint runs on to the
  next one, within a remark or from one to the next. A date is in clear and ends the run."""

import re
import sys

# Not every `]{` is one: LaTeX has them too (`\\sqrt[3]{x}`).
END = re.compile(r'\]\{(?:(\.coded)|(\.coded )?lang="(\w\w)")\}')


def passages(text):
    """The passages, each as the positions of its brackets, the end of its mark, whether it is
    in code, and its language. One can lie within another."""
    for mark in END.finditer(text):
        depth, start = 0, mark.start() - 1
        # The bracket that opens the passage: other brackets within it come in pairs.
        while start >= 0:
            if text[start - 1 : start] != "\\":
                if text[start] == "]":
                    depth += 1
                elif text[start] == "[":
                    if depth == 0:
                        break
                    depth -= 1
            start -= 1
        if start < 0:
            raise ValueError(f"passage without a beginning: …{text[max(0, mark.start() - 60) : mark.end()]}")
        yield start, mark.start(), mark.end(), bool(mark[1] or mark[2]), mark[3]


def replace(text, opening, closing):
    """The marks replaced: `opening(coded, lang)` in place of the first bracket."""
    changes = []
    for start, end, after, coded, lang in passages(text):
        changes += [(start, start + 1, opening(coded, lang)), (end, after, closing)]
    out, last = [], 0
    for start, end, new in sorted(changes):
        out += [text[last:start], new]
        last = end
    return "".join(out) + text[last:]


def plain(text):
    """The text without the marks."""
    return replace(text, lambda coded, lang: "", "")


# A remark's heading, as in the Markdown files or as prepared for a PDF.
HEADING = re.compile(r"^(?:### |<h3).*$", re.MULTILINE)
ALL_CODED = re.compile(r'\{[^{}]*\.coded\b[^{}]*\}$|^<h3 class="[^"]*\bcoded\b')
# The parts of its text between blank lines. Those that are no paragraphs end a run, except for
# the tags around the text.
BLOCK = re.compile(r"\S.*?(?=\s*\n[ \t]*\n|\s*\Z)", re.DOTALL)
AROUND = re.compile(r"(?:</?div\b[^>]*>\s*)+$|<nav\b")
OTHER = re.compile(r"_?\d\d\.\d\d\.\d{4}_?$|-{3,}$|#|!\[|<(?:/?div|table|details|img)\b")
COLUMN = re.compile(r'(?:</div>\s*)?<div class="(de|en)"')  # tools/merge_bilingual.py
# What is no text within a paragraph: tags, the marks of the passages, the targets of links.
NO_TEXT = re.compile(r"<[^>]*>|" + END.pattern + r"|\]\([^)\s]*\)")


def html(text):
    """The passages as elements (Hugo doesn't read the Markdown), and those for the tint."""
    found = list(passages(text))
    fill, marks = _tint(text, [p for p in found if p[3]])
    changes = []
    for start, end, after, coded, lang in found:
        attributes = f' class="coded{" fill" if start in fill else ""}" title="In code"' if coded else ""
        attributes += f' lang="{lang}"' if lang else ""
        changes += [(start, start + 1, f"<span{attributes}>"), (end, after, "</span>")]
    # Behind the end of a passage at the same place, so in this order.
    changes += [(start, end, f'<span class="{name}">{text[start:end]}</span>') for start, end, name in marks]
    out, last = [], 0
    for start, end, new in sorted(changes, key=lambda change: change[1]):
        out += [text[last:start], new]
        last = end
    return "".join(out) + text[last:]


def _tint(text, coded):
    """Where the passages with the class `fill` start, and where the other elements go."""
    fill, marks = set(), []
    ends = {}  # for each column, where its last paragraph ends, if it does so in code
    headings = list(HEADING.finditer(text))
    for heading, following in zip(headings, headings[1:] + [None]):
        body = heading.end(), following.start() if following else len(text)
        whole = bool(ALL_CODED.search(heading[0]))
        within = [p for p in coded if body[0] <= p[0] < body[1]]
        if not whole and not within:
            ends = {}
            continue
        blocks, column = [], ""
        for block in BLOCK.finditer(text, *body):
            if named := COLUMN.match(block[0]):
                column = named[1]
            if not AROUND.match(block[0]):
                words = None if OTHER.match(block[0]) else _words(text, block, within)
                blocks.append((column, block.end(), words))
        # The original decides for its translation, so that both look the same.
        letters = [is_coded for c, _, words in blocks if c != "en" for at, is_coded in words or [] if text[at].isalpha()]
        filled = whole or 2 * sum(letters) > len(letters)
        before, ends = ends, {}
        for column, end, words in blocks:
            joined = ends.pop(column, None) or before.pop(column, None)
            if not filled or not words:
                continue
            if joined and (whole or words[0][1]):
                marks.append((joined, joined, "joined"))
            if whole or words[-1][1]:
                ends[column] = end
            if whole:
                continue
            if words[-1][1]:
                marks.append((end, end, "rest"))
            fill |= {p[0] for p in within if any(p[0] < at < p[1] for at, _ in words)}
            for (_, was_coded), (at, is_coded) in zip(words, words[1:]):
                if was_coded and not is_coded:
                    marks.append((*_word(text, at, within), "clear"))
    return fill, marks


def _words(text, block, coded):
    """The letters and digits of a paragraph: their positions, and whether they are in code."""
    shown = NO_TEXT.sub(lambda m: " " * len(m[0]), block[0])
    at = [block.start() + m.start() for m in re.finditer(r"[^\W_]", shown)]
    return [(i, any(p[0] < i < p[1] for p in coded)) for i in at]


def _word(text, at, coded):
    """The word in clear at this place, with what stands before it (a quotation mark), but only up
    to the next tag, mark or space."""
    start = max(p[2] for p in coded if p[2] <= at)
    start += re.match(r"(?:.*\s)?", NO_TEXT.sub(lambda m: "x" * len(m[0]), text[start:at]), re.DOTALL).end()
    start += re.match(r"(?:<[^>]*>|[_*\[])*", text[start:at]).end()
    return start, start + re.match(r"(?:\\.|[^\s<\[\]_*\\])+", text[start:]).end()


if __name__ == "__main__":  # for the PDFs (tools/pdfs)
    sys.stdout.write(html(sys.stdin.read()))
