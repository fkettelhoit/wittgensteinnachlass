"""Passages Wittgenstein wrote in code, `[so]{.coded}` in the Markdown files (see "Format
reference" in README.md). tools/coded.rs is the same in Rust."""

END = "]{.coded}"


def passages(text):
    """Where the passages begin and end: the positions of their brackets."""
    end = text.find(END)
    while end >= 0:
        depth, start = 0, end - 1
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
            raise ValueError(f"passage in code without a beginning: …{text[max(0, end - 60) : end]}")
        yield start, end
        end = text.find(END, end + len(END))


def replace(text, opening, closing):
    out, last = [], 0
    for start, end in passages(text):
        out += [text[last:start], opening, text[start + 1 : end], closing]
        last = end + len(END)
    return "".join(out) + text[last:]


def plain(text):
    """The text without the marks."""
    return replace(text, "", "")


def html(text):
    """The passages as elements, for the site (Hugo doesn't read the Markdown)."""
    return replace(text, '<span class="coded" title="In code">', "</span>")
