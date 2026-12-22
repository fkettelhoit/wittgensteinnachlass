use crate::editions;
use regex::Regex;
use std::path::Path;

pub struct PreparedMarkdown {
    pub title: String,
    pub content: String,
}

pub struct Part {
    pub chapter_name: String,
    pub slug: String,
}

/// Check if a markdown file is a parent work (just links to parts).
/// Returns the title and list of parts if so.
pub fn detect_parent(raw: &str) -> Option<(String, Vec<Part>)> {
    let mut title = String::new();
    let mut parts = Vec::new();
    let mut in_details = false;

    for line in raw.lines() {
        if title.is_empty() && line.starts_with("# ") {
            title = line[2..].trim().to_string();
            continue;
        }
        if line.contains("<details") {
            in_details = true;
            continue;
        }
        if line.contains("</details>") {
            in_details = false;
            continue;
        }
        if in_details || line.trim().is_empty() {
            continue;
        }
        if let Some((link_text, slug)) = editions::part_link(line) {
            // Extract chapter name: everything after " – " in the link text,
            // or the full text if there's no separator
            let chapter_name = link_text
                .split_once(" – ")
                .map_or(link_text, |(_, name)| name);
            parts.push(Part {
                chapter_name: chapter_name.to_string(),
                slug: slug.to_string(),
            });
        } else {
            // Non-empty, non-link, non-details line — not a parent file
            return None;
        }
    }

    if parts.len() >= 2 {
        Some((title, parts))
    } else {
        None
    }
}

/// Convert a slug like "w-rfm-1-app-1" to a filename by finding a case-insensitive
/// match in the input directory.
pub fn slug_to_filename(slug: &str, input_dir: &Path) -> Option<String> {
    let target = slug.to_lowercase();
    if let Ok(entries) = std::fs::read_dir(input_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".md") {
                let stem = name.trim_end_matches(".md").to_lowercase();
                if stem == target {
                    return Some(name);
                }
            }
        }
    }
    None
}

/// Prepare a single part's body (no frontmatter, no title heading).
/// Returns the body lines as a string.
/// A remark Wittgenstein crossed out as a whole (`### … {.crossed}`) is wrapped in a
/// `crossed` div, shown muted, and labelled, as the ebook has no page references.
pub fn prepare_body(raw: &str) -> String {
    let mut body_lines: Vec<&str> = Vec::new();
    let mut found_title = false;
    let mut in_details = false;
    let mut in_crossed = false;

    for line in raw.lines() {
        if !found_title && line.starts_with("# ") {
            found_title = true;
            continue;
        }

        if line.contains("<details") {
            in_details = true;
            continue;
        }
        if line.contains("</details>") {
            in_details = false;
            continue;
        }
        if in_details {
            continue;
        }

        // A page reference can start with a work link or with the facsimile
        // span itself. Treat both alike, including pages without a scan.
        if line.starts_with("### [") || line.starts_with("### <span class=\"fac\">") {
            if in_crossed {
                body_lines.extend(["", "</div>", ""]);
            }
            in_crossed = line.ends_with(" {.crossed}");
            if in_crossed {
                body_lines.extend([
                    "",
                    "<div class=\"crossed\">",
                    "",
                    "<p class=\"crossed-label\">crossed out</p>",
                    "",
                ]);
            }
            continue;
        }

        body_lines.push(line);
    }
    if in_crossed {
        body_lines.extend(["", "</div>"]);
    }

    // Remove leading empty lines
    while body_lines.first().map_or(false, |l| l.trim().is_empty()) {
        body_lines.remove(0);
    }

    let mut content = String::new();
    for line in &body_lines {
        content.push_str(&line.replace("../graphics/", "../graphics-cropped/"));
        content.push('\n');
    }
    close_void_tags(&content)
}

/// EPUB content documents are XHTML, but pandoc copies the raw HTML of the sources into them
/// as-is, so an HTML-style void tag makes a chapter malformed XML, which strict readers (e.g.
/// Apple Books) refuse to open.
///
/// Void tags: `<img …>` / `<br>` must be written `<… />`. An `<img>` with an empty `alt`
/// becomes a pandoc image instead, because pandoc re-serializes raw `<img>` tags (to
/// rewrite their `src` into the EPUB) and minimizes `alt=""` to a bare `alt`, which is
/// not XML either. Pandoc writes its own images with a proper `alt=""`.
fn close_void_tags(content: &str) -> String {
    let void_re = Regex::new(r"<(img|br|hr|wbr)\b([^>]*?)\s*/?>").unwrap();
    let attr_re = Regex::new(r#"([\w-]+)="([^"]*)""#).unwrap();
    void_re
        .replace_all(content, |caps: &regex::Captures| {
            let (tag, attrs) = (&caps[1], &caps[2]);
            if tag == "img" && attrs.contains(r#"alt="""#) {
                let mut src = "";
                let mut pandoc_attrs: Vec<String> = Vec::new();
                for a in attr_re.captures_iter(attrs) {
                    let (key, value) = (a.get(1).unwrap().as_str(), a.get(2).unwrap().as_str());
                    match key {
                        "src" => src = value,
                        "alt" => {}
                        "class" => pandoc_attrs.extend(value.split_whitespace().map(|c| format!(".{c}"))),
                        _ => pandoc_attrs.push(format!(r#"{key}="{value}""#)),
                    }
                }
                format!("![](<{}>){{{}}}", src, pandoc_attrs.join(" "))
            } else {
                format!("<{tag}{attrs} />")
            }
        })
        .into_owned()
}

/// Prepare a merged multi-part work for pandoc EPUB conversion.
pub fn prepare_merged(
    title: &str,
    parts: &[(String, String)],
    author: &str,
    input: &Path,
) -> PreparedMarkdown {
    let mut content = editions::front_matter(title, author, input);

    for (chapter_name, body) in parts {
        content.push_str(&format!("# {}\n\n", chapter_name));
        content.push_str(body);
        content.push('\n');
    }

    PreparedMarkdown {
        title: title.to_string(),
        content,
    }
}

/// Prepare a markdown file for pandoc EPUB conversion.
/// Adds YAML frontmatter, strips details blocks and page-ref headings.
pub fn prepare(raw: &str, author: &str, input: &Path) -> PreparedMarkdown {
    // Extract title from first "# " line
    let mut title = String::new();
    for line in raw.lines() {
        if line.starts_with("# ") {
            title = line[2..].trim().to_string();
            break;
        }
    }

    let body = prepare_body(raw);

    let mut content = editions::front_matter(&title, author, input);
    content.push_str(&body);

    PreparedMarkdown { title, content }
}

/// Make the title heading that pandoc's EPUB writer would insert explicit. When the body
/// (after the YAML front matter) doesn't start with a heading, as when an edition note comes
/// first, pandoc inserts an h1 with the title, but gives it the title's identifier without
/// deduplicating it against the document's own: in W-PR, whose first section is also called
/// "Philosophische Bemerkungen", both get id="philosophische-bemerkungen" (invalid EPUB).
/// Written out, it's an ordinary heading whose identifier the markdown reader deduplicates.
pub fn with_title_heading(content: &str, title: &str) -> String {
    let split = content
        .strip_prefix("---\n")
        .and_then(|rest| rest.find("\n---\n"))
        .map_or(0, |end| 4 + end + "\n---\n".len());
    let (front, body) = content.split_at(split);
    let body = body.trim_start_matches('\n');
    if body.starts_with('#') {
        return content.to_string();
    }
    format!("{front}\n# {title} {{.unnumbered}}\n\n{body}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_headings_are_omitted_with_or_without_a_work_link() {
        let raw = r#"# Notebook

### [PT](/w-pt/) <span class="fac">[1\[1\]](1.webp)</span>

First.

### <span class="fac">2\[1\],[3\[1\]](3.webp)</span>

Second."#;
        let body = prepare_body(raw);
        assert_eq!(
            body.split_whitespace().collect::<Vec<_>>(),
            ["First.", "Second."]
        );
    }

    #[test]
    fn a_crossed_out_remark_is_wrapped_and_labelled() {
        let raw = "# Notebook\n\n### <span class=\"fac\">[1\\[1\\]](1.webp)</span> {.crossed}\n\nFirst.\n\n### <span class=\"fac\">[2\\[1\\]](2.webp)</span>\n\nSecond.";
        let body = prepare_body(raw);
        let (crossed, rest) = body.split_once("</div>").unwrap();
        assert!(crossed.contains("<div class=\"crossed\">"));
        assert!(crossed.contains("crossed out"));
        assert!(crossed.contains("First."));
        assert!(rest.contains("Second.") && !rest.contains("crossed"));
    }

    #[test]
    fn both_editions_recognise_the_same_chapters() {
        for prefix in ["", "en/"] {
            let index = format!(
                "# Work\n\n- [Work – I](/{prefix}w-lw-1/)\n- [Work – II MS 169](/{prefix}w-lw-2-ms-169/)"
            );
            let (_, parts) = detect_parent(&index).unwrap();
            assert_eq!(parts.len(), 2);
            assert_eq!(parts[0].slug, "w-lw-1");
            assert_eq!(parts[1].slug, "w-lw-2-ms-169");
            assert_eq!(parts[1].chapter_name, "II MS 169");
        }
    }
}
