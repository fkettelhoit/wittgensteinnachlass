"""Passages Wittgenstein wrote in code (`[so]{.coded}`) or in another language than the rest
of the remark (`[so]{lang="la"}`, or both: `[so]{.coded lang="en"}`) in the Markdown files (see
"Format reference" in README.md). tools/coded.rs is the same in Rust."""

import re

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


def html(text):
    """The passages as elements, for the site (Hugo doesn't read the Markdown)."""

    def opening(coded, lang):
        return "<span{}{}>".format(
            ' class="coded" title="In code"' if coded else "", f' lang="{lang}"' if lang else ""
        )

    return replace(text, opening, "</span>")
