//! Book metadata, part links, the editor note of the published works (W-*), and what sets
//! the books of the Genetic texts apart.
//! The note follows the site: "Edited by … (year).",
//! a revised edition or later title if there is one, and how the text differs from the
//! printed book. Shared by the ebooks and pdfs tools
//! (`#[path = "../../editions.rs"] mod editions;`). The editors are in
//! site/data/editions.yaml, the wording in site/data/edition_note.yaml next to it — the
//! same files the site's layouts/partials/edition-note.html reads.

use regex::{Captures, Regex};
use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::LazyLock;

/// The editorial criteria on the site, for {about} in the wording.
const ABOUT: &str = "https://www.wittgensteinnachlass.com/about/#editorial-criteria";

/// The manuscripts use ~ for negation, | for a stroke, and (n) as a quantifier.
/// Pandoc otherwise turns these into formatting, even reducing "~~p = p" to "p = p".
/// Preserve literal dots and primes as on the site (see Ms-111 on four dots).
/// The <span>s stay as they are: read as Pandoc's own (native_spans), the thousands in a
/// Genetic text take it several gigabytes of memory.
pub const PANDOC_READER: &str = concat!(
    "--from=markdown-fancy_lists-smart-line_blocks-definition_lists",
    "-strikeout-subscript-superscript-fenced_code_blocks-native_spans"
);

/// Whether the books are made from the Genetic texts (output/genetic/). These say so on the
/// cover and in the title, and explain their notation at the start.
pub fn is_genetic(input: &Path) -> bool {
    input.ends_with("genetic")
}

/// The name of a document's book without its extension: Ms-101, and Ms-101-genetic for its
/// Genetic text, so that the two can be kept in the same folder.
pub fn book_name(stem: &str, input: &Path) -> String {
    format!("{stem}{}", if is_genetic(input) { "-genetic" } else { "" })
}

/// The text with marks for its display, as on the site: the notation and the earlier wordings
/// of a Genetic text (tools/genetic_display.py), or the passages in code (tools/coded.py).
pub fn display(content: &str, script: &Path) -> Result<String, String> {
    let failed = |e: &dyn std::fmt::Display| format!("{} failed: {e}", script.display());
    let mut python = Command::new("python3")
        .arg(script)
        .env("PYTHONIOENCODING", "utf-8")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| failed(&e))?;
    // The script reads all of its input before it writes.
    python.stdin.take().unwrap().write_all(content.as_bytes()).map_err(|e| failed(&e))?;
    let result = python.wait_with_output().map_err(|e| failed(&e))?;
    if !result.status.success() {
        return Err(failed(&result.status));
    }
    String::from_utf8(result.stdout).map_err(|e| failed(&e))
}

/// What the classes of a remark's heading say about it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RemarkClasses {
    /// `{.crossed}`: Wittgenstein crossed it out as a whole.
    pub crossed: bool,
    /// `{.coded}`: he wrote it in code.
    pub coded: bool,
}

/// A remark's heading without its attributes, and its classes. (The other attribute is the
/// language of a remark not in German, `{lang="en"}`, which the books don't use.)
pub fn remark_classes(heading: &str) -> (&str, RemarkClasses) {
    let Some((rest, classes)) = heading.strip_suffix('}').and_then(|h| h.rsplit_once(" {")) else {
        return (heading, RemarkClasses::default());
    };
    let has = |class| classes.split(' ').any(|c| c == class);
    let found = RemarkClasses { crossed: has(".crossed"), coded: has(".coded") };
    if found == RemarkClasses::default() && !classes.starts_with("lang=") {
        return (heading, found);
    }
    (rest, found)
}

/// The text of a remark in code in `coded` divs (css/transcription.css). The dates he wrote
/// in clear stay outside.
pub fn wrap_coded<S: AsRef<str>>(lines: &[S]) -> Vec<String> {
    static CLEAR: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^\s*(_?\d\d\.\d\d\.\d{4}_?|-{3,}|#.*)\s*$").unwrap());
    let mut out: Vec<String> = Vec::new();
    let mut open = false;
    for line in lines.iter().map(AsRef::as_ref) {
        if !line.trim().is_empty() && open == CLEAR.is_match(line) {
            open = !open;
            let tag = if open { "<div class=\"coded\">" } else { "</div>" };
            out.extend(["", tag, ""].map(String::from));
        }
        out.push(line.to_owned());
    }
    if open {
        out.extend(["", "</div>", ""].map(String::from));
    }
    out
}

/// Both Pandoc and WeasyPrint can substitute alt text for a missing image
/// and exit successfully. In this edition that would print raw LaTeX.
pub fn check_export(tool: &str, success: bool, stderr: &[u8]) -> Result<(), String> {
    let diagnostics = String::from_utf8_lossy(stderr);
    if !success
        || diagnostics.lines().any(|line| {
            line.contains("Could not fetch resource")
                || line.contains("Failed to load image")
                || line.starts_with("ERROR:")
        })
    {
        Err(format!("{tool} failed: {}", diagnostics.trim()))
    } else {
        Ok(())
    }
}

/// Both editions use the same local filenames. Only English URLs have a language prefix.
pub fn part_link(line: &str) -> Option<(&str, &str)> {
    let (label, path) = line
        .strip_prefix("- [")?
        .strip_suffix("/)")?
        .split_once("](/")?;
    let slug = path.strip_prefix("en/").unwrap_or(path);
    if label.is_empty() || slug.is_empty() || slug.contains('/') {
        return None;
    }
    Some((label, slug))
}

fn site_root(input: &Path) -> &'static str {
    if input.ends_with("md-en") {
        "https://www.wittgensteinnachlass.com/en/"
    } else {
        "https://www.wittgensteinnachlass.com/"
    }
}

/// Local paths have no host in a downloaded book. Resolve remark links
/// in prose and PDF margins to the same addresses as render-link.html.
/// Fragment-only links already contain the final id (including case). They stay within the
/// text of the book: a Genetic text's lead to its page.
pub fn site_links(content: &str, stem: &str, input: &Path) -> String {
    static LINK: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r#"(\]\(|href=")(?:/(?:en/)?((?:ms|ts|w)-[a-z0-9-]+)/)?#([A-Za-z0-9.+-]+)([")\s])"#,
        )
        .unwrap()
    });
    let root = site_root(input);
    LINK.replace_all(content, |m: &Captures| {
        let (slug, id) = match m.get(2) {
            Some(page) => (
                page.as_str().to_string(),
                m[3].to_ascii_lowercase()
                    .replace('.', "-")
                    .replace('+', "--"),
            ),
            None if is_genetic(input) => {
                (format!("genetic/{}", stem.to_ascii_lowercase()), m[3].to_string())
            }
            None => (stem.to_ascii_lowercase(), m[3].to_string()),
        };
        format!("{}{root}{slug}/#{id}{}", &m[1], &m[4])
    })
    .into_owned()
}

/// Pandoc uses the edition's language for EPUB metadata and PDF hyphenation.
pub fn front_matter(title: &str, author: &str, input: &Path) -> String {
    let escape = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let lang = if input.ends_with("md-en") { "en" } else { "de" };
    format!(
        "---\ntitle: \"{}\"\nauthor: \"{}\"\nlang: {lang}\n---\n\n",
        escape(title),
        escape(author)
    )
}

/// site/data/edition_note.yaml: top-level `key: "value"` lines.
fn wording(path: &Path) -> Option<HashMap<String, String>> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut out = HashMap::new();
    for line in text.lines() {
        if line.starts_with('#') || line.starts_with(' ') {
            continue;
        }
        if let Some((key, value)) = line.split_once(": ") {
            let value = value.trim();
            let value = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(value);
            out.insert(key.trim().to_string(), value.replace("\\\"", "\""));
        }
    }
    Some(out)
}

/// site/data/editions.yaml: work id -> field -> value. A deliberately small parser for
/// that file's format: top-level `W-XX:` keys, `  field: value` lines, and folded
/// (`>-`) multi-line values.
fn parse(yaml: &str) -> HashMap<String, HashMap<String, String>> {
    let mut works: HashMap<String, HashMap<String, String>> = HashMap::new();
    let (mut work, mut folded): (Option<String>, Option<String>) = (None, None);
    for line in yaml.lines() {
        let content = line.split(" #").next().unwrap_or(line);
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        if !line.starts_with(' ') {
            work = Some(content.trim().trim_end_matches(':').to_string());
            folded = None;
            continue;
        }
        let Some(w) = &work else { continue };
        let fields = works.entry(w.clone()).or_default();
        if let Some(f) = &folded {
            if line.starts_with("    ") {
                let v = fields.entry(f.clone()).or_default();
                if !v.is_empty() {
                    v.push(' ');
                }
                v.push_str(line.trim());
                continue;
            }
            folded = None;
        }
        if let Some((key, value)) = line.trim().split_once(':') {
            let value = value.trim();
            if value == ">-" {
                folded = Some(key.to_string());
                fields.insert(key.to_string(), String::new());
            } else {
                fields.insert(key.to_string(), value.to_string());
            }
        }
    }
    works
}

/// The note on the notation at the start of a Genetic text.
fn genetic_note(editions: &Path) -> Option<String> {
    let wording = wording(&editions.with_file_name("edition_note.yaml"))?;
    Some(format!("<p>{}</p>\n\n", wording.get("genetic")?.replace("{about}", ABOUT)))
}

/// The note's Markdown for a work file (by stem, e.g. "W-RPP-2"), or None for documents.
/// Like the site, a work uses the longest key that is its stem or a prefix of it
/// followed by "-" (W-LW-2-MS-169 uses W-LW-2, then W-LW).
pub fn note(stem: &str, editions: &Path) -> Option<String> {
    if !stem.starts_with("W-") {
        return None;
    }
    let works = parse(&std::fs::read_to_string(editions).ok()?);
    let wording = wording(&editions.with_file_name("edition_note.yaml"))?;
    let key = works
        .keys()
        .filter(|k| stem == k.as_str() || stem.starts_with(&format!("{k}-")))
        .max_by_key(|k| k.len());
    let credit = key.and_then(|k| {
        let e = &works[k];
        e.get("credit").cloned().or_else(|| {
            let extra = e.get("extra").map(|x| format!(", {x}")).unwrap_or_default();
            Some(wording.get("credit")?
                .replace("{editors}", e.get("editors")?)
                .replace("{year}", e.get("year")?)
                .replace("{extra}", &extra))
        })
    });
    // A revised edition or a later title, on a line of its own after the editors.
    let revision = key.and_then(|k| works[k].get("revision"));
    let mut md = String::new();
    match (credit, revision) {
        (Some(c), Some(r)) => md.push_str(&format!("<p><em>{c}</em><br /><em>{r}</em></p>\n\n")),
        (Some(c), None) => md.push_str(&format!("<p><em>{c}</em></p>\n\n")),
        _ => {}
    }
    md.push_str(&format!("<p>{}</p>\n\n", wording.get("note")?.replace("{about}", ABOUT)));
    Some(md)
}

/// Insert the note at the start of the body of pandoc input (after its YAML front matter).
pub fn with_note(content: &str, stem: &str, input: &Path, editions: &Path) -> String {
    let note = if is_genetic(input) { genetic_note(editions) } else { note(stem, editions) };
    let Some(note) = note else {
        return content.to_string();
    };
    match content.strip_prefix("---\n").and_then(|rest| rest.find("\n---\n")) {
        Some(end) => {
            let split = 4 + end + "\n---\n".len();
            format!("{}\n{note}{}", &content[..split], content[split..].trim_start_matches('\n'))
        }
        None => format!("{note}{content}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_resource_fails_even_after_a_successful_exit() {
        for warning in [
            "[WARNING] Could not fetch resource ../graphics-cropped/a.svg",
            "ERROR: Failed to load image at 'file:///math/a-en.svg'",
        ] {
            let error = check_export("pandoc", true, warning.as_bytes()).unwrap_err();
            assert!(error.contains(warning));
        }
        assert!(check_export("pandoc", false, b"").is_err());
        assert!(check_export("pandoc", true, b"").is_ok());
    }

    #[test]
    #[ignore = "requires the Pandoc executable used to build the books"]
    fn pandoc_preserves_logical_notation_and_punctuation() {
        use std::io::Write;
        use std::process::{Command, Stdio};

        let lines = [
            "~~p = p",
            "~(~φa)",
            "~~~~p",
            "f(f)",
            "~ ∙ f(f)",
            "(n) fn",
            "| a",
            "O'(p, q, ...)",
            "1 + 1 ....",
        ];
        let mut pandoc = Command::new("pandoc")
            .args([PANDOC_READER, "--to=html", "--wrap=none"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        pandoc
            .stdin
            .take()
            .unwrap()
            .write_all(lines.join("\n\n").as_bytes())
            .unwrap();
        let result = pandoc.wait_with_output().unwrap();
        assert!(result.status.success());
        let html = String::from_utf8(result.stdout).unwrap();
        for line in lines {
            assert!(html.contains(&format!("<p>{line}</p>")), "{html}");
        }
    }

    #[test]
    fn book_links_use_site_anchors_and_preserve_local_images() {
        let src = r#"[…](/w-rpp-2/#ts-232-710.6+711.1 '§414') [page](#fac-Ts-237-92top)
<a href="/ts-212/#III-25-6.1">Ts-212</a> ![](../graphics/1.svg)"#;
        let got = site_links(src, "Ts-237", Path::new("../../md-en"));
        assert!(got.contains(
            "[…](https://www.wittgensteinnachlass.com/en/w-rpp-2/#ts-232-710-6--711-1 '§414')"
        ));
        assert!(got
            .contains("[page](https://www.wittgensteinnachlass.com/en/ts-237/#fac-Ts-237-92top)"));
        assert!(
            got.contains(r#"href="https://www.wittgensteinnachlass.com/en/ts-212/#iii-25-6-1""#)
        );
        assert!(got.ends_with("![](../graphics/1.svg)"));
        assert_eq!(
            site_links("[page](#29v-4)", "Ms-144", Path::new("md")),
            "[page](https://www.wittgensteinnachlass.com/ms-144/#29v-4)"
        );
        assert_eq!(
            site_links("[page](#29v-4) [PI](/w-pi/#ms-142-1.1)", "Ms-144", Path::new("../../genetic")),
            "[page](https://www.wittgensteinnachlass.com/genetic/ms-144/#29v-4) \
             [PI](https://www.wittgensteinnachlass.com/w-pi/#ms-142-1-1)"
        );
    }

    #[test]
    fn heading_attributes_are_read_and_removed() {
        let crossed = RemarkClasses { crossed: true, coded: false };
        assert_eq!(remark_classes("### a {.crossed}"), ("### a", crossed));
        assert_eq!(remark_classes("### a {.crossed lang=\"en\"}"), ("### a", crossed));
        assert_eq!(remark_classes("### a {lang=\"en\"}"), ("### a", RemarkClasses::default()));
        assert_eq!(remark_classes("### a {#x}"), ("### a {#x}", RemarkClasses::default()));
    }

    #[test]
    fn book_language_follows_the_markdown_directory() {
        let metadata = |dir: &str| front_matter("Title", "Author", Path::new(dir));
        assert!(metadata("../../md-en/").contains("\nlang: en\n"));
        assert!(metadata("../../md").contains("\nlang: de\n"));
    }

    #[test]
    fn a_genetic_text_has_its_own_name_and_explains_its_notation() {
        let (md, genetic) = (Path::new("../../md"), Path::new("../../genetic"));
        assert_eq!(book_name("Ms-101", md), "Ms-101");
        assert_eq!(book_name("Ms-101", genetic), "Ms-101-genetic");
        let editions = Path::new("../../site/data/editions.yaml");
        let text = "---\ntitle: \"Ms-101\"\n---\n\nEr ⟦könnte ⤳ möchte⟧.\n";
        assert_eq!(with_note(text, "Ms-101", md, editions), text);
        let book = with_note(text, "Ms-101", genetic, editions);
        assert!(book.contains("⟦a ⤳ b⟧") && book.contains(ABOUT));
        let book = display(&book, Path::new("../genetic_display.py")).unwrap();
        assert!(book.contains(
            r#"Er <span class="gm">⟦</span><span class="earlier">könnte</span> <span class="gm">⤳</span> möchte<span class="gm">⟧</span>."#
        ));
        assert!(display("", Path::new("missing.py")).is_err());
    }

    #[test]
    fn a_remark_mostly_in_code_is_marked_for_the_tint() {
        let marked = |text: &str| display(text, Path::new("../coded.py")).unwrap().replace(" title=\"In code\"", "");
        let coded = "### 1 {.coded}\n\n01.02.1914\n\nEins.\n\n";
        // The tint runs on to the next remark, but not across a date.
        assert_eq!(
            marked(&format!("{coded}### 2\n\n[Zwei Briefe von]{{.coded}} “Drury” & Francis. [Gut!]{{.coded}}\n\n{coded}")),
            "### 1 {.coded}\n\n01.02.1914\n\nEins.<span class=\"joined\"></span>\n\n### 2\n\n\
             <span class=\"coded fill\">Zwei Briefe von</span> <span class=\"clear\">“Drury”</span> & Francis. \
             <span class=\"coded fill\">Gut!</span><span class=\"rest\"></span>\n\n\
             ### 1 {.coded}\n\n01.02.1914\n\nEins.\n\n"
        );
        // Not more than half in code: only the passage has a tint.
        assert_eq!(marked("### 1\n\n[Eins]{.coded} zwei."), "### 1\n\n<span class=\"coded\">Eins</span> zwei.");
    }

    #[test]
    fn part_links_require_one_local_slug() {
        assert!(part_link("- [Other](https://example.org/)").is_none());
        assert!(part_link("- [Other](/en/work/part/)").is_none());
        assert!(part_link("- [Empty](/en//)").is_none());
    }
}
