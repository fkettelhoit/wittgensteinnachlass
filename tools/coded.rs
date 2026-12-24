//! Passages Wittgenstein wrote in code, `[so]{.coded}` in the Markdown files (see "Format
//! reference" in README.md). Shared by the tools that read the words of the remarks
//! (`#[path = "../../coded.rs"] mod coded;`); tools/coded.py is the same in Python.

const END: &str = "]{.coded}";

/// The text without the marks.
pub fn plain(text: &str) -> String {
    let mut out = text.to_owned();
    while let Some(end) = out.find(END) {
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
        out.replace_range(end..end + END.len(), "");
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
}
