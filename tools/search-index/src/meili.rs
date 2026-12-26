//! Minimal Meilisearch REST client and the atomic full-reindex flow.
//!
//! The site is rebuilt from scratch on every deploy, so the index must be a complete,
//! orphan-free rebuild. We build into a throwaway `<prefix>-build` index and then atomically
//! `swap-indexes` it with the live `<prefix>` index, so searchers always hit a complete index
//! and a half-finished build can never corrupt the live one.
//!
//! Transient failures (connection errors, timeouts, 429/502/503/504) are retried at two levels:
//! requests that are safe to repeat are re-sent with backoff, and the whole build-then-swap run
//! is retried, which is safe because every run rebuilds the build index from scratch.

use crate::record::{SearchRecord, IMAGE_MARK, IMAGE_MARKS};
use reqwest::blocking::Client;
use reqwest::StatusCode;
use serde_json::{json, Value};
use std::thread::sleep;
use std::time::{Duration, Instant};

const BATCH_SIZE: usize = 5_000;
const TASK_TIMEOUT: Duration = Duration::from_secs(600);
/// Backoff (seconds) between re-sends of a retryable request after a transient failure.
/// About 2.5 minutes in total, enough to ride out a short Meilisearch restart.
const REQUEST_RETRY_DELAYS: [u64; 9] = [1, 2, 4, 8, 16, 30, 30, 30, 30];
/// Backoff (seconds) between full reindex runs, if a run still fails.
const RUN_RETRY_DELAYS: [u64; 2] = [30, 60];

/// Whether a request may be re-sent after a transient failure. Only requests whose repetition is
/// harmless qualify: reads, settings updates, and document adds (which replace by primary key).
/// Creating, deleting, and swapping indexes are not re-sent: if the first attempt reached the
/// server, a repeat enqueues a duplicate task that fails (create/delete), or worse, swaps the
/// indexes back (swap). Those are covered by retrying the whole run instead.
#[derive(Clone, Copy, PartialEq)]
enum Retry {
    Yes,
    No,
}

fn is_transient_status(status: StatusCode) -> bool {
    matches!(
        status,
        StatusCode::TOO_MANY_REQUESTS
            | StatusCode::BAD_GATEWAY
            | StatusCode::SERVICE_UNAVAILABLE
            | StatusCode::GATEWAY_TIMEOUT
    )
}

struct Meili {
    client: Client,
    host: String,
    key: String,
}

impl Meili {
    fn new(host: &str, key: &str) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(120))
            .build()
            .expect("building HTTP client");
        Meili {
            client,
            host: host.trim_end_matches('/').to_string(),
            key: key.to_string(),
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.host, path)
    }

    /// Send a request, treat any non-2xx as an error (surfacing the response body), and parse
    /// the JSON body. `allow_404` lets callers distinguish "missing" from a real failure.
    /// With `Retry::Yes`, transient failures are retried with backoff before giving up.
    fn send(
        &self,
        builder: reqwest::blocking::RequestBuilder,
        allow_404: bool,
        retry: Retry,
    ) -> Result<(StatusCode, Value), String> {
        let builder = builder.bearer_auth(&self.key);
        let mut delays = REQUEST_RETRY_DELAYS.iter();
        let resp = loop {
            // JSON bodies are buffered, so the builder can always be cloned for a re-send.
            let attempt = builder.try_clone().expect("cloning a request with a buffered body");
            let error = match attempt.send() {
                Ok(resp) if !is_transient_status(resp.status()) => break resp,
                Ok(resp) => {
                    let status = resp.status();
                    format!("Meilisearch returned {status}: {}", resp.text().unwrap_or_default())
                }
                Err(e) if e.is_timeout() || e.is_connect() => format!("request failed: {e}"),
                Err(e) => return Err(format!("request failed: {e}")),
            };
            match delays.next() {
                Some(&secs) if retry == Retry::Yes => {
                    eprintln!("  transient error ({error}); retrying in {secs}s");
                    sleep(Duration::from_secs(secs));
                }
                _ => return Err(error),
            }
        };
        let status = resp.status();
        if status == StatusCode::NOT_FOUND && allow_404 {
            return Ok((status, Value::Null));
        }
        let body = resp.text().map_err(|e| format!("reading response body: {e}"))?;
        if !status.is_success() {
            return Err(format!("Meilisearch returned {status}: {body}"));
        }
        let value = if body.is_empty() {
            Value::Null
        } else {
            serde_json::from_str(&body).map_err(|e| format!("parsing response: {e} (body: {body})"))?
        };
        Ok((status, value))
    }

    fn index_exists(&self, uid: &str) -> Result<bool, String> {
        let (status, _) = self.send(self.client.get(self.url(&format!("/indexes/{uid}"))), true, Retry::Yes)?;
        Ok(status != StatusCode::NOT_FOUND)
    }

    fn create_index(&self, uid: &str) -> Result<(), String> {
        let (_, v) = self.send(
            self.client
                .post(self.url("/indexes"))
                .json(&json!({ "uid": uid, "primaryKey": "id" })),
            false,
            Retry::No,
        )?;
        self.wait_task(task_uid(&v)?)
    }

    fn delete_index(&self, uid: &str) -> Result<(), String> {
        let (_, v) = self.send(self.client.delete(self.url(&format!("/indexes/{uid}"))), false, Retry::No)?;
        self.wait_task(task_uid(&v)?)
    }

    /// Ensure an index exists (create it empty if not). Needed for the live index so the
    /// first-ever run has something to swap against.
    fn ensure_index(&self, uid: &str) -> Result<(), String> {
        if !self.index_exists(uid)? {
            eprintln!("Creating index {uid}");
            self.create_index(uid)?;
        }
        Ok(())
    }

    /// Drop and recreate an index so it starts from a clean, empty state.
    fn recreate_index(&self, uid: &str) -> Result<(), String> {
        if self.index_exists(uid)? {
            self.delete_index(uid)?;
        }
        self.create_index(uid)
    }

    fn update_settings(&self, uid: &str, settings: &Value) -> Result<(), String> {
        let (_, v) = self.send(
            self.client
                .patch(self.url(&format!("/indexes/{uid}/settings")))
                .json(settings),
            false,
            Retry::Yes,
        )?;
        self.wait_task(task_uid(&v)?)
    }

    fn add_documents(&self, uid: &str, batch: &[&SearchRecord]) -> Result<u64, String> {
        let (_, v) = self.send(
            self.client
                .post(self.url(&format!("/indexes/{uid}/documents")))
                .json(batch),
            false,
            Retry::Yes,
        )?;
        task_uid(&v)
    }

    fn swap(&self, a: &str, b: &str) -> Result<(), String> {
        let (_, v) = self.send(
            self.client
                .post(self.url("/swap-indexes"))
                .json(&json!([{ "indexes": [a, b] }])),
            false,
            Retry::No,
        )?;
        self.wait_task(task_uid(&v)?)
    }

    /// Poll a task until it succeeds; error (with Meilisearch's own message) if it fails.
    fn wait_task(&self, uid: u64) -> Result<(), String> {
        let start = Instant::now();
        loop {
            let (_, v) = self.send(self.client.get(self.url(&format!("/tasks/{uid}"))), false, Retry::Yes)?;
            match v.get("status").and_then(Value::as_str) {
                Some("succeeded") => return Ok(()),
                Some("failed") | Some("canceled") => {
                    return Err(format!("task {uid} failed: {}", v.get("error").unwrap_or(&v)));
                }
                _ => {}
            }
            if start.elapsed() > TASK_TIMEOUT {
                return Err(format!("task {uid} did not finish within {TASK_TIMEOUT:?}"));
            }
            sleep(Duration::from_millis(400));
        }
    }
}

fn task_uid(v: &Value) -> Result<u64, String> {
    v.get("taskUid")
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("no taskUid in response: {v}"))
}

/// Index settings applied to the build index (carried to the live index by the swap).
fn settings() -> Value {
    json!({
        "searchableAttributes": ["content", "page_refs", "doc"],
        // `has:` in a search filters by `has`, `mark:` by `marks`, `version:` by `versions`, `in:`
        // by `doctype`, `doc`, `page_refs` and `works.page` (site/static/js/search-query.js).
        // `years` is for the chart of the results (site/static/js/search.js).
        "filterableAttributes": [
            "language", "doctype", "doc", "doc_slug", "date_sort", "works.code", "works.page",
            "page_refs", "has", "marks", "versions", "years"
        ],
        // The orderings of the Nachlass Map, by which the site sorts equally relevant hits
        // (`sort` comes after the relevance rules below).
        "sortableAttributes": ["date_sort", "order_date", "order_name", "order_format"],
        // Relevance, then document + page order (`ord`) breaks every remaining tie.
        // `attribute`/`exactness` omitted: both boost the term's position within the remark,
        // which fights document order. `sort` is an inert hook for a future date sort.
        "rankingRules": ["words", "typo", "proximity", "sort", "ord:asc"],
        // Tight: short query words (e.g. surnames like "Gödel") must match exactly, so they
        // don't fuzzy-match unrelated words ("Gobelin"). Prefix completion still works.
        "typoTolerance": { "minWordSizeForTypos": { "oneTypo": 8, "twoTypos": 12 } },
        // Every hit, not just the first 1000 (Meilisearch's default): the search's map view
        // (site/static/js/search.js) marks all matching remarks. Above the number of records
        // (one per remark and language).
        "pagination": { "maxTotalHits": 200000 },
        // The number of documents with hits (`facets: ["doc"]`), for all of them.
        "faceting": { "maxValuesPerFacet": 1000 },
        // No stop words: in a phrase the index would accept any word in their place, so that
        // "nach der Regel" also found "nach einer Regel". Outside phrases, search.js leaves the
        // most common ones out of the search.
        "stopWords": [],
        // The formulas and drawings in the text (`record.rs`).
        "separatorTokens": (0..IMAGE_MARKS)
            .filter_map(|i| char::from_u32(IMAGE_MARK + i))
            .map(String::from)
            .collect::<Vec<_>>()
    })
}

/// Full reindex, retrying the whole run if it fails. Safe to repeat: each run recreates the
/// build index from scratch, and swapping a complete build in again just re-publishes it.
pub fn reindex(host: &str, key: &str, prefix: &str, records: &[SearchRecord]) -> Result<(), String> {
    let meili = Meili::new(host, key);
    let mut delays = RUN_RETRY_DELAYS.iter();
    loop {
        match reindex_once(&meili, prefix, records) {
            Ok(()) => return Ok(()),
            Err(e) => match delays.next() {
                Some(&secs) => {
                    eprintln!("Reindex failed ({e}); retrying the whole run in {secs}s");
                    sleep(Duration::from_secs(secs));
                }
                None => {
                    return Err(format!(
                        "reindex failed after {} attempts: {e}",
                        RUN_RETRY_DELAYS.len() + 1
                    ))
                }
            },
        }
    }
}

/// One full reindex: ensure the live index exists, rebuild into `<prefix>-build`, then swap.
fn reindex_once(meili: &Meili, prefix: &str, records: &[SearchRecord]) -> Result<(), String> {
    let live = prefix.to_string();
    let build = format!("{prefix}-build");

    meili.ensure_index(&live)?;
    eprintln!("Rebuilding into {build}");
    meili.recreate_index(&build)?;
    meili.update_settings(&build, &settings())?;

    let refs: Vec<&SearchRecord> = records.iter().collect();
    let mut tasks = Vec::new();
    for (i, chunk) in refs.chunks(BATCH_SIZE).enumerate() {
        let uid = meili.add_documents(&build, chunk)?;
        tasks.push(uid);
        eprintln!("  queued batch {} ({} docs, task {uid})", i + 1, chunk.len());
    }
    for uid in tasks {
        meili.wait_task(uid)?;
    }

    eprintln!("Swapping {build} into {live}");
    meili.swap(&live, &build)?;
    eprintln!("Done: {} documents live in {live}.", records.len());
    Ok(())
}
