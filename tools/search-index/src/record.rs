use serde::Serialize;

/// One Meilisearch document = one remark, in one language.
///
/// `id` is the primary key: `{language}_{doc_slug}_{fragment}` (e.g. `de_ms-116_1321`).
/// `_` is the separator because Meilisearch ids allow only `[a-zA-Z0-9_-]` (no `:`), and no
/// component ever contains `_`. It is stable across rebuilds because it derives only from the
/// immutable page references, so re-runs update a remark in place rather than creating dupes.
#[derive(Serialize, Debug, Clone)]
pub struct SearchRecord {
    pub id: String,
    /// `de` or `en`.
    pub language: String,
    /// Document name, e.g. `Ms-116`.
    pub doc: String,
    /// Lowercased document name = URL path segment, e.g. `ms-116`.
    pub doc_slug: String,
    /// `Ms` or `Ts`.
    pub doctype: String,
    /// Position in canonical document + page order, for client-side result sorting.
    pub ord: u32,
    /// Facsimile page references as shown to readers, e.g. `["1[3]", "2[1]"]`.
    pub page_refs: Vec<String>,
    /// Goldmark heading anchor on the rendered page, e.g. `1321`.
    pub fragment: String,
    /// Deep link to the remark: `/ms-116/#1321` (de) or `/en/ms-116/#1321` (en).
    pub url: String,
    /// First facsimile image (full-resolution webp on the CDN).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_url: Option<String>,
    /// ISO date the remark was written, e.g. `1914-08-10`, when present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    /// `YYYYMMDD` as an integer — sorts chronologically (Meili sorts numbers, not date strings).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date_sort: Option<u64>,
    /// The year it was written in, `1930`, or the years it may be from, `1930-1931` (see `dates.rs`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub years: Option<String>,
    /// Published series number when the remark carries one, e.g. `1`, `1˙1`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub series_number: Option<String>,
    /// Plain-text remark content — the primary searchable field. The place of its nth formula
    /// or drawing is the nth character from `IMAGE_MARK`.
    pub content: String,
    /// The formulas and drawings in `content`, in order, for the list of results.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<Image>,
    /// What it has besides words, for `has:` in a search (see `notation.rs`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub has: Vec<&'static str>,
    /// The marks in its margin in the Reading text, for `mark:` in a search (see `marks.rs`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<String>,
    /// Its position in each ordering of the Nachlass Map (By date, By name, By format; see
    /// `orders.rs`), sortable, so that the list of results can be sorted by them within
    /// equally relevant hits.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order_date: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order_name: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order_format: Option<u32>,
    /// Works this remark was published in, each with a deep link to the remark on that work's
    /// page (empty if none).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub works: Vec<WorkLink>,
    /// The pages of the works that it or another version of it was published in, for `version:`
    /// in a search (see `versions.rs`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub versions: Vec<String>,
}

/// A work a remark appears in, with a deep link to the remark on the work's (part) page.
#[derive(Serialize, Debug, Clone)]
pub struct WorkLink {
    /// Work-level code, e.g. `W-RFM` — not displayed.
    pub code: String,
    /// The page of the work or its part, e.g. `w-rfm-3`, for `in:` in a search.
    pub page: String,
    /// Display label exactly as the document pages show it, e.g. `RFM III`, `PI`.
    pub label: String,
    /// Deep link to the remark within the work, e.g. `/w-rfm-3/#ms-122-5r-2--5v-1`.
    pub url: String,
}

/// Private-use characters stand for the images in `content`: they never occur in the corpus,
/// and the index treats them as separators (`meili.rs`), so the words around them are found as
/// if they weren't there. A remark has at most 26 images; any beyond `IMAGE_MARKS` are left out.
pub const IMAGE_MARK: u32 = 0xe100;
pub const IMAGE_MARKS: u32 = 64;

/// A formula or drawing as the pages show it.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Image {
    /// Site-absolute, e.g. `/math/115,153-1.svg`.
    pub src: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub class: String,
    /// Its size and position on the line.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub style: String,
    /// A formula's LaTeX.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub alt: String,
}

impl Image {
    pub fn is_formula(&self) -> bool {
        self.src.starts_with("/math/")
    }
}
