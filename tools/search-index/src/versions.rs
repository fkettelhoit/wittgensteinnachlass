//! The works that a remark or another version of it was published in, for the search's
//! `version:` (site/static/js/search-query.js).
//!
//! Versions are the pairs of similar remarks that the pages link as such, and the versions of
//! those: every remark that can be reached through such pairs belongs to the same group.

use crate::record::SearchRecord;
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::Path;

/// Remarks (`Ms-105,4[2]et5[1]`) in groups of versions.
#[derive(Default)]
struct Groups {
    number: HashMap<String, usize>,
    /// Each remark's link towards the one that stands for its group (itself, for that one).
    parent: Vec<usize>,
}

impl Groups {
    fn number(&mut self, siglum: &str) -> usize {
        if let Some(&n) = self.number.get(siglum) {
            return n;
        }
        self.parent.push(self.parent.len());
        self.number.insert(siglum.to_string(), self.parent.len() - 1);
        self.parent.len() - 1
    }

    fn group(&mut self, siglum: &str) -> usize {
        let mut n = self.number(siglum);
        while self.parent[n] != n {
            self.parent[n] = self.parent[self.parent[n]];
            n = self.parent[n];
        }
        n
    }

    fn join(&mut self, a: &str, b: &str) {
        let (a, b) = (self.group(a), self.group(b));
        self.parent[a] = b;
    }

    /// From similar.tsv: `a`, `b`, `score`, … under a line of headings.
    fn parse(similar: &str, min_score: f64) -> Result<Groups, String> {
        let mut groups = Groups::default();
        for line in similar.lines().skip(1) {
            let mut fields = line.split('\t');
            let (Some(a), Some(b), Some(score)) = (fields.next(), fields.next(), fields.next()) else {
                return Err(format!("not a pair of remarks: {line}"));
            };
            if score.parse::<f64>().map_err(|e| format!("{line}: {e}"))? >= min_score {
                groups.join(a, b);
            }
        }
        Ok(groups)
    }
}

/// Gives the records the works (their pages, e.g. `w-rfm-3`) of all versions of the remark.
pub fn assign(path: &Path, records: &mut [SearchRecord]) -> Result<(), String> {
    let read = |path: &Path| {
        fs::read_to_string(path).map_err(|e| format!("reading {} (run `make similar`): {e}", path.display()))
    };
    let min_path = path.with_file_name("min-score.txt");
    let min_score = read(&min_path)?.trim().parse().map_err(|e| format!("{}: {e}", min_path.display()))?;
    let mut groups = Groups::parse(&read(path)?, min_score)?;

    let mut group = |r: &SearchRecord| groups.group(&format!("{},{}", r.doc, r.page_refs.join("et")));
    let mut works: HashMap<usize, BTreeSet<String>> = HashMap::new();
    for r in records.iter().filter(|r| !r.works.is_empty()) {
        works.entry(group(r)).or_default().extend(r.works.iter().map(|w| w.page.clone()));
    }
    for r in records {
        if let Some(works) = works.get(&group(r)) {
            r.versions = works.iter().cloned().collect();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_of_versions_are_one_group() {
        let tsv = "a\tb\tscore\tshared\torder\nA,1\tB,1\t0.9\t5\t<\nB,1\tC,1\t0.7\t5\t<\nC,1\tD,1\t0.69\t5\t<\n";
        let mut groups = Groups::parse(tsv, 0.7).unwrap();
        assert_eq!(groups.group("A,1"), groups.group("C,1"));
        assert_ne!(groups.group("A,1"), groups.group("D,1"));
        assert_ne!(groups.group("E,1"), groups.group("D,1"));
        assert!(Groups::parse("a\tb\nA,1\tB,1\n", 0.7).is_err());
    }
}
