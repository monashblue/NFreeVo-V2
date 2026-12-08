use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::Connection;

use crate::error::{Error, Result};

const LOCK_SUFFIX: &str = ".lock";

/// Every connection gets the project's durability settings.
pub fn connect_db(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path)?;
    conn.busy_timeout(Duration::from_millis(5000))?;
    conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = DELETE; PRAGMA synchronous = FULL;")?;
    Ok(conn)
}

/// Schema number that `PRAGMA user_version` holds after the newest migration.
pub const SCHEMA_VERSION: i64 = 6;

pub fn initialize_schema(conn: &Connection) -> Result<()> {
    conn.execute_batch(include_str!("../migrations/001_init.sql"))?;
    migrate_from(conn, 1)
}

fn apply_migration(conn: &Connection, sql: &str) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute_batch(sql)?;
    tx.commit()?;
    Ok(())
}

/// Applies every migration newer than `version`, each in its own transaction.
fn migrate_from(conn: &Connection, version: i64) -> Result<()> {
    if version < 2 {
        apply_migration(conn, include_str!("../migrations/002_cases.sql"))?;
    }
    if version < 3 {
        apply_migration(conn, include_str!("../migrations/003_history.sql"))?;
    }
    if version < 4 {
        apply_migration(conn, include_str!("../migrations/004_classification.sql"))?;
    }
    if version < 5 {
        apply_migration(conn, include_str!("../migrations/005_category_history_summary.sql"))?;
    }
    if version < 6 {
        apply_migration(conn, include_str!("../migrations/006_saved_query.sql"))?;
    }
    Ok(())
}

pub fn schema_version(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

/// Brings an older project file up to the current schema, after a backup of the old file.
/// Returns the backup path when anything changed, `None` when the file was already current.
pub fn upgrade_project(conn: &Connection) -> Result<Option<PathBuf>> {
    let version = schema_version(conn)?;
    if version >= SCHEMA_VERSION {
        return Ok(None);
    }
    let backup = match conn.path() {
        Some(source) => backup_database(conn, Path::new(source))?,
        None => None,
    };
    migrate_from(conn, version)?;
    Ok(backup)
}

pub(crate) fn unique_stamp() -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    format!("{}-{:09}", now.as_secs(), now.subsec_nanos())
}

/// Copies the database next to `source` as `<name>.<timestamp>.bak`. `None` if `source` does not exist.
pub fn backup_database(conn: &Connection, source: &Path) -> Result<Option<PathBuf>> {
    if !source.exists() {
        return Ok(None);
    }
    let name = source.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let target = source.with_file_name(format!("{name}.{}.bak", unique_stamp()));
    conn.execute("VACUUM INTO ?1", [target.to_string_lossy().as_ref()])?;
    Ok(Some(target))
}

/// Backups that `backup_database` made for `source`, oldest first.
pub fn list_backups(source: &Path) -> Vec<PathBuf> {
    let Some(name) = source.file_name().map(|n| n.to_string_lossy().into_owned()) else {
        return Vec::new();
    };
    let dir = source.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let prefix = format!("{name}.");
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let mut found: Vec<(String, PathBuf)> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let file = e.file_name().to_string_lossy().into_owned();
            let stamp = file.strip_prefix(&prefix)?.strip_suffix(".bak")?.to_string();
            let (secs, nanos) = stamp.split_once('-')?;
            (digits(secs) && digits(nanos)).then(|| (stamp.clone(), e.path()))
        })
        .collect();
    // Stamps have fixed-width seconds and nanoseconds, so text order is time order.
    found.sort();
    found.into_iter().map(|(_, path)| path).collect()
}

/// Removes the oldest backups of `source` beyond `keep`. Best effort; returns how many went.
pub fn prune_backups(source: &Path, keep: usize) -> usize {
    let all = list_backups(source);
    let extra = all.len().saturating_sub(keep);
    all.into_iter().take(extra).filter(|p| fs::remove_file(p).is_ok()).count()
}

pub fn quick_check(conn: &Connection) -> Result<(bool, String)> {
    let result: String = conn.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
    Ok((result == "ok", result))
}

pub(crate) fn temp_name(prefix: &str) -> String {
    format!("{prefix}{}.tmp", unique_stamp())
}

fn host_name() -> String {
    ["COMPUTERNAME", "HOSTNAME"]
        .iter()
        .find_map(|key| std::env::var(key).ok().filter(|v| !v.is_empty()))
        .unwrap_or_else(|| "unknown".to_string())
}

/// Resolves symlinks and `..` even when the file does not exist yet.
pub(crate) fn resolve(path: &Path) -> PathBuf {
    if let Ok(full) = path.canonicalize() {
        return full;
    }
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    match (parent.canonicalize(), path.file_name()) {
        (Ok(dir), Some(name)) => dir.join(name),
        _ => path.to_path_buf(),
    }
}

/// Exclusive sidecar lock (`<project>.lock`). It is never taken over automatically,
/// and it is released when dropped.
pub struct ProjectLock {
    project_path: PathBuf,
    lock_path: PathBuf,
    acquired: bool,
}

impl ProjectLock {
    pub fn for_project(project_path: &Path) -> Self {
        let project_path = resolve(project_path);
        let mut lock_name: OsString = project_path.clone().into_os_string();
        lock_name.push(LOCK_SUFFIX);
        Self { project_path, lock_path: PathBuf::from(lock_name), acquired: false }
    }

    pub fn acquire(&mut self) -> Result<()> {
        let created_at = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        let payload = serde_json::json!({
            "pid": std::process::id(),
            "host": host_name(),
            "created_at_unix": created_at,
            "project": self.project_path.to_string_lossy(),
        });
        let mut file = match OpenOptions::new().write(true).create_new(true).open(&self.lock_path) {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                let details = fs::read_to_string(&self.lock_path)
                    .unwrap_or_else(|_| "lock file tidak dapat dibaca".to_string());
                return Err(Error::Locked(format!(
                    "Proyek tampaknya sedang dibuka. Lock: {}. Detail: {}",
                    self.lock_path.display(),
                    details.trim()
                )));
            }
            Err(e) => return Err(e.into()),
        };
        let written = file.write_all(payload.to_string().as_bytes()).and_then(|_| file.sync_all());
        if let Err(e) = written {
            let _ = fs::remove_file(&self.lock_path);
            return Err(e.into());
        }
        self.acquired = true;
        Ok(())
    }

    /// Removes the lock file only if this process wrote it.
    pub fn release(&mut self) {
        if !self.acquired {
            return;
        }
        self.acquired = false;
        let mine = fs::read_to_string(&self.lock_path)
            .ok()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .is_some_and(|v| {
                v["pid"].as_u64() == Some(u64::from(std::process::id())) && v["host"] == host_name()
            });
        if mine {
            let _ = fs::remove_file(&self.lock_path);
        }
    }
}

impl Drop for ProjectLock {
    fn drop(&mut self) {
        self.release();
    }
}
