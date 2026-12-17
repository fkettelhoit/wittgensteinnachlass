use crate::common::*;
use crate::images::Images;
use crate::verify::{verify_remark, Issue, WordExceptions};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

pub struct CheckArgs {
    pub input: PathBuf,
    pub translated: PathBuf,
    pub emphasis_tolerance: usize,
}

/// Read-only build-broken gate (no LLM). Reports English translations that are
/// missing, stale (the German source changed since the translation was last
/// committed), or fail quality verification, English remarks whose German remark no
/// longer exists, and English documents whose preamble or remark headings (copied from
/// the German, not translated) differ from the German's, and exits non-zero if any are
/// found.
/// A manuscript or typescript without an English file is skipped. Published works,
/// including overview pages and individual parts, must exist in both editions.
///
/// Unless the exact file pair has been reviewed, use git history as in `translate`:
/// find the commit that last touched `md-en/<doc>`, read the German
/// source as of that commit, and flag any remark whose German body has since changed.
/// This requires the full git history (e.g. `actions/checkout` with `fetch-depth: 0`).
pub fn run(args: &CheckArgs) {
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

    // Repo root and the paths of md/ and md-en/ relative to it (for git lookups).
    let repo_dir = args.input.parent().unwrap_or(Path::new("."));
    let en_rel = args
        .translated
        .strip_prefix(repo_dir)
        .unwrap_or(&args.translated);
    let de_rel = args.input.strip_prefix(repo_dir).unwrap_or(&args.input);

    let skip_remarks = load_skip_remarks(Path::new("."));
    let exceptions = WordExceptions::load(Path::new("."));
    let images = Images::load(&args.input);
    let reviews = crate::reviews::Reviews::load(repo_dir);
    let image_errors = images.check_files(&args.input, &args.translated);

    // Document order from all.md (works are assembled from these docs, so checking the
    // docs covers the works' content too, provided the works are assembled from them:
    // see `check_works` below).
    let index_path = args.input.join("all.md");
    let docs = if index_path.exists() {
        let index_content = std::fs::read_to_string(&index_path).expect("Failed to read all.md");
        parse_index_order(&index_content).0
    } else {
        eprintln!("No all.md found, scanning input directory alphabetically");
        let mut docs = Vec::new();
        for entry in std::fs::read_dir(&args.input).expect("Failed to read input dir") {
            let name = entry.unwrap().file_name().to_string_lossy().to_string();
            if name.ends_with(".md") && name != "all.md" && !name.starts_with("W-") {
                docs.push(name);
            }
        }
        docs.sort();
        docs
    };

    let mut missing: Vec<String> = Vec::new();
    let mut stale: Vec<String> = Vec::new();
    let mut issues: Vec<Issue> = Vec::new();
    let mut untranslated_docs: Vec<&str> = Vec::new();
    let mut headings_outdated: Vec<String> = Vec::new();
    let mut extra: Vec<String> = Vec::new();

    for filename in &docs {
        let de_path = args.input.join(filename);
        if !de_path.exists() {
            continue;
        }
        let de_content = std::fs::read_to_string(&de_path).expect("Failed to read German file");
        // Check the expected English tags, but compare the actual German source
        // against git below. An image override must never mask a source change.
        let (_, de_remarks) = parse_document(&images.apply(&de_content));

        let en_path = args.translated.join(filename);

        // Whole doc untranslated (no md-en/<doc> at all): not part of the translated
        // corpus yet, so skip it. Missing remarks are only enforced within docs that
        // have been (at least partially) translated.
        if !en_path.exists() {
            untranslated_docs.push(filename.as_str());
            continue;
        }

        let en_content = std::fs::read_to_string(&en_path).expect("Failed to read English file");
        // Preamble and headings are copied from the German, not translated: any
        // difference means the German was regenerated and the English not synced.
        let (_, drift) = sync_doc_headings(&de_content, &en_content);
        headings_outdated.extend(drift.into_iter().map(|d| format!("{}:{}", filename, d)));
        let (_, en_remarks) = parse_document(&en_content);
        let en_by_anchor: HashMap<String, &Remark> = en_remarks
            .iter()
            .map(|r| (anchor_from_doc_heading(&r.heading), r))
            .collect();
        // English remarks whose German remark is gone (the parser no longer emits it):
        // they would shift every positional match after them.
        let de_anchors: std::collections::HashSet<String> = de_remarks
            .iter()
            .map(|r| dedup_anchor(&anchor_from_doc_heading(&r.heading)))
            .collect();
        for r in &en_remarks {
            let rid = anchor_from_doc_heading(&r.heading);
            if !rid.is_empty() && !de_anchors.contains(&dedup_anchor(&rid)) {
                extra.push(format!("{}:{}", filename, rid));
            }
        }
        // Duplicate anchors occur in the corpus. When headings align exactly, use document
        // order rather than the last remark stored in the anchor map.
        let aligned = de_remarks.len() == en_remarks.len()
            && de_remarks
                .iter()
                .zip(&en_remarks)
                .all(|(de, en)| de.heading == en.heading);

        // Missing remarks + quality verification of existing pairs.
        for (i, de) in de_remarks.iter().enumerate() {
            let rid = anchor_from_doc_heading(&de.heading);
            if rid.is_empty() || should_skip_remark(&skip_remarks, filename, &rid) {
                continue;
            }
            let translated = if aligned {
                en_remarks.get(i)
            } else {
                en_by_anchor.get(&rid).copied()
            };
            match translated {
                None => missing.push(format!("{}:{}", filename, rid)),
                Some(en) => verify_remark(
                    filename,
                    i,
                    &rid,
                    de,
                    en,
                    &mut issues,
                    args.emphasis_tolerance,
                    &exceptions,
                ),
            }
        }

        // Stale remarks: German changed since the English file was last committed.
        if reviews.matches(filename, &de_content, &en_content) {
            continue;
        }
        let en_file_rel = format!("{}/{}", en_rel.display(), filename);
        let de_file_rel = format!("{}/{}", de_rel.display(), filename);
        if let Some(last_commit) = git_last_commit(repo_dir, &en_file_rel) {
            if let Some(old_de_content) = git_show(repo_dir, &last_commit, &de_file_rel) {
                for (_, anchor) in detect_changed_remarks(&old_de_content, &de_content) {
                    if anchor.is_empty() || should_skip_remark(&skip_remarks, filename, &anchor) {
                        continue;
                    }
                    // Remarks with no English yet are already reported as missing; only
                    // flag as stale those that exist in English but whose German moved on.
                    if en_by_anchor.contains_key(&anchor) {
                        stale.push(format!("{}:{}", filename, anchor));
                    }
                }
            }
        }
    }

    let mismatches = image_mismatches(&args.input, &args.translated, &images);
    let source_errors = check_source_works(&args.input);
    let (work_files_missing, work_missing, works_outdated) =
        check_works(&args.input, &args.translated);

    // Report.
    if !untranslated_docs.is_empty() {
        eprintln!(
            "Skipping {} untranslated doc(s) without an English file: {}",
            untranslated_docs.len(),
            untranslated_docs.join(", ")
        );
    }
    let broken = !missing.is_empty()
        || !stale.is_empty()
        || !issues.is_empty()
        || !image_errors.is_empty()
        || !mismatches.is_empty()
        || !source_errors.is_empty()
        || !work_files_missing.is_empty()
        || !work_missing.is_empty()
        || !works_outdated.is_empty()
        || !headings_outdated.is_empty()
        || !extra.is_empty();
    if !missing.is_empty() {
        eprintln!("\nMissing translations ({}):", missing.len());
        for m in &missing {
            println!("MISSING {}", m);
        }
    }
    if !stale.is_empty() {
        eprintln!(
            "\nStale translations — German changed since last translated ({}):",
            stale.len()
        );
        for s in &stale {
            println!("STALE {}", s);
        }
    }
    if !issues.is_empty() {
        eprintln!("\nQuality issues ({}):", issues.len());
        for issue in &issues {
            println!(
                "QUALITY {}:{} [{}] {}",
                issue.file, issue.remark_id, issue.check, issue.description
            );
        }
    }

    for problem in &image_errors {
        println!("IMAGE {problem}");
    }
    if !mismatches.is_empty() {
        eprintln!(
            "\nMismatched formulas or drawings (check the German and overrides/images.json) ({}):",
            mismatches.len()
        );
        for error in &mismatches {
            println!("IMAGE-MISMATCH {error}");
        }
    }

    if !source_errors.is_empty() {
        eprintln!("\nSelections missing from or differing from their German source:");
        for error in &source_errors {
            println!("WORK-SOURCE {error}");
        }
    }
    if !work_files_missing.is_empty() {
        eprintln!("\nWork files missing from one edition:");
        for path in &work_files_missing {
            println!("WORK-FILE-MISSING {path}");
        }
    }
    if !work_missing.is_empty() {
        eprintln!(
            "\nWork remarks whose document is translated but that the assembly can't find in \
             it, so the work keeps the German ({}):",
            work_missing.len()
        );
        for w in &work_missing {
            println!("WORK-MISSING {}", w);
        }
    }
    if !works_outdated.is_empty() {
        eprintln!(
            "\nWorks that differ from a fresh assembly from the documents' translations \
             (run `make fix`) ({}):",
            works_outdated.len()
        );
        for w in &works_outdated {
            println!("WORK-OUTDATED {}", w);
        }
    }
    if !extra.is_empty() {
        eprintln!(
            "\nEnglish remarks whose German remark no longer exists (remove them from md-en/, or \
             move their translation to the remark's new id) ({}):",
            extra.len()
        );
        for e in &extra {
            println!("EXTRA {}", e);
        }
    }
    if !headings_outdated.is_empty() {
        eprintln!(
            "\nDocument preambles/headings that differ from the German (work links, published \
             counts; run `make fix`) ({}):",
            headings_outdated.len()
        );
        for h in &headings_outdated {
            println!("HEADING-OUTDATED {}", h);
        }
    }

    if broken {
        eprintln!(
            "\nBuild is broken: {} missing, {} stale, {} quality issue(s), {} image mismatch(es), \
             {} missing work file(s), {} work remark(s) not assembled, {} outdated work(s), {} outdated heading(s), \
             {} English remark(s) without German, {} image error(s), {} work source error(s).",
            missing.len(),
            stale.len(),
            issues.len(),
            mismatches.len(),
            work_files_missing.len(),
            work_missing.len(),
            works_outdated.len(),
            headings_outdated.len(),
            extra.len(),
            image_errors.len(),
            source_errors.len()
        );
        std::process::exit(1);
    }
    eprintln!("All English translations present, up to date, and verified.");
}

fn work_files(dir: &Path) -> BTreeSet<String> {
    std::fs::read_dir(dir)
        .expect("Failed to read works directory")
        .map(|e| e.expect("Cannot list work file").file_name())
        .filter_map(|name| name.into_string().ok())
        .filter(|name| name.starts_with("W-") && name.ends_with(".md"))
        .collect()
}

/// A selection can change the numbering, but the complete remark (including
/// drawings and notes) must come from the document named in the work heading.
fn check_source_works(input: &Path) -> Vec<String> {
    let documents = build_remark_url_map(input, input);
    let mut errors = Vec::new();
    for work in work_files(input) {
        let text = std::fs::read_to_string(input.join(&work)).expect("Failed to read German work");
        for remark in parse_document(&text).1 {
            let Some((doc, anchor)) = parse_work_heading(&remark.heading) else {
                errors.push(format!("{work}: invalid source in {}", remark.heading));
                continue;
            };
            let key = format!("{doc}#{anchor}");
            match documents.get(&key) {
                None => errors.push(format!("{work}: missing {key}")),
                Some(source) if *source != remark.body => {
                    let (expected, placed) = work_series_numbers(&remark.body, source);
                    // Dropping a paragraph consisting solely of a source
                    // number (e.g. Ms-144 a44) can leave a trailing blank.
                    if !placed || expected.trim() != remark.body {
                        errors.push(format!("{work}: differs from {key}"));
                    }
                }
                _ => {}
            }
        }
    }
    errors
}

/// Report missing files, remarks left in German despite a translated document,
/// and English works that differ from a fresh assembly by `make fix`.
fn check_works(input: &Path, translated: &Path) -> (Vec<String>, Vec<String>, Vec<String>) {
    let german = work_files(input);
    let english = work_files(translated);
    let missing_files = german
        .difference(&english)
        .map(|name| translated.join(name))
        .chain(english.difference(&german).map(|name| input.join(name)))
        .map(|path| path.display().to_string())
        .collect();
    let url_map = build_remark_url_map(translated, input);
    let work_titles = std::fs::read_to_string(input.join("all.md"))
        .map(|c| parse_work_titles(&c))
        .unwrap_or_default();
    let base_titles = build_base_titles(&work_titles, input);
    let (mut missing, mut outdated) = (Vec::new(), Vec::new());
    for work in german.intersection(&english) {
        let de = std::fs::read_to_string(input.join(work)).expect("Failed to read German work");
        let assembled = assemble_work_text(&de, &url_map, &base_titles);
        for heading in &assembled.missing {
            match parse_work_heading(heading) {
                Some((doc, anchor)) if translated.join(format!("{doc}.md")).exists() => {
                    missing.push(format!("{work}:{doc}#{anchor}"))
                }
                Some(_) => {} // the document isn't translated yet
                None => missing.push(format!("{work}:{heading}")),
            }
        }
        let en =
            std::fs::read_to_string(translated.join(work)).expect("Failed to read English work");
        if en != assembled.text {
            outdated.push(work.clone());
        }
    }
    (missing_files, missing, outdated)
}

/// Check every image, including works and remarks exempt from prose checks.
fn image_mismatches(input: &Path, translated: &Path, images: &Images) -> Vec<String> {
    let mut files: Vec<String> = std::fs::read_dir(translated)
        .expect("Failed to read translated dir")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|name| name.ends_with(".md"))
        .collect();
    files.sort();
    let mut out = Vec::new();
    for filename in files {
        let Ok(de) = std::fs::read_to_string(input.join(&filename)) else {
            continue;
        };
        let en = std::fs::read_to_string(translated.join(&filename))
            .expect("Failed to read English file");
        for (remark, problem) in different_images(&images.apply(&de), &en) {
            out.push(format!("{filename}:{remark} {problem}"));
        }
    }
    out
}

/// A file-wide set would miss a dropped or repeated image, or one copied from
/// another remark. Compare each remark's ordered tags after image substitution.
fn different_images(de: &str, en: &str) -> Vec<(String, String)> {
    let german: Vec<_> = de.split("\n### ").collect();
    let english: Vec<_> = en.split("\n### ").collect();
    let mut out = Vec::new();
    for i in 0..german.len().max(english.len()) {
        let original = german.get(i).copied().unwrap_or_default();
        let translation = english.get(i).copied().unwrap_or_default();
        let mut expected = crate::images::tags(original);
        let mut actual = crate::images::tags(translation);
        loop {
            let (a, b) = (expected.next(), actual.next());
            if a.is_none() && b.is_none() {
                break;
            }
            if a != b {
                let section = if b.is_some() { translation } else { original };
                let heading = section.lines().next().unwrap_or_default();
                let anchor = if i == 0 && !heading.starts_with("### ") {
                    "preamble".to_string()
                } else {
                    anchor_from_doc_heading(heading)
                };
                out.push((anchor, crate::images::mismatch(a, b)));
                break;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_outdated_formula_copies() {
        let fresh =
            r#"<img class="math math-inline" src="../math/a.svg" alt="a=b" style="width:2em">"#;
        let old =
            r#"<img class="math math-inline" src="../math/a.svg" alt="a=b" style="width:3em">"#;
        let de = format!("### [Ms-1](/ms-1/#1.1)\n\nAlso {fresh}.\n");
        assert!(
            different_images(&de, &format!("### [Ms-1](/ms-1/#1.1)\n\nSo {fresh}.\n")).is_empty()
        );
        let en = format!("### [Ms-1](/ms-1/#1.1)\n\nSo {old}.\n");
        let found = different_images(&de, &en);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].1, "different markup for ../math/a.svg");
    }

    #[test]
    fn a_mismatch_identifies_the_remark_and_both_paths_even_for_empty_alt_text() {
        let heading = r#"### <span class="fac">1\[2\]</span>"#;
        let tag = r#"<img class="graphic graphic-inline" src="../graphics/table-en.svg" alt="">"#;
        let expected = format!("# Doc\n\n{heading}\n\n{tag}");
        let actual = expected.replace("table-en", "table");
        let found = different_images(&expected, &actual);
        assert_eq!(found[0].0, "1.2");
        assert_eq!(
            found[0].1,
            "expected ../graphics/table-en.svg, found ../graphics/table.svg"
        );
        let empty = expected.replace(tag, "");
        assert_eq!(
            different_images(&expected, &empty)[0].1,
            "missing ../graphics/table-en.svg"
        );
        assert_eq!(
            different_images(&empty, &expected)[0].1,
            "unexpected ../graphics/table-en.svg"
        );
    }

    #[test]
    fn drawings_are_checked_in_place_including_repeated_uses() {
        let a = "![](../graphics/a.svg)";
        let b = "![](../graphics/b.svg)";
        let de = format!("# Doc\n\n### First\n{a}\n{b}\n\n### Second\n{a}");
        assert!(different_images(&de, &de).is_empty());
        assert_eq!(different_images(&de, &de.replacen(a, "", 1)).len(), 1);
        assert_eq!(different_images(&de, &de.replace(b, a)).len(), 1);
        let swapped = format!("# Doc\n\n### First\n{b}\n{a}\n\n### Second\n{a}");
        assert_eq!(different_images(&de, &swapped).len(), 1);
        let moved = format!("# Doc\n\n### First\n{a}\n\n### Second\n{b}\n{a}");
        assert_eq!(different_images(&de, &moved).len(), 2);
    }
}
