//! Spotify API inspector (C# diagnostics tab "Spotify API Inspector").
//! Calls are kept in a bounded in-memory buffer instead of flooding the log with polls.
use chrono::{DateTime, Utc};
use serde::Serialize;
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

const CAPACITY: usize = 500;
const SHOWN: usize = 100;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ApiCall {
    pub at: DateTime<Utc>,
    pub api: String,
    pub trigger: String,
    pub method: String,
    pub endpoint: String,
    pub status: Option<u16>,
    pub duration_ms: u64,
    pub retry_after_seconds: Option<u64>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InspectorSnapshot {
    pub calls: Vec<ApiCall>,
    pub calls_last_minute: usize,
    pub last_status: Option<u16>,
    pub last_retry_after_seconds: Option<u64>,
    pub methods: Vec<(String, usize)>,
}

fn buffer() -> &'static Mutex<VecDeque<ApiCall>> {
    static BUFFER: OnceLock<Mutex<VecDeque<ApiCall>>> = OnceLock::new();
    BUFFER.get_or_init(|| Mutex::new(VecDeque::with_capacity(CAPACITY)))
}

/// C# trigger classification ("Auslöser").
fn trigger(api: &str, method: &str, endpoint: &str) -> &'static str {
    if api == "OAuth" {
        "Verbindung"
    } else if method == "GET" && endpoint.starts_with("/me/player") {
        "Statusabfrage"
    } else if method == "GET" {
        "Datenabfrage"
    } else if endpoint.contains("/player") {
        "Steuerbefehl"
    } else {
        "API-Aufruf"
    }
}

/// Path relative to the API root without query (no ids of tokens in the query).
fn endpoint(url: &str) -> String {
    let path = url.split('?').next().unwrap_or_default();
    let path = path
        .split_once("://")
        .and_then(|(_, rest)| rest.split_once('/').map(|(_, p)| p))
        .unwrap_or(path);
    let path = path.strip_prefix("v1/").unwrap_or(path);
    format!("/{}", path.trim_start_matches('/'))
}

pub struct CallTimer {
    started: Instant,
    api: &'static str,
    method: String,
    url: String,
}

pub fn start(api: &'static str, method: &str, url: &str) -> CallTimer {
    CallTimer {
        started: Instant::now(),
        api,
        method: method.to_ascii_uppercase(),
        url: url.to_owned(),
    }
}

impl CallTimer {
    pub fn finish(self, status: Option<u16>, retry_after: Option<u64>, error: Option<String>) {
        let call = self.call(status, retry_after, error);
        let mut buffer = buffer().lock().unwrap();
        if buffer.len() == CAPACITY {
            buffer.pop_front();
        }
        buffer.push_back(call);
    }

    fn call(self, status: Option<u16>, retry_after: Option<u64>, error: Option<String>) -> ApiCall {
        let endpoint = endpoint(&self.url);
        ApiCall {
            at: Utc::now(),
            api: if self.api == "OAuth" {
                "OAuth"
            } else {
                "Web API"
            }
            .into(),
            trigger: trigger(self.api, &self.method, &endpoint).into(),
            method: self.method,
            endpoint,
            status,
            duration_ms: self.started.elapsed().as_millis() as u64,
            retry_after_seconds: retry_after,
            error: error.map(|e| ccs_core::redact::redact(&e)),
        }
    }

    pub fn response(self, response: &Result<reqwest::Response, reqwest::Error>) {
        match response {
            Ok(response) => {
                let retry = response
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.parse().ok());
                self.finish(Some(response.status().as_u16()), retry, None)
            }
            Err(error) => self.finish(None, None, Some(error.to_string())),
        }
    }
}

/// `filter`: "all", "get", "write", "errors" or "oauth".
pub fn snapshot(filter: &str) -> InspectorSnapshot {
    let all: Vec<ApiCall> = buffer().lock().unwrap().iter().cloned().collect();
    summarize(&all, filter)
}

fn summarize(all: &[ApiCall], filter: &str) -> InspectorSnapshot {
    let minute_ago = Utc::now() - chrono::Duration::seconds(60);
    let mut methods = BTreeMap::<String, usize>::new();
    for call in all {
        *methods
            .entry(format!("{} {}", call.method, call.endpoint))
            .or_default() += 1;
    }
    let mut methods: Vec<_> = methods.into_iter().collect();
    methods.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    methods.truncate(6);
    let last = all.last();
    InspectorSnapshot {
        calls_last_minute: all.iter().filter(|c| c.at >= minute_ago).count(),
        last_status: last.and_then(|c| c.status),
        last_retry_after_seconds: all.iter().rev().find_map(|c| c.retry_after_seconds),
        methods,
        calls: all
            .iter()
            .rev()
            .filter(|c| match filter {
                "get" => c.method == "GET",
                "write" => c.method != "GET",
                "errors" => c.status.is_none_or(|s| s >= 400),
                "oauth" => c.api == "OAuth",
                _ => true,
            })
            .take(SHOWN)
            .cloned()
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_filters_and_summarizes_calls() {
        let calls = vec![
            start(
                "Web API",
                "get",
                "https://api.spotify.com/v1/me/player/currently-playing?market=DE",
            )
            .call(Some(200), None, None),
            start(
                "Web API",
                "PUT",
                "https://api.spotify.com/v1/me/player/pause",
            )
            .call(Some(429), Some(3), None),
            start(
                "Web API",
                "GET",
                "https://api.spotify.com/v1/playlists/x/items",
            )
            .call(Some(200), None, None),
            start("OAuth", "POST", "https://accounts.spotify.com/api/token").call(
                None,
                None,
                Some("refresh_token=abc failed".into()),
            ),
        ];
        let all = summarize(&calls, "all");
        assert_eq!(all.calls.len(), 4);
        assert_eq!(all.calls[0].trigger, "Verbindung");
        assert_eq!(
            all.calls[0].error.as_deref(),
            Some("refresh_token=[REDACTED] failed")
        );
        assert_eq!(all.calls[3].endpoint, "/me/player/currently-playing");
        assert_eq!(all.calls[3].trigger, "Statusabfrage");
        assert_eq!(all.calls[2].trigger, "Steuerbefehl");
        assert_eq!(all.calls[1].trigger, "Datenabfrage");
        assert_eq!(all.calls_last_minute, 4);
        assert_eq!(all.last_retry_after_seconds, Some(3));
        assert_eq!(summarize(&calls, "get").calls.len(), 2);
        assert_eq!(summarize(&calls, "write").calls.len(), 2);
        assert_eq!(summarize(&calls, "errors").calls.len(), 2);
        assert_eq!(summarize(&calls, "oauth").calls.len(), 1);
        assert_eq!(all.methods.len(), 4);
    }
}
