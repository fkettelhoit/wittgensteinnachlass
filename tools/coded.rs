//! Passages Wittgenstein wrote in code (`[so]{.coded}`) or in another language than the rest
//! of the remark (`[so]{lang="la"}`, or both: `[so]{.coded lang="en"}`) in the Markdown files
//! (see "Format reference" in README.md). Shared by the tools that read the words of the
//! remarks (`#[path = "../../coded.rs"] mod coded;`); tools/coded.py is the same in Python.

/// The first mark at the end of a passage: where it begins and ends. Not every `]{` is one:
/// LaTeX has them too (`\sqrt[3]{x}`).
fn mark(text: &str) -> Option<(usize, usize)> {
    text.match_indices("]{").find_map(|(start, _)| {
        let mark = &text[start + 2..];
        let len = mark.find('}')?;
        let lang = |s: &str| s.strip_prefix("lang=\"").and_then(|s| s.strip_suffix('"')).is_some_and(|s| s.len() == 2);
        let ours = match mark[..len].strip_prefix(".coded") {
            Some(rest) => rest.is_empty() || rest.strip_prefix(' ').is_some_and(lang),
            None => lang(&mark[..len]),
        };
        ours.then_some((start, start + 2 + len + 1))
    })
}

/// The text without the marks.
pub fn plain(text: &str) -> String {
    let mut out = text.to_owned();
    while let Some((end, after)) = mark(&out) {
        let mut depth = 0;
        // The bracket that opens the passage: other brackets within it come in pairs.
        let start = out[..end].char_indices().rev().find_map(|(i, c)| {
            match c {
                _ if out[..i].ends_with('\\') => {}
                ']' => depth += 1,
                '[' if depth == 0 => return Some(i),
                '[' => depth -= 1,
                _ => {}
            }
            None
        });
        out.replace_range(end..after, "");
        if let Some(start) = start {
            out.replace_range(start..=start, "");
        }
    }
    out
}

#[test]
fn the_marks_go_and_the_text_stays() {
    assert_eq!(
        plain("[Ich]{.coded} las [[a] und [b](/c/)]{.coded}, \\[nicht [d]{.coded}."),
        "Ich las [a] und [b](/c/), \\[nicht d."
    );
    assert_eq!(
        plain("Er [sagt [cogito]{lang=\"la\"} &]{.coded} ([so what]{.coded lang=\"en\"}) \\sqrt[3]{l}."),
        "Er sagt cogito & (so what) \\sqrt[3]{l}."
    );
}
