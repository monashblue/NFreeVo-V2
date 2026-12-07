mod common;
use common::{backups, doc, project};
use nfreevo_store::db::{list_backups, prune_backups};
use nfreevo_store::project::{update_project_properties, warn_if_cloud_synced};
use nfreevo_store::view::{note_delete, note_new, snapshot};
use std::path::Path;

#[test]
fn cloud_warning_matches_folder_names_not_the_file_name() {
    assert!(warn_if_cloud_synced(Path::new("C:/Users/a/OneDrive - Universitas Airlangga/p.qdaproj")));
    assert!(warn_if_cloud_synced(Path::new("C:/Users/a/Dropbox/skripsi/p.qdaproj")));
    assert!(!warn_if_cloud_synced(Path::new("C:/Users/a/Documents/onedrive.qdaproj")));
    assert!(!warn_if_cloud_synced(Path::new("C:/Users/a/Documents/boxing/p.qdaproj")));
}

#[test]
fn prune_keeps_the_newest_and_leaves_other_files_alone() {
    let (dir, _c) = project();
    let source = dir.path().join("uji.qdaproj");
    for stamp in ["1700000000-000000001", "1700000001-000000001", "1700000002-000000001"] {
        std::fs::write(dir.path().join(format!("uji.qdaproj.{stamp}.bak")), b"x").unwrap();
    }
    std::fs::write(dir.path().join("uji.qdaproj.catatan.bak"), b"x").unwrap();
    std::fs::write(dir.path().join("lain.qdaproj.1700000000-000000001.bak"), b"x").unwrap();

    assert_eq!(prune_backups(&source, 2), 1);

    let left: Vec<String> =
        list_backups(&source).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(left, ["uji.qdaproj.1700000001-000000001.bak", "uji.qdaproj.1700000002-000000001.bak"]);
    assert!(dir.path().join("uji.qdaproj.catatan.bak").exists());
    assert!(dir.path().join("lain.qdaproj.1700000000-000000001.bak").exists());
}

#[test]
fn snapshot_reports_properties_and_backup_count() {
    let (dir, c) = project();
    update_project_properties(&c, " Literasi ", "Anom", "catatan\r\nproyek").unwrap();
    assert!(update_project_properties(&c, "  ", "x", "y").is_err());
    let d = doc(&c, "kopi pahit");
    let id = note_new(&c, d, 0, 4, "a").unwrap();

    let before = snapshot(&c).unwrap();
    assert_eq!(before["project"]["title"], "Literasi");
    assert_eq!(before["project"]["description"], "catatan\nproyek");
    assert_eq!(before["project"]["backups"], 0);
    assert!(before["project"]["cloud"].is_boolean());

    note_delete(&c, id).unwrap();
    assert_eq!(snapshot(&c).unwrap()["project"]["backups"], 1);
    assert_eq!(backups(dir.path()).len(), 1);
}
