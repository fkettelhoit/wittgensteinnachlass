#!/usr/bin/env python3
"""Show a Genetic text (output/genetic/) on the site and in the books (tools/editions.rs).

Reads a document body on stdin, writes it to stdout with
  - the notation marks of undecided alternatives (⟦ ⟧, the ` // ` between readings, the
    `/` of a single-word alternative such as `Regel/Regeln`) and of revisions (`⤳`) in
    <span class="gm">, so they can be set apart from Wittgenstein's text, and
  - what a revision replaced or deleted (`könnte` in `⟦könnte ⤳ möchte⟧`) in
    <span class="earlier">, so that the text can be read in its last state, and
  - doubt marks (⌞ ⌟) as <span class="doubt">, as on the Reading pages, and
  - a group whose readings or states are all the same (English `is/is` for German `ist/sei`,
    `⟦which ⤳ which⟧` for `⟦welche ⤳ die⟧`) as that one reading (`collapse_identical`).

The marks are recognised as the parser's projection recognises them
(src/main.rs, `reading_projection`): a ` // ` has a space or bracket on both sides, and
each reading of a single-word alternative begins and ends with a letter (inside a
doubt mark or emphasis that covers the whole word). Page references,
tags and link targets are left alone. The spans exist only in the built page or book.
"""

import re
import sys

import coded

MARK = '<span class="gm">{}</span>'
LETTER = r"(?:[^\W\d_]|&)"
WORD = rf"{LETTER}(?:[^\s/⟦⟧<>_*⌞⌟\[\]()]*{LETTER})?"
# A reading may carry a doubt mark or emphasis over the whole word (`sagt/⌞heißt⌟`).
READING = r"(?:_⌞{0}⌟_|⌞_{0}_⌟|⌞{0}⌟|_{0}_|{0})"
# It may be marked as a passage in code or in another language (coded.py), within the doubt mark
# or around it.
PASSAGE = r"(?:{0}|\[{0}\]\{{[^{{}}\n]*\}})"
READING = PASSAGE.format(READING.format(PASSAGE.format(WORD)))
BARE = re.compile(rf"{READING}(?:/{READING})+")
# Tags, link targets, and the document's title and page references (a section title, `## `, is
# Wittgenstein's text).
PROTECTED = re.compile(r"<[A-Za-z/!][^>]*>|\]\([^)]*\)|^#(?!# ).*$", re.M)
DOUBT = re.compile(r"⌞(.*?)⌟", re.S)
# Lines whose Markdown a <span> would break: tables, headings, list items.
BLOCK = re.compile(r"\||#|- |</?(?:table|div)")


def wordlike(c):
    return c is not None and (c.isalnum() or c in "&/")


def collapse_identical(text):
    """A group whose readings are all the same is shown once: in the English Genetic text
    a German alternative or revision English can't render (ist/sei → is/is, ⟦welche ⤳ die⟧ →
    ⟦which ⤳ which⟧) keeps its group in the file, so that it matches the German group for
    group, but the reader sees just the word. The German Genetic text never has such groups
    (the parser shows identical readings once)."""
    while True:
        collapsed = collapse_states(collapse_readings(text))
        if collapsed == text:
            return text
        text = collapsed


def collapse_states(text):
    """The revisions without the states that are the same as the one after them:
    `⟦which ⤳ which⟧` → `which`, `⟦the ⤳ the ⤳ this⟧` → `⟦the ⤳ this⟧`. The later one stays,
    with the revisions within it."""
    if "⤳" not in text:
        return text
    stack = [[""]]  # the states of the groups that are open
    i = 0
    for m in re.finditer(r"[⟦⟧⤳]", text):
        stack[-1][-1] += text[i : m.start()]
        i = m.end()
        if m.group() == "⟦":
            stack.append([""])
        elif len(stack) == 1:
            stack[-1][-1] += m.group()
        elif m.group() == "⤳":
            stack[-1].append("")
        else:
            states = stack.pop()
            group = "⟦" + "⤳".join(states) + "⟧"
            if len(states) > 1:
                shown = [s.strip(" ") for s in states]
                kept = [s for s, after in zip(shown, shown[1:]) if settle(s) != settle(after)] + shown[-1:]
                if len(kept) == 1:
                    group = kept[0]
                    before = stack[-1][-1]
                    if not group and before.endswith(" ") and text[i : i + 1] in tuple(" \n" + CLAUSE_END):
                        stack[-1][-1] = before[:-1]
                elif len(kept) < len(states):
                    group = "⟦" + " ⤳ ".join(kept).strip(" ") + "⟧"
            stack[-1][-1] += group
    while len(stack) > 1:
        states = stack.pop()
        stack[-1][-1] += "⟦" + "⤳".join(states)
    return stack[0][0] + text[i:]


def collapse_readings(text):
    """The same for the readings of the alternatives."""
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


def settle(text):
    """The text with every revision at its last state: the Genetic text with the undecided
    alternatives only, as `settle` in the parser (src/revisions.rs) gives it."""
    if "⤳" not in text:
        return text
    stack = [["", False]]  # [text of the last state, whether the group is a revision]
    i = 0
    for m in re.finditer(r"[⟦⟧⤳]", text):
        if m.start() > i:
            stack[-1][0] += text[i:m.start()]
        i = max(i, m.end())
        if m.group() == "⟦":
            stack.append(["", False])
        elif len(stack) == 1:
            stack[-1][0] += m.group()
        elif m.group() == "⤳":
            stack[-1] = ["", True]
            i += text[i : i + 1] == " "
        else:
            shown, revision = stack.pop()
            out = stack[-1][0]
            if not revision:
                stack[-1][0] = f"{out}⟦{shown}⟧"
                continue
            if shown[:1] and shown[0] in CLAUSE_END and out.endswith(" "):
                out = out[:-1]
            if not shown:
                # A deletion takes one of the spaces around it along, or its paragraph.
                after = text[i : i + 1]
                if out.endswith(" ") and (not after or after in " \n" + CLAUSE_END + "⌟_*⟧"):
                    out = out[:-1]
                elif after == "\n" and not out:
                    while text[i : i + 1] == "\n":
                        i += 1
                elif after in ("", "\n") and out.endswith("\n"):
                    out = out.rstrip("\n")
                elif after == " " and (not out or out[-1] in "\n(“„‘‚⌞_*⟦"):
                    i += 1
            stack[-1][0] = out + shown
    while len(stack) > 1:
        shown = stack.pop()[0]
        stack[-1][0] += "⟦" + shown
    return stack[0][0] + text[i:]


CLAUSE_END = ",;:.?!)”’"
WORD_GROUP = re.compile(rf"⟦({READING}(?: // {READING})+)⟧")


def same_text(german, english):
    """Whether the two are the same text, apart from the marks of passages in code or in
    another language. A revision within one of two words gives them brackets:
    `⟦⟦a ⤳ b⟧ // c⟧` for `b/c`."""
    def words(text):
        return WORD_GROUP.sub(lambda m: m.group(1).replace(" // ", "/"), coded.plain(text))
    return german == english or words(german) == words(english)


def earlier_states(text, protected):
    """Where the earlier states of the revisions begin and end, as two sets of positions.
    One <span> for each paragraph, none around blocks and empty states, and none within
    another."""
    ranges, stack = [], []
    for i, c in enumerate(text):
        if protected[i]:
            continue
        if c == "⟦":
            stack.append([i + 1, None])
        elif c == "⤳" and stack:
            stack[-1][1] = i
        elif c == "⟧" and stack:
            start, end = stack.pop()
            if end is not None:
                # Those within its earlier states are part of them; those within its last
                # state are marked themselves.
                ranges = [r for r in ranges if not start <= r[0] < end]
                ranges.append((start, end))
    begin, close = set(), set()
    for start, end in ranges:
        for m in re.finditer(r"[^\n]+", text[start:end]):
            a, b = start + m.start(), start + m.end()
            while b > a and text[b - 1] == " ":
                b -= 1
            if b > a and not BLOCK.match(text, a, b):
                begin.add(a)
                close.add(b)
    return begin, close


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
    begin, close = earlier_states(text, protected)
    out = []
    i = 0
    while i < len(text):
        c = text[i]
        if i in close:
            out.append("</span>")
        if i in begin:
            out.append('<span class="earlier">')
        if protected[i]:
            out.append(c)
        elif c in "⟦⟧⤳":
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
