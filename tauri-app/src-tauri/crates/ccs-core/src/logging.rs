//! Logging compatible with the C# `JsonLineAppLogger`:
//! `Logs/suite-yyyyMMdd.jsonl`, one camelCase JSON object per line
//! `{timestamp, level, category, message, exception, properties}`, secrets redacted,
//! rotation at 10 MB. Crash reports use the C# `CrashReports/crash-*.json` format.
use crate::redact::{is_sensitive_key, redact, REDACTED};
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use tracing::field::{Field, Visit};
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Layer};

pub const MAX_FILE_BYTES: u64 = 10 * 1024 * 1024;
pub const SESSION_MARKER: &str = "active-session.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    pub timestamp: DateTime<Local>,
    pub level: String,
    pub category: String,
    pub message: String,
    #[serde(default)]
    pub exception: Option<String>,
    #[serde(default)]
    pub properties: BTreeMap<String, serde_json::Value>,
}

impl LogEntry {
    /// C# copy/export format: `yyyy-MM-dd HH:mm:ss.fff [Level] Category: Message`.
    pub fn to_text(&self) -> String {
        let mut line = format!(
            "{} [{}] {}: {}",
            self.timestamp.format("%Y-%m-%d %H:%M:%S%.3f"),
            self.level,
            self.category,
            self.message
        );
        if let Some(exception) = self.exception.as_deref().filter(|e| !e.is_empty()) {
            line.push('\n');
            line.push_str(exception);
        }
        line
    }
}

fn level_name(level: &tracing::Level) -> &'static str {
    match *level {
        tracing::Level::TRACE => "Trace",
        tracing::Level::DEBUG => "Debug",
        tracing::Level::INFO => "Information",
        tracing::Level::WARN => "Warning",
        tracing::Level::ERROR => "Error",
    }
}

struct OpenFile {
    day: String,
    file: File,
    size: u64,
}

pub struct LogSink {
    dir: PathBuf,
    file: Mutex<Option<OpenFile>>,
    last_error: Mutex<Option<String>>,
}

impl LogSink {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            file: Mutex::new(None),
            last_error: Mutex::new(None),
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn last_error(&self) -> Option<String> {
        self.last_error.lock().unwrap().clone()
    }

    /// Redacts and appends one entry; failures are kept for the diagnostics page.
    pub fn write(&self, mut entry: LogEntry) {
        entry.message = redact(&entry.message);
        entry.exception = entry.exception.map(|e| redact(&e));
        for (key, value) in entry.properties.iter_mut() {
            if is_sensitive_key(key) {
                *value = serde_json::Value::String(REDACTED.into());
            } else if let Some(text) = value.as_str() {
                *value = serde_json::Value::String(redact(text));
            }
        }
        let result = self.append(&entry);
        *self.last_error.lock().unwrap() = result.err();
    }

    fn append(&self, entry: &LogEntry) -> Result<(), String> {
        let mut line = serde_json::to_vec(entry).map_err(|e| e.to_string())?;
        line.push(b'\n');
        let mut guard = self.file.lock().unwrap();
        let day = entry.timestamp.format("%Y%m%d").to_string();
        let path = self.dir.join(format!("suite-{day}.jsonl"));
        let reopen = guard.as_ref().is_none_or(|open| open.day != day);
        if reopen {
            std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
            let file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .map_err(|e| e.to_string())?;
            let size = file.metadata().map(|m| m.len()).unwrap_or_default();
            *guard = Some(OpenFile { day, file, size });
        }
        let open = guard.as_mut().unwrap();
        if open.size >= MAX_FILE_BYTES {
            let rotated = self.dir.join(format!(
                "suite-{}.jsonl",
                entry
                    .timestamp
                    .format("%Y%m%d-%H%M%S%.3f")
                    .to_string()
                    .replace('.', "")
            ));
            std::fs::rename(&path, rotated).map_err(|e| e.to_string())?;
            open.file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .map_err(|e| e.to_string())?;
            open.size = 0;
        }
        open.file.write_all(&line).map_err(|e| e.to_string())?;
        open.size += line.len() as u64;
        Ok(())
    }

    /// Newest entries first from the newest five `suite-*.jsonl` files (C# `ReadRecentAsync`).
    pub fn read_recent(&self, max: usize) -> Result<Vec<LogEntry>, String> {
        let mut files: Vec<(std::time::SystemTime, PathBuf)> = match std::fs::read_dir(&self.dir) {
            Ok(entries) => entries
                .flatten()
                .filter(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    name.starts_with("suite-") && name.ends_with(".jsonl")
                })
                .map(|e| {
                    (
                        e.metadata()
                            .and_then(|m| m.modified())
                            .unwrap_or(std::time::UNIX_EPOCH),
                        e.path(),
                    )
                })
                .collect(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(format!("Logs nicht lesbar: {e}")),
        };
        files.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
        let mut entries = vec![];
        for (_, path) in files.into_iter().take(5) {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            entries.extend(
                text.lines()
                    .filter_map(|line| serde_json::from_str::<LogEntry>(line).ok())
                    .filter(|e| !e.category.is_empty() && !e.message.is_empty()),
            );
        }
        entries.sort_by_key(|entry| std::cmp::Reverse(entry.timestamp));
        entries.truncate(max);
        Ok(entries)
    }
}

#[derive(Default)]
struct Fields {
    message: Option<String>,
    exception: Option<String>,
    properties: BTreeMap<String, serde_json::Value>,
}

impl Visit for Fields {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        self.record_str(field, &format!("{value:?}"));
    }
    fn record_str(&mut self, field: &Field, value: &str) {
        match field.name() {
            "message" => self.message = Some(value.to_owned()),
            "error" | "exception" => self.exception = Some(value.to_owned()),
            name => {
                self.properties
                    .insert(name.to_owned(), serde_json::Value::String(value.to_owned()));
            }
        }
    }
    fn record_i64(&mut self, field: &Field, value: i64) {
        self.properties.insert(field.name().into(), value.into());
    }
    fn record_u64(&mut self, field: &Field, value: u64) {
        self.properties.insert(field.name().into(), value.into());
    }
    fn record_f64(&mut self, field: &Field, value: f64) {
        self.properties.insert(field.name().into(), value.into());
    }
    fn record_bool(&mut self, field: &Field, value: bool) {
        self.properties.insert(field.name().into(), value.into());
    }
}

pub struct JsonLineLayer(pub Arc<LogSink>);

impl<S: tracing::Subscriber> Layer<S> for JsonLineLayer {
    fn on_event(&self, event: &tracing::Event<'_>, _ctx: Context<'_, S>) {
        let mut fields = Fields::default();
        event.record(&mut fields);
        let meta = event.metadata();
        let message = fields
            .message
            .or_else(|| fields.exception.clone())
            .unwrap_or_else(|| meta.name().to_owned());
        self.0.write(LogEntry {
            timestamp: Local::now(),
            level: level_name(meta.level()).into(),
            category: meta.target().to_owned(),
            message,
            exception: fields.exception,
            properties: fields.properties,
        });
    }
}

static SINK: OnceLock<Arc<LogSink>> = OnceLock::new();

/// The process-wide sink registered by `init_logging`.
pub fn sink() -> Option<Arc<LogSink>> {
    SINK.get().cloned()
}

pub fn init_logging(log_dir: &Path) -> Result<Arc<LogSink>, std::io::Error> {
    std::fs::create_dir_all(log_dir)?;
    let sink = SINK.get_or_init(|| Arc::new(LogSink::new(log_dir))).clone();
    let filter = || EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::fmt::layer()
                .json()
                .with_writer(std::io::stderr)
                .with_filter(filter()),
        )
        .with(JsonLineLayer(sink.clone()).with_filter(filter()))
        .try_init()
        .ok();
    Ok(sink)
}

/// C# `CrashReport` file shape.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct CrashReport {
    pub id: String,
    pub timestamp: DateTime<Local>,
    pub application_version: String,
    pub operating_system: String,
    pub runtime_version: String,
    pub process_architecture: String,
    pub exception_type: String,
    pub message: String,
    pub stack_trace: String,
    pub exception_text: String,
    pub context: String,
}

pub fn write_crash_report(
    dir: &Path,
    version: &str,
    kind: &str,
    message: &str,
    stack: &str,
    context: &str,
) -> Result<PathBuf, String> {
    let now = Local::now();
    let report = CrashReport {
        id: uuid::Uuid::new_v4().to_string(),
        timestamp: now,
        application_version: version.into(),
        operating_system: format!(
            "{} {}",
            std::env::consts::OS,
            sysinfo::System::os_version().unwrap_or_default()
        ),
        runtime_version: "Tauri/Rust".into(),
        process_architecture: std::env::consts::ARCH.into(),
        exception_type: kind.into(),
        message: redact(message),
        stack_trace: redact(stack),
        exception_text: redact(&format!("{kind}: {message}")),
        context: context.into(),
    };
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("crash-{}.json", now.format("%Y%m%d-%H%M%S-%3f")));
    crate::setup::write_atomic(&path, &report)?;
    Ok(path)
}

/// Writes a crash report for every panic and keeps the previous hook.
pub fn install_crash_reporter(dir: PathBuf, version: String) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "panic".into());
        let location = info.location().map(|l| l.to_string()).unwrap_or_default();
        let stack = std::backtrace::Backtrace::force_capture().to_string();
        let _ = write_crash_report(&dir, &version, "panic", &message, &stack, &location);
        previous(info);
    }));
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SessionMarker {
    process_id: u32,
    started_at: DateTime<Local>,
    version: String,
}

/// C# session marker: an existing marker means the previous run ended unexpectedly.
pub fn begin_session(root: &Path, crash_dir: &Path, version: &str) -> Option<PathBuf> {
    let marker = root.join(SESSION_MARKER);
    let crashed = std::fs::read(&marker)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<SessionMarker>(&bytes).ok())
        .and_then(|old| {
            write_crash_report(
                crash_dir,
                &old.version,
                "UnexpectedTermination",
                "Die vorherige Sitzung wurde unerwartet beendet.",
                "",
                &format!("Prozess {} gestartet {}", old.process_id, old.started_at),
            )
            .ok()
        });
    let _ = crate::setup::write_atomic(
        &marker,
        &SessionMarker {
            process_id: std::process::id(),
            started_at: Local::now(),
            version: version.into(),
        },
    );
    crashed
}

pub fn end_session(root: &Path) {
    let _ = std::fs::remove_file(root.join(SESSION_MARKER));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(message: &str) -> LogEntry {
        LogEntry {
            timestamp: Local::now(),
            level: "Information".into(),
            category: "Spotify.WebApi".into(),
            message: message.into(),
            exception: None,
            properties: BTreeMap::from([
                ("accessToken".into(), "abc".into()),
                ("endpoint".into(), "/v1/me?access_token=x".into()),
                ("statusCode".into(), 200.into()),
            ]),
        }
    }

    #[test]
    fn writes_csharp_json_lines_redacted_and_reads_newest_first() {
        let dir = tempfile::tempdir().unwrap();
        let sink = LogSink::new(dir.path());
        sink.write(entry("first Authorization: Bearer secret"));
        sink.write(entry("second"));
        let file = dir
            .path()
            .join(format!("suite-{}.jsonl", Local::now().format("%Y%m%d")));
        let text = std::fs::read_to_string(&file).unwrap();
        let first: serde_json::Value = serde_json::from_str(text.lines().next().unwrap()).unwrap();
        assert_eq!(first["level"], "Information");
        assert_eq!(first["category"], "Spotify.WebApi");
        assert_eq!(first["message"], "first Authorization: Bearer [REDACTED]");
        assert_eq!(first["properties"]["accessToken"], "[REDACTED]");
        assert_eq!(
            first["properties"]["endpoint"],
            "/v1/me?access_token=[REDACTED]"
        );
        assert_eq!(first["properties"]["statusCode"], 200);
        assert!(first["timestamp"].is_string());
        std::fs::write(dir.path().join("suite-20200101.jsonl"), "garbage\n{\"timestamp\":\"2020-01-01T00:00:00+00:00\",\"level\":\"Error\",\"category\":\"Old\",\"message\":\"old\"}\n").unwrap();
        let recent = sink.read_recent(10).unwrap();
        assert_eq!(recent[0].message, "second");
        assert_eq!(recent.last().unwrap().message, "old");
        assert_eq!(sink.read_recent(1).unwrap().len(), 1);
        assert!(recent[0]
            .to_text()
            .contains("[Information] Spotify.WebApi: second"));
    }

    #[test]
    fn rotates_at_the_size_limit() {
        let dir = tempfile::tempdir().unwrap();
        let sink = LogSink::new(dir.path());
        sink.write(entry("seed"));
        sink.file.lock().unwrap().as_mut().unwrap().size = MAX_FILE_BYTES;
        sink.write(entry("after rotation"));
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names.len(), 2, "{names:?}");
        assert!(sink.last_error().is_none());
    }

    #[test]
    fn crash_reports_and_unexpected_session_end_use_csharp_format() {
        let dir = tempfile::tempdir().unwrap();
        let crash = dir.path().join("CrashReports");
        assert!(begin_session(dir.path(), &crash, "8.0.0").is_none());
        // Simulate a hard termination: the marker is still there at the next start.
        let report = begin_session(dir.path(), &crash, "8.0.1").unwrap();
        let json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(report).unwrap()).unwrap();
        assert_eq!(json["ExceptionType"], "UnexpectedTermination");
        assert_eq!(json["ApplicationVersion"], "8.0.0");
        end_session(dir.path());
        assert!(!dir.path().join(SESSION_MARKER).exists());
        let path = write_crash_report(&crash, "8.0.1", "panic", "token=abc", "", "ctx").unwrap();
        let json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(json["Message"], "token=[REDACTED]");
    }
}
