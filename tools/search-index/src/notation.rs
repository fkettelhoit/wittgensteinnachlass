//! What a remark has besides words, for the search's `has:` (site/static/js/search.js):
//! `maths`, `logic`, `music` and `drawing`.
//!
//! Maths, logic and music come from WAB's classification of its notation, which the parser
//! writes to `md/notation.tsv`. WAB's fourth kind, "graphics", also covers typed signs,
//! sequences of letters and arrows, and some drawings have no kind at all, so whether a remark
//! has a drawing is read off the edition itself: it shows one that isn't a drawn formula.

use crate::record::Image;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// The remark's siglum in the parser's tables (`Ms-105,4[2]et5[1]`). Remarks split by the parser
/// (`5[2].2`) have the one that they come from.
pub fn siglum(doc: &str, page_refs: &[String]) -> String {
    let refs: Vec<&str> = page_refs
        .iter()
        .map(|r| match r.rsplit_once("].") {
            Some((_, n)) if n.bytes().all(|b| b.is_ascii_digit()) => &r[..r.len() - n.len() - 1],
            _ => r,
        })
        .collect();
    format!("{doc},{}", refs.join("et"))
}

pub struct Notation {
    /// siglum (`Ms-105,4[2]et5[1]`) -> WAB's kinds
    kinds: HashMap<String, Vec<String>>,
}

impl Notation {
    pub fn load(path: &Path) -> Result<Notation, String> {
        let text = fs::read_to_string(path).map_err(|e| format!("reading {}: {e}", path.display()))?;
        let kinds = text
            .lines()
            .skip(1)
            .filter_map(|l| l.split_once('\t'))
            .map(|(siglum, kinds)| (siglum.to_string(), kinds.split(',').map(str::to_string).collect()))
            .collect();
        Ok(Notation { kinds })
    }

    /// What the remark with these page references and images has.
    pub fn of(&self, doc: &str, page_refs: &[String], images: &[Image]) -> Vec<&'static str> {
        let kinds = self.kinds.get(&siglum(doc, page_refs)).map_or(&[][..], |k| k);
        let is = |kind: &str| kinds.iter().any(|k| k == kind);
        let (logic, music) = (is("logic"), is("music"));
        // A typeset formula that WAB doesn't classify counts as maths.
        let maths = is("maths") || kinds.is_empty() && images.iter().any(Image::is_formula);
        let drawing = images.iter().any(|i| !i.is_formula()) && (is("graphics") || !(maths || logic || music));
        [("maths", maths), ("logic", logic), ("music", music), ("drawing", drawing)]
            .into_iter()
            .filter_map(|(name, has)| has.then_some(name))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(src: &str) -> Image {
        Image { src: src.to_string(), class: String::new(), style: String::new(), alt: String::new() }
    }

    fn has(kinds: &str, refs: &[&str], images: &[&str]) -> Vec<&'static str> {
        let kinds = HashMap::from([("Ms-105,4[2]et5[1]".to_string(), kinds.split(',').map(str::to_string).collect())]);
        let refs: Vec<String> = refs.iter().map(|r| r.to_string()).collect();
        let images: Vec<Image> = images.iter().map(|i| image(i)).collect();
        Notation { kinds }.of("Ms-105", &refs, &images)
    }

    #[test]
    fn drawings_are_the_ones_shown() {
        let refs = ["4[2]", "5[1]"];
        assert_eq!(has("maths,logic", &refs, &[]), ["maths", "logic"]);
        // Typed signs that WAB counts as graphics.
        assert!(has("graphics", &refs, &[]).is_empty());
        assert_eq!(has("graphics", &refs, &["/graphics/105,4.svg"]), ["drawing"]);
        assert_eq!(has("maths,graphics", &refs, &["/graphics/105,4.svg"]), ["maths", "drawing"]);
        // A drawn formula, drawn notes.
        assert_eq!(has("logic", &refs, &["/graphics/105,4.svg"]), ["logic"]);
        assert_eq!(has("music", &refs, &["/graphics/105,4.svg"]), ["music"]);
    }

    #[test]
    fn remarks_without_a_kind_have_what_they_show() {
        assert_eq!(has("maths", &["9[1]"], &["/graphics/105,9.svg"]), ["drawing"]);
        assert_eq!(has("logic", &["9[1]"], &["/math/105,9-1.svg"]), ["maths"]);
        assert!(has("maths", &["9[1]"], &[]).is_empty());
    }

    #[test]
    fn split_remarks_share_their_notation() {
        assert_eq!(has("logic", &["4[2]", "5[1].2"], &[]), ["logic"]);
    }
}
