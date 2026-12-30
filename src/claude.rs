use crate::{Limit, Result, Usage, home};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct Cache {
    sessions: Map<String, Value>,
    five_hour: Option<Limit>,
    seven_day: Option<Limit>,
    seen: Option<i64>,
}

#[derive(Deserialize)]
struct StatusLine {
    session_id: Option<String>,
    cost: Option<Cost>,
    rate_limits: Option<Map<String, Value>>,
}

#[derive(Deserialize)]
struct Cost {
    total_api_duration_ms: Option<Value>,
}

#[derive(Deserialize)]
struct RateLimits {
    five_hour: Option<Window>,
    seven_day: Option<Window>,
}

#[derive(Deserialize)]
struct Window {
    used_percentage: Option<f64>,
    resets_at: Option<i64>,
}

impl Window {
    fn limit(self) -> Option<Limit> {
        Some(Limit {
            used: self.used_percentage?,
            reset: self.resets_at.filter(|reset| *reset != 0)?,
        })
    }
}

fn cache_path() -> Result<PathBuf> {
    Ok(home()?.join(".cache/herdr-usage/claude.json"))
}

fn read_cache(path: &Path) -> Result<Option<Cache>> {
    match File::open(path) {
        Ok(file) => Ok(Some(serde_json::from_reader(BufReader::new(file))?)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

pub fn collect() -> Result<Option<Usage>> {
    Ok(read_cache(&cache_path()?)?.map(|cache| Usage {
        h: cache.five_hour,
        w: cache.seven_day,
        seen: cache.seen,
    }))
}

pub fn statusline() -> Result<()> {
    let input: StatusLine = serde_json::from_reader(io::stdin().lock())?;
    let Some(limits) = input.rate_limits else {
        return Ok(());
    };
    if limits.is_empty() {
        return Ok(());
    }
    let limits = serde_json::from_value(Value::Object(limits))?;

    let session = input.session_id.filter(|id| !id.is_empty()).unwrap_or_else(|| "?".into());
    let duration = input.cost.and_then(|cost| cost.total_api_duration_ms);
    let path = cache_path()?;
    let directory = path.parent().expect("cache path has a parent");
    fs::create_dir_all(directory)?;
    // Multiple Claude sessions can report at once. Hold the lock across read and write.
    let lock = OpenOptions::new().write(true).create(true).truncate(false)
        .open(directory.join("claude.lock"))?;
    lock.lock()?;

    let mut cache = read_cache(&path)?.unwrap_or_default();
    if !update_cache(&mut cache, session, duration, limits) {
        return Ok(());
    }
    cache.seen = Some(i64::try_from(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())?);
    write_cache(&path, directory, &cache)
}

fn update_cache(cache: &mut Cache, session: String, duration: Option<Value>, limits: RateLimits) -> bool {
    // Idle sessions can redraw with an old usage snapshot.
    if duration.is_some() && cache.sessions.get(&session) == duration.as_ref() {
        return false;
    }

    cache.sessions.shift_remove(&session);
    cache.sessions.insert(session, duration.unwrap_or(Value::Null));
    let excess = cache.sessions.len().saturating_sub(50);
    let oldest: Vec<_> = cache.sessions.keys().take(excess).cloned().collect();
    for session in oldest {
        cache.sessions.shift_remove(&session);
    }

    if let Some(limit) = limits.five_hour.and_then(Window::limit) {
        cache.five_hour = Some(limit);
    }
    if let Some(limit) = limits.seven_day.and_then(Window::limit) {
        cache.seven_day = Some(limit);
    }
    true
}

fn write_cache(path: &Path, directory: &Path, cache: &Cache) -> Result<()> {
    let mut temporary = tempfile::NamedTempFile::new_in(directory)?;
    serde_json::to_writer(temporary.as_file_mut(), cache)?;
    temporary.persist(path)?;
    Ok(())
}
