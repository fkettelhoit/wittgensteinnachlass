//! The marks in the margins of the Reading text, for the search's `mark:`
//! (site/static/js/search-query.js), as tools/marginal_marks.py lists them.

use crate::record::SearchRecord;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// Gives the records their marks: the ids of marginal-marks/reference.tsv, e.g. `slash`. A
/// translation has those of its original.
pub fn assign(path: &Path, records: &mut [SearchRecord]) -> Result<(), String> {
    let text = fs::read_to_string(path).map_err(|e| format!("reading {} (run `make content`): {e}", path.display()))?;
    // The remark on its document's page (`/ms-101/#18r-2`) -> its marks
    let marks: HashMap<String, Vec<String>> =
        serde_json::from_str(&text).map_err(|e| format!("parsing {}: {e}", path.display()))?;
    for r in records {
        if let Some(marks) = marks.get(&format!("/{}/#{}", r.doc_slug, r.fragment)) {
            r.marks = marks.clone();
        }
    }
    Ok(())
}
