//! English counterparts of drawings and formulas. Project the German images into
//! English before translation or comparison. The normal exact markup checks then
//! apply to both shared and translated images.
use regex::{Captures, Regex};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Translation {
    source: String,
    english: String,
    // Rendered formulas carry their LaTeX and sizing on the img element.
    alt: Option<String>,
    style: Option<String>,
}

#[derive(Default)]
pub struct Images {
    by_source: HashMap<String, Translation>,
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
    fn parse(text: &str) -> Result<Self, String> {
        let translations: Vec<Translation> =
            serde_json::from_str(text).map_err(|e| e.to_string())?;
        let mut images = Self::default();
        for entry in translations {
            let from = &entry.source;
            if !valid_path(from)
                || !valid_path(&entry.english)
                || from.split('/').next() != entry.english.split('/').next()
                || from == &entry.english
            {
                return Err(format!(
                    "invalid image override {from} -> {}",
                    entry.english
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
            if images.by_source.contains_key(from) {
                return Err(format!("duplicate image override for {from}"));
            }
            images.by_source.insert(from.clone(), entry);
        }
        // Several sources may use the same English drawing. A chain would
        // change it a second time when an existing override is re-applied.
        for entry in images.by_source.values() {
            if images.by_source.contains_key(&entry.english) {
                return Err(format!(
                    "English image is also an override source: {}",
                    entry.english
                ));
            }
        }
        Ok(images)
    }

    pub fn load(input: &Path) -> Self {
        let path = input
            .parent()
            .unwrap_or(Path::new("."))
            .join("overrides/images.json");
        match fs::read_to_string(&path) {
            Ok(raw) => Self::parse(&raw).unwrap_or_else(|e| {
                eprintln!("{}: {e}", path.display());
                std::process::exit(1);
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(e) => panic!("{}: {e}", path.display()),
        }
    }

    fn translated(&self, caps: &Captures) -> Option<String> {
        let src = source(caps);
        let entry = self.by_source.get(src.strip_prefix("../")?)?;
        let mut tag = caps[0].to_owned();
        let offset = source_match(caps).start() - caps.get(0).unwrap().start();
        tag.replace_range(offset + 3..offset + src.len(), &entry.english);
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
    fn sync(&self, previous: &Self, de: &str, en: &str) -> String {
        // Don't pair images across a missing or extra illustration. Leave
        // structurally different files for the checker to identify.
        if tags(de).count() != tags(en).count() {
            return en.to_owned();
        }
        let mut original = IMAGE.captures_iter(de);
        IMAGE
            .replace_all(en, |c: &Captures| {
                let german = original.next().unwrap();
                if let Some(path) = source(&german).strip_prefix("../") {
                    let current = self.by_source.get(path);
                    let old = previous.by_source.get(path);
                    let english = source(c).strip_prefix("../");
                    if (current.is_some() && english == Some(path))
                        || current
                            .into_iter()
                            .chain(old)
                            .any(|entry| english == Some(entry.english.as_str()))
                    {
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
        // A removed or renamed counterpart can only be recognised as such
        // using the old mapping. Never infer one from a filename suffix.
        let root = input.parent().unwrap_or(Path::new("."));
        let previous = crate::common::git_show(root, "HEAD", "overrides/images.json")
            .and_then(|s| Self::parse(&s).ok())
            .unwrap_or_default();
        if self.by_source.is_empty() && previous.by_source.is_empty() {
            return;
        }
        for name in files {
            let path = translated.join(name);
            if !path.is_file() || !input.join(name).is_file() {
                continue;
            }
            let de = fs::read_to_string(input.join(name)).expect("Failed to read German file");
            let en = fs::read_to_string(&path).expect("Failed to read English file");
            let updated = self.sync(&previous, &de, &en);
            if updated != en {
                fs::write(&path, updated).expect("Failed to update translated images");
                eprintln!("  {name} — updated translated images");
            }
        }
    }

    // Check paths independently of translation coverage, skip lists and work
    // assembly. In particular two identical broken references must still fail.
    pub fn check_files(&self, input: &Path, translated: &Path) -> Vec<String> {
        let mut problems = Vec::new();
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
                            used.insert(s.to_owned());
                        }
                    }
                }
            }
        }
        let root = input.parent().unwrap_or(Path::new("."));
        for entry in self.by_source.values() {
            if !used.contains(&entry.source) {
                problems.push(format!(
                    "overrides/images.json: no German reference to {}",
                    entry.source
                ));
            }
            if !root.join(&entry.english).is_file() {
                problems.push(format!(
                    "overrides/images.json: missing English image {}",
                    entry.english
                ));
            }
        }
        problems.sort();
        problems
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = r#"[
        {"source":"graphics/1,2.svg","english":"graphics/1,2-en.svg"},
        {"source":"math/a.svg","english":"math/a-en.svg","alt":"T_1 & T_2","style":"width:6em"}
    ]"#;

    #[test]
    fn shared_unless_listed_including_inline_and_block_occurrences() {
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
        let images = Images::parse(MANIFEST).unwrap();
        assert_eq!(Images::default().apply(de), de);
        assert_eq!(images.apply(de), en);
        let none = Images::default();
        assert_eq!(images.sync(&none, de, de), en);
        assert_eq!(images.sync(&none, de, en), en);
        assert_eq!(
            images.sync(&none, de, &en.replace("width:6em", "width:7em")),
            en
        );
        assert_eq!(none.sync(&images, de, en), de);
        let renamed = Images::parse(&MANIFEST.replace("-en.svg", "-new.svg")).unwrap();
        assert_eq!(renamed.sync(&images, de, en), renamed.apply(de));
        let extra = format!("![](../graphics/1,2.svg)\n\n{de}");
        assert_eq!(images.sync(&none, de, &extra), extra);
        let wrong = en.replace("1,2-en.svg", "unrelated.svg");
        assert_eq!(images.sync(&none, de, &wrong), wrong);
        assert_eq!(
            none.sync(&images, de, &wrong),
            de.replace("1,2.svg", "unrelated.svg")
        );
        assert_ne!(images.apply(de), wrong);
    }

    #[test]
    fn image_sources_are_recognised_with_different_attribute_quotes() {
        let images = Images::parse(MANIFEST).unwrap();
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
    fn invalid_paths_and_ambiguous_mappings_are_rejected() {
        for invalid in [
            "../other.svg",
            "graphics/../other.svg",
            "graphics/.svg",
            "graphics/page.svg#missing.svg",
            "math/b.svg",
            "graphics/1,2.svg",
        ] {
            assert!(Images::parse(&MANIFEST.replace("graphics/1,2-en.svg", invalid)).is_err());
        }
        assert!(Images::parse(&format!(
            "[{},{}]",
            &MANIFEST[1..MANIFEST.len() - 1],
            &MANIFEST[1..MANIFEST.len() - 1]
        ))
        .is_err());
        let chain = r#"[
            {"source":"graphics/1.svg","english":"graphics/2.svg"},
            {"source":"graphics/2.svg","english":"graphics/3.svg"}
        ]"#;
        assert!(Images::parse(chain).is_err());
        assert!(Images::parse(&chain.replace("graphics/3.svg", "graphics/1.svg")).is_err());
    }

    #[test]
    fn missing_originals_counterparts_and_work_images_are_reported() {
        let root = std::env::temp_dir().join(format!("nachlass-images-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let de = root.join("md");
        let en = root.join("md-en");
        for dir in ["md", "md-en", "math", "graphics", "overrides"] {
            fs::create_dir(root.join(dir)).unwrap();
        }
        fs::write(root.join("overrides/images.json"), MANIFEST).unwrap();
        let images = Images::load(&de);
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
        ] {
            assert!(
                problems.iter().any(|e| e.contains(expected)),
                "{problems:?}"
            );
        }
        for src in [
            "graphics/shared.png",
            "graphics/1,2.svg",
            "graphics/1,2-en.svg",
            "graphics/work.svg",
            "math/a.svg",
            "math/a-en.svg",
        ] {
            fs::write(root.join(src), b"present").unwrap();
        }
        assert_eq!(images.check_files(&de, &en), Vec::<String>::new());
        fs::remove_dir_all(&root).unwrap();
    }
}
