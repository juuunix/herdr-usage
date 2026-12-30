use crate::{Limit, Result, Usage, home};
use chrono::{DateTime, FixedOffset};
use serde::Deserialize;
use serde_json::{Map, Value};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const RECENT_FILES: usize = 8;
const TAIL_BYTES: u64 = 1_000_000;

#[derive(Deserialize)]
struct Event {
    timestamp: String,
    payload: Payload,
}

#[derive(Deserialize)]
struct Payload {
    rate_limits: Map<String, Value>,
}

#[derive(Deserialize)]
struct RateLimits {
    limit_id: Option<String>,
    primary: Option<Window>,
    secondary: Option<Window>,
}

#[derive(Deserialize)]
struct Window {
    used_percent: Option<f64>,
    resets_at: Option<i64>,
    window_minutes: Option<i64>,
}

struct Snapshot {
    timestamp: DateTime<FixedOffset>,
    limits: RateLimits,
}

pub fn collect() -> Result<Option<Usage>> {
    let root = match std::env::var_os("CODEX_HOME").filter(|path| !path.is_empty()) {
        Some(path) => PathBuf::from(path),
        None => home()?.join(".codex"),
    };

    let mut latest: Option<Snapshot> = None;
    for path in recent_sessions(&root)? {
        let Some(snapshot) = last_snapshot(&path)? else {
            continue;
        };
        if latest.as_ref().is_none_or(|current| snapshot.timestamp > current.timestamp) {
            latest = Some(snapshot);
        }
    }
    latest.map(usage).transpose()
}

fn recent_sessions(root: &Path) -> Result<Vec<PathBuf>> {
    let root = root.to_str().ok_or_else(|| io::Error::other("CODEX_HOME is not UTF-8"))?;
    let pattern = format!("{}/sessions/*/*/*/*.jsonl", glob::Pattern::escape(root));
    let mut sessions: Vec<(SystemTime, PathBuf)> = Vec::new();
    for entry in glob::glob(&pattern)? {
        let path = entry?;
        match path.metadata().and_then(|metadata| metadata.modified()) {
            Ok(modified) => sessions.push((modified, path)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error.into()),
        }
    }
    sessions.sort_by(|left, right| right.0.cmp(&left.0));
    Ok(sessions.into_iter().take(RECENT_FILES).map(|(_, path)| path).collect())
}

fn last_snapshot(path: &Path) -> Result<Option<Snapshot>> {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let end = file.metadata()?.len();
    file.seek(SeekFrom::Start(end.saturating_sub(TAIL_BYTES)))?;
    let mut tail = Vec::new();
    file.take(TAIL_BYTES).read_to_end(&mut tail)?;
    Ok(tail.rsplit(|byte| *byte == b'\n').find_map(parse_snapshot))
}

fn parse_snapshot(line: &[u8]) -> Option<Snapshot> {
    // A tail can begin or end in the middle of a JSONL record.
    if !line.windows(b"\"rate_limits\"".len()).any(|part| part == b"\"rate_limits\"") {
        return None;
    }
    let event: Event = serde_json::from_slice(line).ok()?;
    if event.payload.rate_limits.is_empty() {
        return None;
    }
    let limits: RateLimits = serde_json::from_value(Value::Object(event.payload.rate_limits)).ok()?;
    if limits.limit_id.as_deref().is_some_and(|id| id != "codex") {
        return None;
    }
    let timestamp = DateTime::parse_from_rfc3339(&event.timestamp).ok()?;
    Some(Snapshot { timestamp, limits })
}

fn usage(snapshot: Snapshot) -> Result<Usage> {
    let mut usage = Usage { seen: Some(snapshot.timestamp.timestamp()), ..Usage::default() };
    for window in [snapshot.limits.primary, snapshot.limits.secondary].into_iter().flatten() {
        let Some(reset) = window.resets_at.filter(|reset| *reset != 0) else {
            continue;
        };
        let used = window.used_percent.ok_or_else(|| io::Error::other("missing used_percent"))?;
        let limit = Some(Limit { used, reset });
        if window.window_minutes.unwrap_or(0) <= 1440 {
            usage.h = limit;
        } else {
            usage.w = limit;
        }
    }
    Ok(usage)
}
