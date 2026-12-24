//! Use a drawing or formula in both languages unless it has an -en.svg sibling.
//! The same projection runs before translation, work assembly and comparison.
use regex::{Captures, Regex};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Metadata {
    source: String,
    // Page numbers can be reused after a formula is inserted or replaced.
    source_sha256: Option<String>,
    // Rendered formulas carry their LaTeX and sizing on the img element.
    alt: Option<String>,
    style: Option<String>,
}

#[derive(Default)]
pub struct Images {
    english: HashMap<String, String>,
    metadata: HashMap<String, Metadata>,
}

// The two image forms used in remark bodies, including inline drawings.
static IMAGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?i:<img)\b[^>]*?\s(?i:src)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))[^>]*>|!\[[^\]\n]*\]\(([^)\n]*)\)"#,
    )
    .unwrap()
});
static ATTR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"\b(alt|style)="[^"]*""#).unwrap());

/// Paths and formula labels are checked as markup, not as words in the prose.
pub fn without_images(text: &str) -> std::borrow::Cow<'_, str> {
    IMAGE.replace_all(text, " ")
}

/// Include both standalone drawings and inline images in the same order.
pub fn tags(text: &str) -> impl Iterator<Item = &str> {
    IMAGE.find_iter(text).map(|m| m.as_str())
}

fn source_match<'a>(caps: &Captures<'a>) -> regex::Match<'a> {
    // Exactly one of the three HTML attribute forms or the Markdown URL.
    caps.iter().skip(1).flatten().next().unwrap()
}

fn source<'a>(caps: &Captures<'a>) -> &'a str {
    source_match(caps).as_str()
}

/// Drawings often have no alt text. Identify both sides by their file paths.
pub fn mismatch(expected: Option<&str>, actual: Option<&str>) -> String {
    let path = |tag| IMAGE.captures(tag).map(|c| source(&c));
    match (expected.and_then(path), actual.and_then(path)) {
        (Some(a), Some(b)) if a == b => format!("different markup for {a}"),
        (Some(a), Some(b)) => format!("expected {a}, found {b}"),
        (Some(a), None) => format!("missing {a}"),
        (None, Some(b)) => format!("unexpected {b}"),
        (None, None) => unreachable!("a mismatch must include at least one image tag"),
    }
}

fn valid_path(path: &str) -> bool {
    let Some((dir, file)) = path.split_once('/') else {
        return false;
    };
    !file.starts_with('.')
        && !file.contains(['/', '\\', '"', '<', '>', '&', '(', ')', '#', '?'])
        && !file.contains(char::is_whitespace)
        && match dir {
            "math" => file.ends_with(".svg"),
            "graphics" => {
                file.ends_with(".svg") || file.ends_with(".png") || file.ends_with(".jpg")
            }
            _ => false,
        }
}

// Same escaping as the parser's LaTeX alt text, including Markdown metacharacters.
fn escape_alt(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('*', "&#42;")
        .replace('_', "&#95;")
        .replace('\u{60}', "&#96;")
}

impl Images {
    fn discover(root: &Path) -> Result<Self, String> {
        let mut images = Self::default();
        for dir in ["graphics", "math"] {
            let entries = match fs::read_dir(root.join(dir)) {
                Ok(entries) => entries,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(format!("{dir}: {e}")),
            };
            for entry in entries {
                let file = entry.map_err(|e| format!("{dir}: {e}"))?.file_name();
                let Some(name) = file.to_str() else { continue };
                let Some(stem) = name.strip_suffix("-en.svg") else {
                    continue;
                };
                let english = format!("{dir}/{name}");
                if !valid_path(&english) || stem.is_empty() || stem.ends_with("-en") {
                    return Err(format!("invalid English image {english}"));
                }
                images.english.insert(format!("{dir}/{stem}.svg"), english);
            }
        }

        let path = root.join("overrides/images.json");
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(images),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let entries: Vec<Metadata> =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        for entry in entries {
            let from = &entry.source;
            if !images.english.contains_key(from) {
                return Err(format!(
                    "{}: no -en.svg counterpart for {from}",
                    path.display()
                ));
            }
            if entry
                .style
                .as_ref()
                .is_some_and(|s| s.contains(['"', '<', '>', '&', '\n', '\r']))
                || entry.alt.as_ref().is_some_and(|s| s.contains(['\n', '\r']))
            {
                return Err(format!("invalid image attributes for {from}"));
            }
            if images.metadata.contains_key(from) {
                return Err(format!("duplicate image metadata for {from}"));
            }
            images.metadata.insert(from.clone(), entry);
        }
        Ok(images)
    }

    pub fn load(input: &Path) -> Self {
        Self::discover(input.parent().unwrap_or(Path::new("."))).unwrap_or_else(|e| {
            eprintln!("{e}");
            std::process::exit(1);
        })
    }

    fn translated(&self, caps: &Captures) -> Option<String> {
        let src = source(caps);
        let path = src.strip_prefix("../")?;
        let english = self.english.get(path)?;
        let mut tag = caps[0].to_owned();
        let offset = source_match(caps).start() - caps.get(0).unwrap().start();
        tag.replace_range(offset + 3..offset + src.len(), english);
        let Some(entry) = self.metadata.get(path) else {
            return Some(tag);
        };
        if caps.get(4).is_some() {
            return Some(tag);
        }
        Some(
            ATTR.replace_all(&tag, |a: &Captures| match &a[1] {
                "alt" if entry.alt.is_some() => {
                    format!("alt=\"{}\"", escape_alt(entry.alt.as_ref().unwrap()))
                }
                "style" if entry.style.is_some() => {
                    format!("style=\"{}\"", entry.style.as_ref().unwrap())
                }
                _ => a[0].to_owned(),
            })
            .into_owned(),
        )
    }

    pub fn apply(&self, text: &str) -> String {
        IMAGE
            .replace_all(text, |c: &Captures| {
                self.translated(c).unwrap_or_else(|| c[0].to_owned())
            })
            .into_owned()
    }

    pub fn read(&self, path: &Path) -> String {
        self.apply(&fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())))
    }

    // Install or retire a translation without changing the surrounding English.
    // Leave unrelated images alone so the checker can flag a misplaced drawing.
    fn sync(&self, de: &str, en: &str) -> String {
        // Don't pair images across a missing or extra illustration. Leave
        // structurally different files for the checker to identify.
        if tags(de).count() != tags(en).count() {
            return en.to_owned();
        }
        let mut original = IMAGE.captures_iter(de);
        IMAGE
            .replace_all(en, |c: &Captures| {
                let german = original.next().unwrap();
                let de_src = source(&german);
                let en_src = source(c);
                if de_src == en_src {
                    if let Some(tag) = self.translated(&german) {
                        return tag;
                    }
                } else if let Some(stem) = en_src.strip_suffix("-en.svg") {
                    if de_src.strip_suffix(".svg") == Some(stem) {
                        // The sibling may have been removed since the last sync.
                        return self
                            .translated(&german)
                            .unwrap_or_else(|| german[0].to_owned());
                    }
                }
                c[0].to_owned()
            })
            .into_owned()
    }

    pub fn sync_files(&self, input: &Path, translated: &Path, files: &[String]) {
        for name in files {
            let path = translated.join(name);
            if !path.is_file() || !input.join(name).is_file() {
                continue;
            }
            let de = fs::read_to_string(input.join(name)).expect("Failed to read German file");
            let en = fs::read_to_string(&path).expect("Failed to read English file");
            let updated = self.sync(&de, &en);
            if updated != en {
                fs::write(&path, updated).expect("Failed to update translated images");
                eprintln!("  {name} — updated translated images");
            }
        }
    }

    pub fn check_sources(&self, root: &Path) -> Vec<String> {
        let mut problems = Vec::new();
        for (source, english) in &self.english {
            if !root.join(english).is_file() {
                problems.push(format!("missing English image {english}"));
            }
            if !root.join(source).is_file() {
                problems.push(format!("missing original {source} for {english}"));
                continue;
            }
            let expected = self
                .metadata
                .get(source)
                .and_then(|m| m.source_sha256.as_ref());
            if !source.starts_with("math/") && expected.is_none() {
                continue;
            }
            let problem = match fs::read(root.join(source)) {
                Err(e) => format!("cannot read {source} ({e})"),
                Ok(bytes) => {
                    let hash = format!("{:x}", Sha256::digest(bytes));
                    match expected {
                        Some(expected) if expected == &hash => continue,
                        Some(_) => format!("{source} changed, review its pairing with {english}"),
                        None => format!("missing source_sha256 for {source}"),
                    }
                }
            };
            problems.push(format!("overrides/images.json: {problem}"));
        }
        problems.sort();
        problems
    }

    // Check paths independently of translation coverage, skip lists and work
    // assembly. In particular two identical broken references must still fail.
    pub fn check_files(&self, input: &Path, translated: &Path) -> Vec<String> {
        let root = input.parent().unwrap_or(Path::new("."));
        let mut problems = self.check_sources(root);
        let mut used = HashSet::new();
        for dir in [input, translated] {
            for entry in fs::read_dir(dir).expect("Cannot list Markdown directory") {
                let path = entry.expect("Cannot list Markdown file").path();
                if path.extension().is_none_or(|ext| ext != "md") {
                    continue;
                }
                let text = fs::read_to_string(&path).expect("Cannot read Markdown file");
                for c in IMAGE.captures_iter(&text) {
                    let src = source(&c);
                    // The site build generates these after the translation
                    // check. verify_render.py checks them in the built pages.
                    if (src.starts_with("/viz/") && c[0].contains(r#"class="viz""#))
                        || (src.starts_with("/covers/") && path.ends_with("index.md"))
                    {
                        continue;
                    }
                    let local = src.strip_prefix("../");
                    if local.is_none_or(|s| !valid_path(s)) || !dir.join(src).is_file() {
                        let line = text[..c.get(0).unwrap().start()].matches('\n').count() + 1;
                        problems.push(format!(
                            "{}:{line}: missing or invalid image {src}",
                            path.display()
                        ));
                    }
                    if dir == input {
                        if let Some(s) = local {
                            if s.ends_with("-en.svg") {
                                problems.push(format!(
                                    "{}: English image in German text {s}",
                                    path.display()
                                ));
                            }
                            used.insert(s.to_owned());
                        }
                    }
                }
            }
        }
        // The Genetic text also shows drawings that only an earlier reading has.
        for entry in fs::read_dir(root.join("genetic")).into_iter().flatten() {
            let path = entry.expect("Cannot list Markdown file").path();
            if path.extension().is_some_and(|ext| ext == "md") {
                let text = fs::read_to_string(&path).expect("Cannot read Markdown file");
                used.extend(
                    IMAGE
                        .captures_iter(&text)
                        .filter_map(|c| Some(source(&c).strip_prefix("../")?.to_owned())),
                );
            }
        }
        for source in self.english.keys() {
            if !used.contains(source) {
                problems.push(format!("no German reference to {source}"));
            }
        }
        problems.sort();
        problems
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const METADATA: &str = r#"[{
        "source":"math/a.svg", "alt":"T_1 & T_2", "style":"width:6em",
        "source_sha256":"4d4c7eee2e28d03cb2dbf3df639c3290ade66e18755e83caade2d8f37bd8c044"
    }]"#;

    fn fixture(name: &str) -> std::path::PathBuf {
        let root =
            std::env::temp_dir().join(format!("nachlass-images-{name}-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        for dir in ["md", "md-en", "math", "graphics", "overrides"] {
            fs::create_dir(root.join(dir)).unwrap();
        }
        for file in [
            "graphics/1,2.svg",
            "graphics/1,2-en.svg",
            "math/a.svg",
            "math/a-en.svg",
        ] {
            fs::write(root.join(file), b"present").unwrap();
        }
        fs::write(root.join("overrides/images.json"), METADATA).unwrap();
        root
    }

    #[test]
    fn sibling_overrides_shared_images_in_markdown_and_inline_html() {
        let de = concat!(
            "![](../graphics/shared.png)\n\n![](../graphics/1,2.svg)\n\n",
            r#"<img class="graphic graphic-inline" src="../graphics/1,2.svg" alt="" style="width:2em"> "#,
            r#"<img class="math math-block" src="../math/a.svg" alt="W" style="width:5em">"#
        );
        let en = concat!(
            "![](../graphics/shared.png)\n\n![](../graphics/1,2-en.svg)\n\n",
            r#"<img class="graphic graphic-inline" src="../graphics/1,2-en.svg" alt="" style="width:2em"> "#,
            r#"<img class="math math-block" src="../math/a-en.svg" alt="T&#95;1 &amp; T&#95;2" style="width:6em">"#
        );
        let root = fixture("markup");
        let images = Images::discover(&root).unwrap();
        fs::remove_dir_all(root).unwrap();
        assert_eq!(Images::default().apply(de), de);
        assert_eq!(images.apply(de), en);
        let none = Images::default();
        assert_eq!(images.sync(de, de), en);
        assert_eq!(images.sync(de, en), en);
        assert_eq!(images.sync(de, &en.replace("width:6em", "width:7em")), en);
        assert_eq!(none.sync(de, en), de);
        let extra = format!("![](../graphics/1,2.svg)\n\n{de}");
        assert_eq!(images.sync(de, &extra), extra);
        let wrong = en.replace("1,2-en.svg", "unrelated.svg");
        assert_eq!(images.sync(de, &wrong), wrong);
        assert_eq!(
            none.sync(de, &wrong),
            de.replace("1,2.svg", "unrelated.svg")
        );
        assert_ne!(images.apply(de), wrong);
    }

    #[test]
    fn image_sources_are_recognised_with_different_attribute_quotes() {
        let root = fixture("quotes");
        let images = Images::discover(&root).unwrap();
        fs::remove_dir_all(root).unwrap();
        for src in [
            r#""../graphics/1,2.svg""#,
            "'../graphics/1,2.svg'",
            "../graphics/1,2.svg",
        ] {
            let tag = format!("<img class=\"graphic graphic-inline\" src = {src} alt=\"\">");
            assert_eq!(images.apply(&tag), tag.replace("1,2.svg", "1,2-en.svg"));
        }
    }

    #[test]
    fn invalid_siblings_and_stale_or_ambiguous_metadata_are_rejected() {
        let root = fixture("invalid");
        let manifest = root.join("overrides/images.json");
        let entry = &METADATA[1..METADATA.len() - 1];
        for invalid in [
            METADATA.replace("math/a.svg", "math/b.svg"),
            METADATA.replace("math/a.svg", "graphics/../other.svg"),
            METADATA.replace("width:6em", "<script>"),
            METADATA.replace(r#""alt":"#, r#""english":"math/b.svg","alt":"#),
            format!("[{entry},{entry}]"),
        ] {
            fs::write(&manifest, invalid).unwrap();
            assert!(Images::discover(&root).is_err());
        }
        fs::remove_file(manifest).unwrap();
        for file in ["-en.svg", "page#id-en.svg", "1,2-en-en.svg"] {
            let path = root.join("graphics").join(file);
            fs::write(&path, "invalid").unwrap();
            assert!(Images::discover(&root).is_err());
            fs::remove_file(path).unwrap();
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn missing_originals_counterparts_and_work_images_are_reported() {
        let root = fixture("missing");
        let de = root.join("md");
        let en = root.join("md-en");
        let images = Images::load(&de);
        fs::remove_file(root.join("graphics/1,2.svg")).unwrap();
        fs::remove_file(root.join("math/a-en.svg")).unwrap();
        let body = "![](../graphics/shared.png)\n![](../graphics/1,2.svg)\n<img class=\"math math-block\" src=\"../math/a.svg\" alt=\"W\" style=\"width:5em\">";
        fs::write(de.join("Ms-1.md"), body).unwrap();
        fs::write(en.join("Ms-1.md"), images.apply(body)).unwrap();
        fs::write(en.join("W-X.md"), "![](../graphics/work.svg)").unwrap();
        let problems = images.check_files(&de, &en);
        for expected in [
            "md/Ms-1.md:1",
            "md-en/Ms-1.md:1",
            "md/Ms-1.md:2",
            "md-en/Ms-1.md:3",
            "md-en/W-X.md:1",
            "missing English image math/a-en.svg",
            "missing original graphics/1,2.svg",
        ] {
            assert!(
                problems.iter().any(|e| e.contains(expected)),
                "{problems:?}"
            );
        }
        for src in [
            "graphics/shared.png",
            "graphics/1,2.svg",
            "graphics/work.svg",
            "math/a-en.svg",
        ] {
            fs::write(root.join(src), b"present").unwrap();
        }
        assert_eq!(images.check_files(&de, &en), Vec::<String>::new());
        fs::write(de.join("Ms-1.md"), images.apply(body)).unwrap();
        let problems = images.check_files(&de, &en);
        for expected in [
            "English image in German text",
            "no German reference to graphics/1,2.svg",
        ] {
            assert!(
                problems.iter().any(|e| e.contains(expected)),
                "{problems:?}"
            );
        }
        // A drawing that only the Genetic text shows is in use.
        fs::create_dir(root.join("genetic")).unwrap();
        fs::write(
            root.join("genetic/Ms-1.md"),
            "⟦![](../graphics/1,2.svg) // b⟧",
        )
        .unwrap();
        let problems = images.check_files(&de, &en);
        assert!(
            !problems
                .iter()
                .any(|e| e.contains("no German reference to graphics/1,2.svg")),
            "{problems:?}"
        );
        fs::remove_dir_all(&root).unwrap();
    }
}
