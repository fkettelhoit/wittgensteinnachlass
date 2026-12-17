//! A German correction can leave the English already correct. Such a review
//! applies only to the exact pair of files that was read. It never exempts a
//! document from quality checks, assembly, or validation of its images.
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    document: String,
    german: String,
    english: String,
}

#[derive(Default)]
pub struct Reviews(HashMap<String, Review>);

fn digest(content: &str) -> String {
    format!("{:x}", Sha256::digest(content.as_bytes()))
}

impl Reviews {
    fn parse(text: &str) -> Result<Self, String> {
        let entries: Vec<Review> = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let mut reviews = Self::default();
        for entry in entries {
            let name = &entry.document;
            if !name.ends_with(".md") || name.contains(['/', '\\']) {
                return Err(format!("invalid document name: {name}"));
            }
            for hash in [&entry.german, &entry.english] {
                if hash.len() != 64
                    || !hash
                        .bytes()
                        .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
                {
                    return Err(format!("invalid SHA-256 digest for {name}"));
                }
            }
            if reviews.0.contains_key(name) {
                return Err(format!("duplicate review for {name}"));
            }
            reviews.0.insert(name.clone(), entry);
        }
        Ok(reviews)
    }

    pub fn load(root: &Path) -> Self {
        let path = root.join("overrides/reviewed.json");
        let result = match fs::read_to_string(&path) {
            Ok(text) => Self::parse(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.to_string()),
        };
        result.unwrap_or_else(|e| {
            eprintln!("{}: {e}", path.display());
            std::process::exit(1);
        })
    }

    /// Compare the original bytes, before projecting translated illustrations,
    /// parsing Markdown, or normalizing whitespace.
    pub fn matches(&self, document: &str, german: &str, english: &str) -> bool {
        self.0
            .get(document)
            .is_some_and(|r| r.german == digest(german) && r.english == digest(english))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry() -> serde_json::Value {
        serde_json::json!({
            "document": "Ms-127.md",
            "german": digest("Der Friede.\n"),
            "english": digest("Peace.\n"),
        })
    }

    #[test]
    fn review_is_bound_to_the_document_and_both_complete_files() {
        let reviews = Reviews::parse(&format!("[{}]", entry())).unwrap();
        assert!(reviews.matches("Ms-127.md", "Der Friede.\n", "Peace.\n"));
        assert!(!reviews.matches("Ms-128.md", "Der Friede.\n", "Peace.\n"));
        assert!(!reviews.matches("Ms-127.md", "Der Friede.\r\n", "Peace.\n"));
        assert!(!reviews.matches("Ms-127.md", "Der Friede.\n", "Peace."));
        assert!(!reviews.matches("Ms-127.md", "Der Frieden.\n", "Peace.\n"));
        assert!(!reviews.matches("Ms-127.md", "Der Friede.\n", "Peace!\n"));
        assert!(!Reviews::default().matches("Ms-127.md", "Der Friede.\n", "Peace.\n"));
    }

    #[test]
    fn reject_invalid_or_ambiguous_reviews() {
        assert!(Reviews::parse(&format!("[{},{}]", entry(), entry())).is_err());
        let mut bad = entry();
        bad["german"] = "abc".into();
        assert!(Reviews::parse(&format!("[{bad}]")).is_err());
        bad["german"] = "z".repeat(64).into();
        assert!(Reviews::parse(&format!("[{bad}]")).is_err());
    }
}
