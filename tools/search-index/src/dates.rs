//! The years in which the remarks were written, for the chart of the search's results
//! (site/static/js/search.js).

use crate::notation::siglum;
use crate::record::SearchRecord;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// From dates.tsv: `siglum`, `start`, `end` (`YYYYMMDD`, empty if undated) under a line of
/// headings. Gives `1930`, or `1930-1931` for a remark that is only dated to several years.
fn parse(dates: &str) -> Result<HashMap<&str, String>, String> {
    let mut years = HashMap::new();
    for line in dates.lines().skip(1) {
        let fields: Vec<&str> = line.split('\t').collect();
        let [siglum, start, end] = fields[..] else {
            return Err(format!("not the dates of a remark: {line}"));
        };
        if let (Some(start), Some(end)) = (start.get(..4), end.get(..4)) {
            years.insert(siglum, if start == end { start.to_string() } else { format!("{start}-{end}") });
        }
    }
    Ok(years)
}

pub fn assign(path: &Path, records: &mut [SearchRecord]) -> Result<(), String> {
    let text = fs::read_to_string(path).map_err(|e| format!("reading {}: {e}", path.display()))?;
    let years = parse(&text)?;
    for r in records {
        r.years = years.get(siglum(&r.doc, &r.page_refs).as_str()).cloned();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_year_or_several() {
        let years = parse("siglum\tstart\tend\nA,1\t19300101\t19301231\nB,1\t19301201\t19310131\nC,1\t\t\n").unwrap();
        assert_eq!(years["A,1"], "1930");
        assert_eq!(years["B,1"], "1930-1931");
        assert!(!years.contains_key("C,1"));
        assert!(parse("siglum\tstart\tend\nA,1\n").is_err());
    }
}
