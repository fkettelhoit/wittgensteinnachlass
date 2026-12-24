use crate::editions;
use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

pub struct PreparedMarkdown {
    pub title: String,
    pub content: String,
}

/// Check if a markdown file is an index file (has bullet-point links to parts).
pub fn is_index_file(raw: &str) -> bool {
    let mut past_details = false;
    let mut in_details = false;
    for line in raw.lines() {
        if line.contains("<details") {
            in_details = true;
        }
        if line.contains("</details>") {
            in_details = false;
            past_details = true;
            continue;
        }
        if in_details {
            continue;
        }
        if past_details && line.starts_with("- [") && line.contains("](/") {
            return true;
        }
    }
    false
}

/// Parse part slugs from an index file's bullet-point links.
/// Returns slugs like "w-rfm-1", "w-rfm-1-app-1", etc.
pub fn parse_index_parts(raw: &str) -> Vec<String> {
    raw.lines()
        .filter_map(editions::part_link)
        .map(|(_, slug)| slug.to_string())
        .collect()
}

/// Prepare a multi-part book from an index file and its part contents.
pub fn prepare_book(
    index_raw: &str,
    part_raws: &[String],
    author: &str,
    input: &Path,
) -> PreparedMarkdown {
    let link_re = Regex::new(LINK).unwrap();

    // Extract title from index file
    let mut title = String::new();
    for line in index_raw.lines() {
        if line.starts_with("# ") {
            title = line[2..].trim().to_string();
            break;
        }
    }

    let mut content = editions::front_matter(&title, author, input);

    for part_raw in part_raws {
        let (part_title, body) = extract_part(&link_re, part_raw);

        // Use the part suffix as chapter heading (after " – "), or the full title
        let chapter_heading = if let Some(pos) = part_title.find(" – ") {
            part_title[pos + " – ".len()..].to_string()
        } else {
            part_title
        };

        if !chapter_heading.is_empty() {
            content.push_str(&format!("## {}\n\n", chapter_heading));
        }
        content.push_str(&body);
        content.push_str("\n\n");
    }

    PreparedMarkdown { title, content }
}

/// A Markdown link: its text, and its URL without the optional title (`"Relocated from
/// here"` on a page that isn't the remark's own).
const LINK: &str = r#"\[([^\]\\]*(?:\\.[^\]\\]*)*)\]\(([^)\s]+)(?:\s+"[^"]*")?\)"#;

/// Prepare a single markdown file for PDF conversion via pandoc + weasyprint.
pub fn prepare(raw: &str, author: &str, input: &Path) -> PreparedMarkdown {
    let link_re = Regex::new(LINK).unwrap();

    let mut title = String::new();
    let mut body_lines: Vec<String> = Vec::new();
    let mut found_title = false;
    let mut in_details = false;

    for line in raw.lines() {
        if !found_title && line.starts_with("# ") {
            title = line[2..].trim().to_string();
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

        if let Some(html) = convert_h3(&link_re, line) {
            body_lines.push(html);
            continue;
        }

        body_lines.push(print_line(line));
    }

    // Remove leading empty lines
    while body_lines.first().map_or(false, |l| l.trim().is_empty()) {
        body_lines.remove(0);
    }

    // Keep the margin reference on the same page as the opening block.
    let body_lines = wrap_h3_with_next(&body_lines);

    let mut content = editions::front_matter(&title, author, input);

    for line in &body_lines {
        content.push_str(line);
        content.push('\n');
    }

    PreparedMarkdown { title, content }
}

/// Extract title and body from a part file (for book assembly).
fn extract_part(link_re: &Regex, raw: &str) -> (String, String) {
    let mut title = String::new();
    let mut body_lines: Vec<String> = Vec::new();
    let mut found_title = false;
    let mut in_details = false;

    for line in raw.lines() {
        if !found_title && line.starts_with("# ") {
            title = line[2..].trim().to_string();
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

        if let Some(html) = convert_h3(link_re, line) {
            body_lines.push(html);
            continue;
        }

        body_lines.push(print_line(line));
    }

    // Remove leading empty lines
    while body_lines.first().map_or(false, |l| l.trim().is_empty()) {
        body_lines.remove(0);
    }

    let body_lines = wrap_h3_with_next(&body_lines);
    let body = body_lines.join("\n");
    (title, body)
}

/// WeasyPrint can put the words before and after a mid-line float on top
/// of each other. Start its line with the figure, keeping it with its text.
fn print_line(line: &str) -> String {
    static FLOAT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#" <img ([^>]*style="[^"]*float:[^"]*"[^>]*>)"#).unwrap());
    let line = line.replace("../graphics/", "../graphics-cropped/");
    if line.contains("float:") {
        return FLOAT
            .replace_all(&line, "\n\n<img data-continuation=\"\" $1")
            .into_owned();
    }
    line
}

/// Keep the opening table or group of lines with its margin reference.
/// A closing div inside a table leaves the remaining rows outside the group.
/// Consecutive crossed-out remarks are wrapped together in a `crossed-run` div, so that the
/// lines behind them (template.rs) run on from one to the next. The text of a remark in code
/// is put in `coded` divs.
fn wrap_h3_with_next(lines: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut in_run = false;
    let mut i = 0;
    while i < lines.len() {
        if lines[i].starts_with("<h3") {
            let classes = lines[i].strip_prefix("<h3 class=\"").and_then(|h| h.split('"').next()).unwrap_or("");
            let has = |class| classes.split(' ').any(|c| c == class);
            let (crossed, coded) = (has("crossed"), has("coded"));
            if crossed != in_run {
                let tag = if crossed { "<div class=\"crossed-run\">" } else { "</div>" };
                out.extend([String::new(), tag.to_string(), String::new()]);
                in_run = crossed;
            }
            out.push("<div class=\"remark\">".to_string());
            out.push(lines[i].clone());
            out.push(String::new());
            i += 1;
            // Skip blank lines
            while i < lines.len() && lines[i].trim().is_empty() {
                out.push(lines[i].clone());
                i += 1;
            }
            let start = out.len();
            let table = lines.get(i).is_some_and(|s| s.starts_with("<table "));
            while i < lines.len() && !lines[i].starts_with("<h3") {
                let line = &lines[i];
                out.push(line.clone());
                i += 1;
                let complete = if table {
                    line.contains("</table>")
                } else {
                    !line.ends_with('\\')
                };
                if complete {
                    break;
                }
            }
            if coded {
                let opening = out.split_off(start);
                out.extend(editions::wrap_coded(&opening));
            }
            out.push(String::new());
            out.push("</div>".to_string());
            out.push(String::new());
            if coded {
                let end = lines[i..].iter().position(|l| l.starts_with("<h3")).map_or(lines.len(), |n| i + n);
                out.extend(editions::wrap_coded(&lines[i..end]));
                i = end;
            }
        } else {
            out.push(lines[i].clone());
            i += 1;
        }
    }
    if in_run {
        out.extend([String::new(), "</div>".to_string()]);
    }
    out
}

/// Extract markdown links `[text](url)` from `s`, unescaping `\[`/`\]` in the
/// link text.
fn collect_links(link_re: &Regex, s: &str) -> Vec<(String, String)> {
    link_re
        .captures_iter(s)
        .map(|cap| {
            let text = cap[1].replace("\\[", "[").replace("\\]", "]").replace("\\*", "*");
            let url = cap[2].to_string();
            (text, url)
        })
        .collect()
}

/// Render page references in order, even when a page has no scan.
fn push_fac_links(html: &mut String, fac_links: &[(String, String)]) {
    // Break joined labels such as 88middle87middle[2] between the pages.
    static JOIN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"([a-z])([0-9])").unwrap());
    let compact = fac_links
        .iter()
        .any(|(label, _)| label.chars().count() > 10);
    if compact {
        html.push_str("<span class=\"long-fac\">");
    }
    for (i, (text, url)) in fac_links.iter().enumerate() {
        if i > 0 {
            html.push_str("<br>");
        }
        let label = if compact {
            JOIN.replace_all(text, "$1&#8203;$2")
        } else {
            text.as_str().into()
        };
        if url.is_empty() {
            html.push_str(&label);
        } else {
            html.push_str(&format!("<a href=\"{}\">{}</a>", url, label));
        }
        if i < fac_links.len() - 1 {
            html.push_str("&nbsp;&amp;");
        }
    }
    if compact {
        html.push_str("</span>");
    }
}

/// The heading of a remark Wittgenstein crossed out as a whole (`### … {.crossed}`) or wrote
/// in code (`{.coded}`) keeps the class, for `wrap_h3_with_next`.
fn convert_h3(link_re: &Regex, line: &str) -> Option<String> {
    let (line, classes) = editions::remark_classes(line);
    let html = convert_page_h3(link_re, line)?;
    let class = match (classes.crossed, classes.coded) {
        (false, false) => return Some(html),
        (true, false) => "crossed",
        (false, true) => "coded",
        (true, true) => "crossed coded",
    };
    Some(html.replacen("<h3>", &format!("<h3 class=\"{class}\">"), 1))
}

fn convert_page_h3(link_re: &Regex, line: &str) -> Option<String> {
    if !line.starts_with("### ") {
        return None;
    }
    let rest = &line[4..];

    // Current format: optional work/doc links, then a facsimile span:
    //   ### [Ms-172](…) <span class="fac">[21\[1\]](…),[22\[1\]](…)</span> {#…}
    // The work/doc links precede the span; the comma-joined facsimile links sit
    // inside it. The trailing "{#…}" heading id (after </span>) is ignored, as
    // the PDF has no use for these anchors.
    const SPAN_OPEN: &str = "<span class=\"fac\">";
    if let Some(span_start) = rest.find(SPAN_OPEN) {
        let prefix = &rest[..span_start];
        let after = &rest[span_start + SPAN_OPEN.len()..];
        let (fac_part, suffix) = after.split_once("</span>").unwrap_or((after, ""));

        // A supplementary scan can precede or follow the canonical page label.
        // Preserve the order of the scans and keep work titles on their own line.
        let (mut fac_links, prefix_links): (Vec<_>, Vec<_>) = collect_links(link_re, prefix)
            .into_iter()
            .partition(|(_, url)| url.ends_with(".webp"));
        // The parser emits a plain label wherever no page image is available.
        // Keeping only links would drop that page from a mixed reference.
        fac_links.extend(
            fac_part
                .split(',')
                .map(str::trim)
                .filter(|page| !page.is_empty())
                .map(|page| {
                    let (text, url) = match link_re.captures(page) {
                        Some(link) => (link[1].to_string(), link[2].to_string()),
                        None => (page.to_string(), String::new()),
                    };
                    (text.replace("\\[", "[").replace("\\]", "]"), url)
                }),
        );
        fac_links.extend(
            collect_links(link_re, suffix)
                .into_iter()
                .filter(|(_, url)| url.ends_with(".webp")),
        );

        if prefix_links.is_empty() && fac_links.is_empty() {
            return None;
        }

        let mut html = String::from("<h3>");
        // Work/doc links, comma-separated (matching the source markdown).
        for (i, (text, url)) in prefix_links.iter().enumerate() {
            if i > 0 {
                html.push_str(", ");
            }
            html.push_str(&format!("<a href=\"{}\">{}</a>", url, text));
        }
        // The doc/work title gets its own line above the facsimile pages (a
        // line break, never an ampersand — ampersands only join pages).
        if !prefix_links.is_empty() && !fac_links.is_empty() {
            html.push_str("<br>");
        }
        push_fac_links(&mut html, &fac_links);
        html.push_str("</h3>");
        return Some(html);
    }

    // Fallback: a heading that is just facsimile links, no span.
    let links = collect_links(link_re, rest);
    if links.is_empty() {
        return None;
    }

    let mut html = String::from("<h3>");
    push_fac_links(&mut html, &links);
    html.push_str("</h3>");
    Some(html)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consecutive_crossed_out_remarks_are_wrapped_together() {
        let re = link_re();
        let h3 = convert_h3(&re, r#"### <span class="fac">[1\[1\]](https://cdn/Ms-155/1.webp)</span> {.crossed}"#).unwrap();
        assert_eq!(
            h3,
            r#"<h3 class="crossed"><a href="https://cdn/Ms-155/1.webp">1[1]</a></h3>"#
        );
        let h3 = h3.as_str();
        let lines: Vec<String> = [
            "<h3>1</h3>", "", "Before.", h3, "", "First.", "", "Second.", h3, "", "Third.",
            "<h3>2</h3>", "", "Next.", h3, "", "Last.",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let out = wrap_h3_with_next(&lines).join("\n");
        let runs: Vec<&str> = out.split("<div class=\"crossed-run\">").collect();
        assert_eq!(runs.len(), 3);
        assert!(runs[0].contains("Before."));
        let (run, rest) = runs[1].split_once("<h3>2</h3>").unwrap();
        assert!(["First.", "Second.", "Third."].iter().all(|s| run.contains(s)));
        assert!(run.trim_end().ends_with("</div>\n\n<div class=\"remark\">"));
        assert!(rest.contains("Next.") && !rest.contains("crossed"));
        assert!(runs[2].contains("Last.") && runs[2].ends_with("</div>"));
        assert_eq!(out.matches("<div").count(), out.matches("</div>").count());
    }

    #[test]
    fn a_remark_in_code_is_wrapped_after_its_date() {
        let re = link_re();
        let h3 = convert_h3(&re, r#"### <span class="fac">[1\[1\]](1.webp)</span> {.crossed .coded}"#).unwrap();
        let lines = [&h3, "", "10.08.1914", "", "First.", "", "Second.", "", "<h3>2</h3>", "", "Third."];
        let out = wrap_h3_with_next(&lines.map(String::from));
        let out = out.join(" ").split_whitespace().collect::<Vec<_>>().join(" ");
        assert_eq!(
            out,
            r#"<div class="crossed-run"> <div class="remark"> <h3 class="crossed coded"><a href="1.webp">1[1]</a></h3> 10.08.1914 </div> <div class="coded"> First. Second. </div> </div> <div class="remark"> <h3>2</h3> Third. </div>"#
        );
        // Without a date, the text beside the page reference is in code already.
        let lines = [&h3, "", "First.", "", "Second."];
        let out = wrap_h3_with_next(&lines.map(String::from)).join("\n");
        assert_eq!(out.matches("<div class=\"coded\">").count(), 2);
        assert_eq!(out.matches("<div").count(), out.matches("</div>").count());
    }

    #[test]
    fn only_a_mid_line_float_starts_a_new_line() {
        let inline = r#"<img src="../graphics/1.svg" style="width:2em">"#;
        let figure = r#"<img src="../graphics/2.svg" style="float:right">"#;
        let line = format!("Look {inline} here. {figure} Next.");
        let cropped = line.replace("../graphics/", "../graphics-cropped/");
        assert_eq!(
            print_line(&line),
            cropped.replace("here. <img", "here.\n\n<img data-continuation=\"\"")
        );
        assert_eq!(print_line(figure), figure.replace("../graphics/", "../graphics-cropped/"));
    }

    #[test]
    fn opening_table_and_broken_lines_stay_inside_the_remark() {
        let lines = [
            "<h3>1</h3>",
            "",
            r#"<table class="correspondence-table">"#,
            "<tr><td>",
            "",
            "_a_",
            "",
            "</td></tr>",
            "</table>",
            "<h3>2</h3>",
            "<s>first\\",
            "second</s>",
            "",
            "New paragraph",
        ]
        .map(String::from);
        let html = wrap_h3_with_next(&lines).join("\n");
        assert!(html.contains("</table>\n\n</div>"));
        assert!(html.contains("<s>first\\\nsecond</s>\n\n</div>"));
        assert!(html.ends_with("New paragraph"));
    }

    #[test]
    fn supplementary_scans_keep_their_order_in_the_margin() {
        let line =
            r#"### [Work](/w/) [7](7.webp) <span class="fac">8\[1\]</span> [9](9.webp) {#8-1}"#;
        assert_eq!(
            convert_h3(&link_re(), line).unwrap(),
            r#"<h3><a href="/w/">Work</a><br><a href="7.webp">7</a>&nbsp;&amp;<br>8[1]&nbsp;&amp;<br><a href="9.webp">9</a></h3>"#
        );
    }

    #[test]
    fn both_editions_assemble_parts_in_index_order() {
        for prefix in ["", "en/"] {
            let index = format!(
                "# Work\n\n<details>\n</details>\n\n- [I](/{prefix}w-lw-1/)\n- [II](/{prefix}w-lw-2-ms-169/)"
            );
            assert!(is_index_file(&index));
            assert_eq!(parse_index_parts(&index), ["w-lw-1", "w-lw-2-ms-169"]);
        }
    }

    fn link_re() -> Regex {
        Regex::new(LINK).unwrap()
    }

    #[test]
    fn doc_link_and_single_facsimile_have_no_ampersand() {
        let re = link_re();
        let line = r#"### [Ms-172](/ms-172/#21.1) <span class="fac">[21\[1\]](https://cdn/Ms-172/21.webp)</span> {#ms-172-211}"#;
        let html = convert_h3(&re, line).unwrap();
        assert_eq!(
            html,
            r#"<h3><a href="/ms-172/#21.1">Ms-172</a><br><a href="https://cdn/Ms-172/21.webp">21[1]</a></h3>"#
        );
        assert!(!html.contains("&amp;"));
    }

    #[test]
    fn multiple_facsimiles_are_joined_by_ampersand() {
        let re = link_re();
        let line = r#"### [Ms-172](/ms-172/#21.5+22.1) <span class="fac">[21\[5\]](https://cdn/Ms-172/21.webp),[22\[1\]](https://cdn/Ms-172/22.webp)</span> {#ms-172-215221}"#;
        let html = convert_h3(&re, line).unwrap();
        // Exactly one ampersand, between the two facsimile pages.
        assert_eq!(html.matches("&amp;").count(), 1);
        assert!(html.contains(r#">21[5]</a>&nbsp;&amp;<br><a "#));
    }

    #[test]
    fn long_references_keep_unlinked_pages_in_the_margin() {
        let re = link_re();
        let line = r#"### <span class="fac">XVIII-127-2\[1\],[XVIII-127-3\[1\]](3.webp)</span>"#;
        let html = convert_h3(&re, line).unwrap();
        assert_eq!(
            html,
            r#"<h3><span class="long-fac">XVIII-127-2[1]&nbsp;&amp;<br><a href="3.webp">XVIII-127-3[1]</a></span></h3>"#
        );
        assert_eq!(
            convert_h3(&re, r#"### <span class="fac">109v\[1\]</span>"#).unwrap(),
            "<h3>109v[1]</h3>"
        );
        let joined = r#"### <span class="fac">[88middle87middle\[2\]](page.webp)</span>"#;
        assert!(convert_h3(&re, joined)
            .unwrap()
            .contains("88middle&#8203;87middle[2]"));
    }

    #[test]
    fn pages_that_are_not_the_remarks_own_follow_with_their_asterisk() {
        let re = link_re();
        let line = r#"### <span class="fac">[5\[1\]](5.webp)</span> [2\[3\]\*](2.webp "Relocated from here")"#;
        assert_eq!(
            convert_h3(&re, line).unwrap(),
            r#"<h3><a href="5.webp">5[1]</a>&nbsp;&amp;<br><a href="2.webp">2[3]*</a></h3>"#
        );
    }

    #[test]
    fn facsimile_only_heading_has_no_prefix() {
        let re = link_re();
        let line = r#"### <span class="fac">[1\[1\]](https://cdn/Ms-172/1.webp)</span> {#11}"#;
        let html = convert_h3(&re, line).unwrap();
        assert_eq!(
            html,
            r#"<h3><a href="https://cdn/Ms-172/1.webp">1[1]</a></h3>"#
        );
    }
}
