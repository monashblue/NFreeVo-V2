use nfreevo_store::db::connect_db;
use nfreevo_store::documents::{add_document, NewDocument};
use nfreevo_store::project::create_project;
use rusqlite::Connection;
use tempfile::TempDir;

pub fn project() -> (TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("uji.qdaproj");
    create_project(&path, "Uji", "Peneliti", "", false).unwrap();
    let conn = connect_db(&path).unwrap();
    (dir, conn)
}

pub fn doc(conn: &Connection, content: &str) -> i64 {
    add_document(
        conn,
        &NewDocument { name: "wawancara", source_format: "txt", original_name: "w.txt", content, folder_id: None },
    )
    .unwrap()
}

#[allow(dead_code)]
pub fn backups(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "bak"))
        .collect()
}
