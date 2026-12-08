use std::fs;
use std::path::Path;

use nfreevo_core::textnorm::normalize_metadata;
use rusqlite::{Connection, OptionalExtension};

use crate::db::{
    backup_database, connect_db, initialize_schema, quick_check, resolve, temp_name, unique_stamp, ProjectLock,
};
use crate::error::{invalid, Error, Result};

pub const PROJECT_EXTENSION: &str = ".qdaproj";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectProperties {
    pub title: String,
    pub researcher: String,
    pub description: String,
    pub created_at: String,
    pub updated_at: String,
}

/// Makes a recoverable copy even when the old file is damaged.
fn backup_existing_file(path: &Path) -> Result<()> {
    if let Ok(old) = connect_db(path) {
        if let Ok(Some(_)) = backup_database(&old, path) {
            return Ok(());
        }
    }
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    fs::copy(path, path.with_file_name(format!("{name}.{}.bak", unique_stamp())))?;
    Ok(())
}

fn write_new_project(temp: &Path, title: &str, researcher: &str, description: &str) -> Result<()> {
    let conn = connect_db(temp)?;
    initialize_schema(&conn)?;
    conn.execute(
        "INSERT INTO project(id,title,researcher,description) VALUES(1,?1,?2,?3)",
        [normalize_metadata(Some(title)), normalize_metadata(Some(researcher)), normalize_metadata(Some(description))],
    )?;
    let (ok, detail) = quick_check(&conn)?;
    if !ok {
        return Err(Error::Invalid(detail));
    }
    Ok(())
}

/// Builds the project in a sibling temp file, then replaces the target in one step.
pub fn create_project(path: &Path, title: &str, researcher: &str, description: &str, overwrite: bool) -> Result<()> {
    let target = resolve(path);
    if let Some(dir) = target.parent() {
        fs::create_dir_all(dir)?;
    }
    if target.exists() && !overwrite {
        return Err(Error::Io(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            target.display().to_string(),
        )));
    }
    let mut lock = ProjectLock::for_project(&target);
    lock.acquire()?;
    let name = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let temp = target.with_file_name(format!(".{name}.{}", temp_name("")));
    let built = write_new_project(&temp, title, researcher, description).and_then(|_| {
        if target.exists() {
            backup_existing_file(&target)?;
        }
        fs::rename(&temp, &target).map_err(Error::from)
    });
    let _ = fs::remove_file(&temp);
    lock.release();
    built
}

/// `(true, title)` for a healthy project, `(false, reason)` otherwise.
pub fn validate_project(path: &Path) -> (bool, String) {
    let check = || -> Result<(bool, String)> {
        let target = resolve(path);
        if !target.is_file() {
            return Ok((false, "Berkas proyek tidak ditemukan.".to_string()));
        }
        let conn = connect_db(&target)?;
        let (ok, _) = quick_check(&conn)?;
        let title: Option<String> =
            conn.query_row("SELECT title FROM project WHERE id=1", [], |r| r.get(0)).optional()?;
        Ok(match title {
            Some(title) if ok => (true, title),
            _ => (false, "Berkas bukan proyek NFreeVo yang valid atau rusak.".to_string()),
        })
    };
    check().unwrap_or_else(|e| (false, e.to_string()))
}

pub fn get_project_properties(conn: &Connection) -> Result<ProjectProperties> {
    conn.query_row(
        "SELECT title,COALESCE(researcher,''),COALESCE(description,''),created_at,updated_at FROM project WHERE id=1",
        [],
        |r| {
            Ok(ProjectProperties {
                title: r.get(0)?,
                researcher: r.get(1)?,
                description: r.get(2)?,
                created_at: r.get(3)?,
                updated_at: r.get(4)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| Error::Invalid("Metadata proyek tidak ditemukan.".to_string()))
}

pub fn update_project_properties(conn: &Connection, title: &str, researcher: &str, description: &str) -> Result<()> {
    let title = normalize_metadata(Some(title));
    if title.is_empty() {
        return invalid("Judul proyek wajib diisi.");
    }
    conn.execute(
        "UPDATE project SET title=?1,researcher=?2,description=?3,updated_at=datetime('now') WHERE id=1",
        [title, normalize_metadata(Some(researcher)), normalize_metadata(Some(description))],
    )?;
    Ok(())
}

/// Heuristic only: it does not claim to detect every sync provider (for example a
/// Google Drive mounted as a drive letter). Folder names are matched, not the file name.
pub fn warn_if_cloud_synced(path: &Path) -> bool {
    const PREFIXES: [&str; 5] = ["onedrive", "dropbox", "icloud", "google drive", "googledrive"];
    const EXACT: [&str; 2] = ["box", "syncthing"];
    let full = resolve(path).to_string_lossy().replace('\\', "/").to_lowercase();
    let mut parts: Vec<&str> = full.split('/').collect();
    parts.pop();
    parts.iter().any(|p| PREFIXES.iter().any(|x| p.starts_with(x)) || EXACT.contains(p))
}
