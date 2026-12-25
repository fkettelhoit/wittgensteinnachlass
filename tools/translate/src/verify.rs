use crate::common::*;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// Load the ignore-words list (one word per line, # comments, blank lines ok).
fn load_ignore_words(tool_dir: &Path) -> HashSet<String> {
    let path = tool_dir.join("ignore-words.txt");
    let mut set = HashSet::new();
    if let Ok(content) = fs::read_to_string(&path) {
        for line in content.lines() {
            let trimmed = line.trim();
            if !trimmed.is_empty() && !trimmed.starts_with('#') {
                set.insert(trimmed.to_lowercase());
            }
        }
    }
    set
}

/// Load the per-remark allowed words (`allow-words.txt`): German words that may stay in the
/// English of one specific remark, e.g. a German word the remark discusses. One remark per
/// line, `<file>:<remark id> word word …`; # comments and blank lines ok.
fn load_allow_words(tool_dir: &Path) -> HashMap<String, HashSet<String>> {
    let path = tool_dir.join("allow-words.txt");
    let mut map: HashMap<String, HashSet<String>> = HashMap::new();
    if let Ok(content) = fs::read_to_string(&path) {
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let mut parts = trimmed.split_whitespace();
            if let Some(key) = parts.next() {
                map.entry(key.to_string())
                    .or_default()
                    .extend(parts.map(|w| w.to_lowercase()));
            }
        }
    }
    map
}

/// Keep the global word list separate: only explicit per-remark exceptions
/// also exempt German characters from the untranslated-text check.
pub struct WordExceptions {
    global: HashSet<String>,
    by_remark: HashMap<String, HashSet<String>>,
}

impl WordExceptions {
    pub fn load(tool_dir: &Path) -> Self {
        Self {
            global: load_ignore_words(tool_dir),
            by_remark: load_allow_words(tool_dir),
        }
    }
}

/// Extract words from plain text, lowercased, with minimum length.
fn extract_words(text: &str) -> HashSet<String> {
    static WORD: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"[a-zA-ZäöüÄÖÜß]+").unwrap());
    WORD.find_iter(text)
        .map(|m| m.as_str().to_lowercase())
        .filter(|w| w.len() >= 4)
        .collect()
}

/// Check if any words from the German original appear in the English translation.
fn check_german_words(
    de_text: &str,
    en_text: &str,
    ignored: &HashSet<String>,
    allowed: Option<&HashSet<String>>,
) -> Vec<String> {
    let de_words = extract_words(de_text);
    let en_words = extract_words(en_text);
    let mut found: Vec<String> = de_words
        .intersection(&en_words)
        .filter(|w| !ignored.contains(w.as_str()) && !allowed.is_some_and(|set| set.contains(w.as_str())))
        .cloned()
        .collect();
    found.sort();
    found
}

pub struct VerifyArgs {
    pub input: PathBuf,
    pub translated: PathBuf,
    pub emphasis_tolerance: usize,
}

pub struct Issue {
    pub file: String,
    pub remark_id: String,
    pub check: &'static str,
    pub description: String,
}

// Reuse the same patterns for every remark in both languages.
static MATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(MATH_PATTERN).unwrap());
static HTML: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"</?[a-zA-Z][a-zA-Z0-9:-]*(?:\s[^<>]*)?\s*/?>").unwrap());

/// Extract all math blocks (rendered LaTeX images, inline graphics) from text.
fn extract_math_blocks(text: &str) -> Vec<String> {
    MATH.find_iter(text).map(|m| m.as_str().to_string()).collect()
}

/// Extract all HTML tags (excluding math) from text.
fn extract_html_tags(text: &str) -> Vec<String> {
    let no_math = MATH.replace_all(text, "");
    HTML.find_iter(&no_math)
        .map(|m| m.as_str().to_string())
        .collect()
}

const DOUBT: &str = "<span class=\"doubt\">";

/// The HTML tags without doubt marks (`<span class="doubt">` and its closing tag),
/// and the number of doubt marks. A translation may have no word for a doubtful one.
fn split_doubt_tags(tags: Vec<String>) -> (Vec<String>, usize) {
    let (mut kept, mut open, mut doubts) = (vec![], vec![], 0);
    for tag in tags {
        if tag == DOUBT {
            open.push(true);
            doubts += 1;
        } else if tag.starts_with("<span") {
            open.push(false);
            kept.push(tag);
        } else if tag == "</span>" && open.pop() == Some(true) {
        } else {
            kept.push(tag);
        }
    }
    (kept, doubts)
}

/// Extract all image references from text.
fn extract_images(text: &str) -> Vec<String> {
    static DRAWING: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"!\[[^\]]*\]\([^)]+\)").unwrap()
    });
    DRAWING.find_iter(text).map(|m| m.as_str().to_string()).collect()
}

/// The remarks that the references in a text lead to (`[→ 386](/ts-228/#96.5)`).
fn extract_references(text: &str) -> Vec<String> {
    static REFERENCE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\]\((/[^)\s]*#[^)\s]*)").unwrap());
    REFERENCE.captures_iter(text).map(|c| c[1].to_string()).collect()
}

/// Strip all markup/formatting, leaving only natural language text.
fn plain_text(text: &str) -> String {
    let text = crate::coded::plain(text);
    let no_images = crate::images::without_images(&text);
    let no_html = HTML.replace_all(&no_images, "");
    // Keep the label of an ordinary link, excluding the URL.
    static LINK: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\[((?:\\.|\[[^\[\]\n]*\]|[^\[\]\\\n])*)\]\([^)\n]*\)").unwrap());
    LINK.replace_all(&no_html, "$1")
        .replace('_', "")
        .replace('*', "")
        .replace(['(', ')'], " ")
}

/// Check for undirected (straight) double quotes in prose (ignoring HTML tags and math).
fn check_quotes(text: &str) -> Vec<String> {
    static TAG: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"<[^>]+>").unwrap());
    let mut hits = Vec::new();
    // Without the marks of the passages in another language (`{lang="la"}`).
    for (i, line) in crate::coded::plain(text).lines().enumerate() {
        let no_math = MATH.replace_all(line, "");
        let no_tags = TAG.replace_all(&no_math, "");
        if no_tags.contains('"') {
            let context: String = line.chars().take(80).collect();
            hits.push(format!("line {}: {}", i + 1, context));
        }
    }
    hits
}

/// Count German-specific characters.
fn german_char_count(text: &str, allowed: Option<&HashSet<String>>) -> usize {
    // Include even one-letter examples such as ß, unlike extract_words.
    text.split(|c: char| !c.is_alphabetic())
        .filter(|word| !allowed.is_some_and(|set| set.contains(&word.to_lowercase())))
        .flat_map(str::chars)
        .filter(|c| matches!(*c, 'ä' | 'ö' | 'ü' | 'Ä' | 'Ö' | 'Ü' | 'ß'))
        .count()
}

pub fn verify_remark(
    file_name: &str,
    _idx: usize,
    remark_id: &str,
    german: &Remark,
    english: &Remark,
    issues: &mut Vec<Issue>,
    emphasis_tolerance: usize,
    exceptions: &WordExceptions,
) {
    let de_body = &german.body;
    let en_body = &english.body;

    // 1. Structural check — math blocks must be identical
    let de_math = extract_math_blocks(de_body);
    let en_math = extract_math_blocks(en_body);
    if de_math.len() != en_math.len() {
        issues.push(Issue {
            file: file_name.to_string(),
            remark_id: remark_id.to_string(),
            check: "structure",
            description: format!(
                "Math block count mismatch: DE has {}, EN has {}",
                de_math.len(),
                en_math.len()
            ),
        });
    } else {
        for (i, (de_m, en_m)) in de_math.iter().zip(en_math.iter()).enumerate() {
            if de_m != en_m {
                issues.push(Issue {
                    file: file_name.to_string(),
                    remark_id: remark_id.to_string(),
                    check: "structure",
                    description: format!("Math block {} differs between DE and EN", i + 1),
                });
            }
        }
    }

    // Structural check — HTML tags (outside math) must match
    let (de_tags, de_doubts) = split_doubt_tags(extract_html_tags(de_body));
    let (en_tags, en_doubts) = split_doubt_tags(extract_html_tags(en_body));
    if en_doubts > de_doubts {
        issues.push(Issue {
            file: file_name.to_string(),
            remark_id: remark_id.to_string(),
            check: "structure",
            description: format!("{en_doubts} doubt marks in EN, only {de_doubts} in DE"),
        });
    }
    if de_tags != en_tags {
        issues.push(Issue {
            file: file_name.to_string(),
            remark_id: remark_id.to_string(),
            check: "structure",
            description: format!("HTML tags differ: DE {:?} vs EN {:?}", de_tags, en_tags),
        });
    }

    // Structural check — gaps the typist left for handwritten additions (␣) are copied
    let (de_gaps, en_gaps) = (de_body.matches('␣').count(), en_body.matches('␣').count());
    if de_gaps != en_gaps {
        issues.push(Issue {
            file: file_name.to_string(),
            remark_id: remark_id.to_string(),
            check: "structure",
            description: format!("Gap (␣) count mismatch: DE has {de_gaps}, EN has {en_gaps}"),
        });
    }

    // Structural check — image references must be identical
    let de_imgs = extract_images(de_body);
    let en_imgs = extract_images(en_body);
    if de_imgs != en_imgs {
        issues.push(Issue {
            file: file_name.to_string(),
            remark_id: remark_id.to_string(),
            check: "structure",
            description: format!(
                "Image references differ: DE has {}, EN has {}",
                de_imgs.len(),
                en_imgs.len()
            ),
        });
    }

    // Structural check — references must lead to the same remarks, in any order
    let (mut de_refs, mut en_refs) = (extract_references(de_body), extract_references(en_body));
    de_refs.sort();
    en_refs.sort();
    if de_refs != en_refs {
        issues.push(Issue {
            file: file_name.to_string(),
            remark_id: remark_id.to_string(),
            check: "structure",
            description: format!("References to other remarks differ: DE {de_refs:?} vs EN {en_refs:?}"),
        });
    }

    // 2. Emphasis marker check — single (_ or *…*) counts within tolerance, ** exact
    let (de_underscores, de_asterisks) = crate::common::emphasis_counts(de_body);
    let (en_underscores, en_asterisks) = crate::common::emphasis_counts(en_body);
    let us_diff = (de_underscores as isize - en_underscores as isize).unsigned_abs();
    if us_diff > emphasis_tolerance {
        issues.push(Issue {
            file: file_name.to_string(),
            remark_id: remark_id.to_string(),
            check: "emphasis",
            description: format!(
                "Single emphasis (_/*) count mismatch: DE has {}, EN has {}",
                de_underscores, en_underscores
            ),
        });
    }
    if de_asterisks != en_asterisks {
        issues.push(Issue {
            file: file_name.to_string(),
            remark_id: remark_id.to_string(),
            check: "emphasis",
            description: format!(
                "Bold (**) count mismatch: DE has {}, EN has {}",
                de_asterisks, en_asterisks
            ),
        });
    }

    // 3. Quotation mark check — no straight double quotes in English
    for hit in check_quotes(en_body) {
        issues.push(Issue {
            file: file_name.to_string(),
            remark_id: remark_id.to_string(),
            check: "quotes",
            description: format!("Undirected double quote: {}", hit),
        });
    }

    // 5. Length ratio
    let de_plain = plain_text(de_body);
    let en_plain = plain_text(en_body);
    let de_len = de_plain.trim().len();
    let en_len = en_plain.trim().len();
    if de_len > 20 {
        let ratio = en_len as f64 / de_len as f64;
        if ratio < 0.3 {
            issues.push(Issue {
                file: file_name.to_string(),
                remark_id: remark_id.to_string(),
                check: "length",
                description: format!(
                    "Possible truncation: ratio {:.2} (DE {} chars, EN {} chars)",
                    ratio, de_len, en_len
                ),
            });
        } else if ratio > 2.0 {
            issues.push(Issue {
                file: file_name.to_string(),
                remark_id: remark_id.to_string(),
                check: "length",
                description: format!(
                    "Possible hallucination: ratio {:.2} (DE {} chars, EN {} chars)",
                    ratio, de_len, en_len
                ),
            });
        }
    }

    // 6. Untranslated detection
    // Already-verified markup can contain source-language labels in alt text.
    let allowed = exceptions.by_remark.get(&format!("{file_name}:{remark_id}"));
    let gc = german_char_count(&en_plain, allowed);
    if gc > 3 {
        issues.push(Issue {
            file: file_name.to_string(),
            remark_id: remark_id.to_string(),
            check: "untranslated",
            description: format!(
                "English contains {} German-specific characters (ä/ö/ü/ß)",
                gc
            ),
        });
    }

    // 7. German words in English — flag any German words that appear verbatim
    let german_words = check_german_words(&de_plain, &en_plain, &exceptions.global, allowed);
    if !german_words.is_empty() {
        issues.push(Issue {
            file: file_name.to_string(),
            remark_id: remark_id.to_string(),
            check: "german_words",
            description: format!(
                "English contains {} word(s) from German original: {}",
                german_words.len(),
                german_words.join(", ")
            ),
        });
    }
}

pub fn run(args: &VerifyArgs) -> Vec<Issue> {
    if !args.input.is_dir() {
        eprintln!("Input directory does not exist: {}", args.input.display());
        std::process::exit(1);
    }
    if !args.translated.is_dir() {
        eprintln!(
            "Translated directory does not exist: {}",
            args.translated.display()
        );
        std::process::exit(1);
    }

    // Collect translated files: .md and .md.partial, skip W-* and index
    let mut files: Vec<(String, std::path::PathBuf)> = Vec::new();
    for entry in fs::read_dir(&args.translated).expect("Failed to read translated dir") {
        let entry = entry.unwrap();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with("W-") || name == "index.md" {
            continue;
        }
        if name.ends_with(".md") {
            files.push((name, entry.path()));
        } else if name.ends_with(".md.partial") {
            // Use the base .md name for matching against the German original
            let base_name = name.replace(".partial", "");
            files.push((base_name, entry.path()));
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let mut all_issues: Vec<Issue> = Vec::new();
    let exceptions = WordExceptions::load(Path::new("."));
    let images = crate::images::Images::load(&args.input);
    for problem in images.check_files(&args.input, &args.translated) {
        all_issues.push(Issue {
            file: "images".into(),
            remark_id: String::new(),
            check: "image",
            description: problem,
        });
    }

    for (base_name, en_path) in &files {
        let de_path = args.input.join(base_name);
        if !de_path.exists() {
            eprintln!("Skipping {} (no German original found)", base_name);
            continue;
        }

        let de_content = images.read(&de_path);
        let en_content = fs::read_to_string(en_path).expect("Failed to read English file");

        let (_, de_remarks) = parse_document(&de_content);
        let (_, en_remarks) = parse_document(&en_content);

        let is_partial = en_path.to_string_lossy().ends_with(".partial");
        let suffix = if de_remarks.len() != en_remarks.len() {
            format!(" ({}/{} remarks)", en_remarks.len(), de_remarks.len())
        } else if is_partial {
            format!(" (partial, {}/{} remarks)", en_remarks.len(), de_remarks.len())
        } else {
            String::new()
        };
        eprintln!("Checking {}{}", base_name, suffix);

        let skip_remarks = load_skip_remarks(std::path::Path::new("."));
        // Some source remarks share an anchor. Exact heading alignment lets us verify them
        // in order instead of comparing each with the last English remark at that anchor.
        let aligned = de_remarks.len() == en_remarks.len()
            && de_remarks.iter().zip(&en_remarks).all(|(de, en)| de.heading == en.heading);
        let en_by_anchor: std::collections::HashMap<String, &Remark> = en_remarks
            .iter()
            .map(|r| (anchor_from_doc_heading(&r.heading), r))
            .collect();
        for (i, de) in de_remarks.iter().enumerate() {
            let remark_id = anchor_from_doc_heading(&de.heading);
            if should_skip_remark(&skip_remarks, base_name, &remark_id) {
                continue;
            }
            let translated = if aligned { en_remarks.get(i) } else { en_by_anchor.get(&remark_id).copied() };
            let Some(en) = translated else {
                continue; // New remark not yet translated
            };
            verify_remark(base_name, i, &remark_id, de, en, &mut all_issues, args.emphasis_tolerance, &exceptions);
        }
    }

    // Report
    if all_issues.is_empty() {
        eprintln!("No issues found.");
    } else {
        for issue in &all_issues {
            println!(
                "{}:{} [{}] {}",
                issue.file, issue.remark_id, issue.check, issue.description
            );
        }
        eprintln!(
            "\n{} issue(s) found across {} file(s).",
            all_issues.len(),
            all_issues
                .iter()
                .map(|i| &i.file)
                .collect::<HashSet<_>>()
                .len()
        );
    }

    all_issues
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_paths_and_formula_labels_are_excluded_from_prose() {
        let body = r#"a![](../graphics/113,37r-circles.svg)b<img class="math" src="../math/a.svg" alt="Schmerzen">[c](https://example.test/)"#;
        assert_eq!(plain_text(body), "a b c");
        assert_eq!(plain_text("[→ 77](/ts-228/#21.2) [→ [S. 87]](/ms-124/#86.2)"), "→ 77 → [S. 87]");
    }

    #[test]
    fn references_lead_to_the_same_remarks_in_both_languages() {
        let exceptions = WordExceptions { global: HashSet::new(), by_remark: HashMap::new() };
        let checks = |de: &str, en: &str| {
            let remark = |text: &str| Remark { heading: String::new(), body: text.to_string() };
            let mut issues = Vec::new();
            verify_remark("Ts-230a.md", 0, "24.5", &remark(de), &remark(en), &mut issues, 0, &exceptions);
            issues.into_iter().map(|issue| issue.check).collect::<Vec<_>>()
        };
        let german = "Siehe [→ 77](/ts-228/#21.2).";
        assert!(checks(german, "See [→ 77](/ts-228/#21.2).").is_empty());
        assert_eq!(checks(german, "See [→ 77](/ts-228/#21.3)."), ["structure"]);
        assert_eq!(checks(german, "See [→ 77]."), ["structure"]);
    }

    #[test]
    fn only_words_allowed_for_this_remark_exempt_german_characters() {
        let exceptions = WordExceptions {
            global: HashSet::from(["für".to_string()]),
            by_remark: HashMap::from([(
                "Ts-205.md:5.2".to_string(),
                HashSet::from(["außen".to_string()]),
            )]),
        };
        let checks = |file, id, text: &str| {
            let remark = Remark { heading: String::new(), body: text.to_string() };
            let mut issues = Vec::new();
            verify_remark(file, 0, id, &remark, &remark, &mut issues, 0, &exceptions);
            issues.into_iter().map(|issue| issue.check).collect::<Vec<_>>()
        };
        let text = "“Außen”, ß, -sß- and -ß-";
        assert!(checks("Ts-205.md", "5.2", text).is_empty());
        for (file, id) in [("Ts-205.md", "5.3"), ("Ts-206.md", "5.2")] {
            assert_eq!(checks(file, id, text), ["untranslated", "german_words"]);
        }
        assert_eq!(checks("Ts-205.md", "5.2", "außen für für für für"), ["untranslated"]);
        assert_eq!(checks("Ts-205.md", "5.2", "außen außenher ß ß ß"), ["untranslated", "german_words"]);
    }
}
