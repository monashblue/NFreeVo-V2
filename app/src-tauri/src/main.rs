#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use nfreevo_store::coding::CodingUndoManager;
use nfreevo_store::db::{connect_db, upgrade_project, ProjectLock};
use nfreevo_store::project::{create_project, update_project_properties, validate_project};
use nfreevo_store::{advanced, analysis, annotations, cases, classification, codebook, documents, folders, view};
use nfreevo_store::rusqlite::Connection;
use serde_json::Value;
use tauri::{Manager, RunEvent, State};

struct Session {
    conn: Connection,
    undo: CodingUndoManager,
    // Released when the session is dropped.
    _lock: ProjectLock,
}

#[derive(Default)]
struct App(Mutex<Option<Session>>);

type Reply = Result<Value, String>;

fn with<T>(
    app: &State<App>,
    f: impl FnOnce(&mut Session) -> nfreevo_store::Result<T>,
) -> Result<T, String> {
    let mut guard = app.0.lock().map_err(|_| "Status aplikasi rusak. Mulai ulang NFreeVo.".to_string())?;
    let session = guard.as_mut().ok_or("Belum ada proyek yang dibuka.")?;
    f(session).map_err(|e| e.to_string())
}

/// Opens the project. Returns the backup path when an older file was upgraded to the current schema.
fn open(app: &State<App>, path: &Path) -> Result<Option<String>, String> {
    // Drop the current session first so its lock file goes away.
    app.0.lock().map_err(|_| "Status aplikasi rusak.".to_string())?.take();
    let (ok, detail) = validate_project(path);
    if !ok {
        return Err(detail);
    }
    let mut lock = ProjectLock::for_project(path);
    lock.acquire().map_err(|e| e.to_string())?;
    let conn = connect_db(path).map_err(|e| e.to_string())?;
    let upgraded = upgrade_project(&conn).map_err(|e| e.to_string())?;
    *app.0.lock().map_err(|_| "Status aplikasi rusak.".to_string())? =
        Some(Session { conn, undo: CodingUndoManager::default(), _lock: lock });
    Ok(upgraded.map(|p| p.to_string_lossy().into_owned()))
}

/// Snapshot of the open project, with `upgradedBackup` set when `open` upgraded an older file.
fn opened_snapshot(app: &State<App>, upgraded: Option<String>) -> Reply {
    let mut snap = with(app, |s| view::snapshot(&s.conn))?;
    if let (Some(backup), Some(map)) = (upgraded, snap.as_object_mut()) {
        map.insert("upgradedBackup".to_string(), Value::from(backup));
    }
    Ok(snap)
}

#[tauri::command]
fn new_project(app: State<App>, path: String, title: String) -> Reply {
    let path = PathBuf::from(path);
    if path.exists() {
        return Err("Berkas dengan nama itu sudah ada. Pakai nama lain, atau pilih Buka proyek.".to_string());
    }
    create_project(&path, &title, "", "", false).map_err(|e| e.to_string())?;
    let upgraded = open(&app, &path)?;
    opened_snapshot(&app, upgraded)
}

#[tauri::command]
fn open_project(app: State<App>, path: String) -> Reply {
    let upgraded = open(&app, Path::new(&path))?;
    opened_snapshot(&app, upgraded)
}

#[tauri::command]
fn snapshot(app: State<App>) -> Reply {
    with(&app, |s| view::snapshot(&s.conn))
}

#[tauri::command]
fn import_file(app: State<App>, path: String) -> Reply {
    let raw = std::fs::read(&path).map_err(|e| e.to_string())?;
    let file_name = Path::new(&path).file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let id = with(&app, |s| view::import_file_bytes(&s.conn, &file_name, &raw, None))?;
    Ok(Value::from(id))
}

#[tauri::command]
fn export_csv(app: State<App>, kind: String, path: String, code_id: Option<i64>) -> Reply {
    let csv = with(&app, |s| view::export_csv(&s.conn, &kind, code_id))?;
    std::fs::write(&path, csv).map_err(|e| e.to_string())?;
    Ok(Value::Null)
}

#[tauri::command]
fn export_file(app: State<App>, kind: String, format: String, path: String, code_id: Option<i64>) -> Reply {
    let bytes = with(&app, |s| view::export_file(&s.conn, &kind, &format, code_id))?;
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(Value::Null)
}

#[tauri::command]
fn document_view(app: State<App>, document_id: i64) -> Reply {
    with(&app, |s| view::document_view(&s.conn, document_id))
}

#[tauri::command]
fn new_code(app: State<App>, name: String, parent_id: Option<i64>) -> Reply {
    with(&app, |s| view::new_code(&s.conn, &name, parent_id)).map(Value::from)
}

#[tauri::command]
fn code_selection(app: State<App>, document_id: i64, code_id: i64, start: i64, end: i64) -> Reply {
    with(&app, |s| view::code_selection(&s.conn, &mut s.undo, document_id, code_id, start, end))?;
    Ok(Value::Null)
}

#[tauri::command]
fn uncode_selection(app: State<App>, document_id: i64, code_id: i64, start: i64, end: i64) -> Reply {
    with(&app, |s| view::uncode_selection(&s.conn, &mut s.undo, document_id, code_id, start, end))?;
    Ok(Value::Null)
}

#[tauri::command]
fn in_vivo(app: State<App>, document_id: i64, start: i64, end: i64) -> Reply {
    with(&app, |s| view::in_vivo_selection(&s.conn, &mut s.undo, document_id, start, end))
}

#[tauri::command]
fn undo_coding(app: State<App>) -> Reply {
    with(&app, |s| view::undo_last(&s.conn, &mut s.undo))
}

#[tauri::command]
fn references(app: State<App>, code_id: i64) -> Reply {
    with(&app, |s| view::references_for_code(&s.conn, code_id))
}

#[tauri::command]
fn coding_context(app: State<App>, document_id: i64, start: i64, end: i64, code_id: Option<i64>) -> Reply {
    with(&app, |s| view::coding_context(&s.conn, document_id, start, end, code_id))
}

#[tauri::command]
fn history_list(app: State<App>, filter: Value) -> Reply {
    with(&app, |s| view::history_list(&s.conn, &filter))
}

#[tauri::command]
fn search(app: State<App>, query: String) -> Reply {
    with(&app, |s| view::search(&s.conn, &query))
}

#[tauri::command]
fn default_color() -> String {
    codebook::DEFAULT_COLOR.to_string()
}

#[tauri::command]
fn folder_new(app: State<App>, name: String, parent_id: Option<i64>) -> Reply {
    with(&app, |s| folders::create_folder(&s.conn, &name, parent_id)).map(Value::from)
}

#[tauri::command]
fn folder_rename(app: State<App>, folder_id: i64, name: String) -> Reply {
    with(&app, |s| folders::rename_folder(&s.conn, folder_id, &name))?;
    Ok(Value::Null)
}

#[tauri::command]
fn folder_move(app: State<App>, folder_id: i64, parent_id: Option<i64>) -> Reply {
    with(&app, |s| folders::move_folder(&s.conn, folder_id, parent_id))?;
    Ok(Value::Null)
}

#[tauri::command]
fn folder_impact(app: State<App>, folder_id: i64) -> Reply {
    with(&app, |s| view::folder_impact(&s.conn, folder_id))
}

#[tauri::command]
fn folder_delete(app: State<App>, folder_id: i64) -> Reply {
    with(&app, |s| view::folder_delete(&s.conn, folder_id))
}

#[tauri::command]
fn document_move(app: State<App>, document_id: i64, folder_id: Option<i64>) -> Reply {
    with(&app, |s| documents::move_document(&s.conn, document_id, folder_id))?;
    Ok(Value::Null)
}

#[tauri::command]
fn code_update(app: State<App>, code_id: i64, name: String, color: String) -> Reply {
    with(&app, |s| view::code_update(&s.conn, code_id, &name, &color))?;
    Ok(Value::Null)
}

#[tauri::command]
fn code_move(app: State<App>, code_id: i64, parent_id: Option<i64>) -> Reply {
    with(&app, |s| codebook::move_code(&s.conn, code_id, parent_id))?;
    Ok(Value::Null)
}

#[tauri::command]
fn code_impact(app: State<App>, code_id: i64) -> Reply {
    with(&app, |s| view::code_impact(&s.conn, code_id))
}

#[tauri::command]
fn code_delete(app: State<App>, code_id: i64) -> Reply {
    with(&app, |s| view::code_delete(&s.conn, &mut s.undo, code_id))
}

#[tauri::command]
fn note_new(app: State<App>, document_id: i64, start: i64, end: i64, body: String) -> Reply {
    with(&app, |s| view::note_new(&s.conn, document_id, start, end, &body)).map(Value::from)
}

#[tauri::command]
fn note_update(app: State<App>, annotation_id: i64, body: String) -> Reply {
    with(&app, |s| annotations::update_annotation(&s.conn, annotation_id, &body))?;
    Ok(Value::Null)
}

#[tauri::command]
fn note_delete(app: State<App>, annotation_id: i64) -> Reply {
    with(&app, |s| view::note_delete(&s.conn, annotation_id))
}

#[tauri::command]
fn memo_new(app: State<App>, title: String, body: String, document_id: Option<i64>, code_id: Option<i64>) -> Reply {
    with(&app, |s| view::memo_new(&s.conn, &title, &body, document_id, code_id)).map(Value::from)
}

#[tauri::command]
fn memo_update(app: State<App>, memo_id: i64, title: String, body: String, document_id: Option<i64>, code_id: Option<i64>) -> Reply {
    with(&app, |s| view::memo_update(&s.conn, memo_id, &title, &body, document_id, code_id))?;
    Ok(Value::Null)
}

#[tauri::command]
fn memo_delete(app: State<App>, memo_id: i64) -> Reply {
    with(&app, |s| view::memo_delete(&s.conn, memo_id))
}

#[tauri::command]
fn case_new(app: State<App>, name: String, description: String) -> Reply {
    with(&app, |s| cases::create_case(&s.conn, &name, &description)).map(Value::from)
}

#[tauri::command]
fn case_update(app: State<App>, case_id: i64, name: String, description: String, values: Vec<(i64, String)>) -> Reply {
    with(&app, |s| cases::update_case(&s.conn, case_id, &name, &description, &values))?;
    Ok(Value::Null)
}

#[tauri::command]
fn case_delete(app: State<App>, case_id: i64) -> Reply {
    with(&app, |s| view::case_remove(&s.conn, case_id))
}

#[tauri::command]
fn case_assign(app: State<App>, document_id: i64, case_id: Option<i64>) -> Reply {
    with(&app, |s| cases::assign_document(&s.conn, document_id, case_id))?;
    Ok(Value::Null)
}

#[tauri::command]
fn attribute_new(app: State<App>, name: String) -> Reply {
    with(&app, |s| cases::create_attribute(&s.conn, &name)).map(Value::from)
}

#[tauri::command]
fn attribute_rename(app: State<App>, attribute_id: i64, name: String) -> Reply {
    with(&app, |s| cases::rename_attribute(&s.conn, attribute_id, &name))?;
    Ok(Value::Null)
}

#[tauri::command]
fn attribute_delete(app: State<App>, attribute_id: i64) -> Reply {
    with(&app, |s| view::attribute_remove(&s.conn, attribute_id))
}

#[tauri::command]
fn category_new(app: State<App>, name: String, description: String, parent_id: Option<i64>) -> Reply {
    with(&app, |s| classification::create_category(&s.conn, &name, &description, parent_id)).map(Value::from)
}

#[tauri::command]
fn category_update(app: State<App>, category_id: i64, name: String, description: String) -> Reply {
    with(&app, |s| classification::update_category(&s.conn, category_id, &name, &description))?;
    Ok(Value::Null)
}

#[tauri::command]
fn category_move(app: State<App>, category_id: i64, parent_id: Option<i64>) -> Reply {
    with(&app, |s| classification::move_category(&s.conn, category_id, parent_id))?;
    Ok(Value::Null)
}

#[tauri::command]
fn category_delete(app: State<App>, category_id: i64) -> Reply {
    with(&app, |s| view::category_remove(&s.conn, category_id))
}

#[tauri::command]
fn category_set_case(app: State<App>, case_id: i64, category_ids: Vec<i64>) -> Reply {
    with(&app, |s| classification::set_case_categories(&s.conn, case_id, &category_ids))?;
    Ok(Value::Null)
}

#[tauri::command]
fn category_set_document(app: State<App>, document_id: i64, category_ids: Vec<i64>) -> Reply {
    with(&app, |s| classification::set_document_categories(&s.conn, document_id, &category_ids))?;
    Ok(Value::Null)
}

#[tauri::command]
fn category_filter(app: State<App>, category_id: i64, include_descendants: bool) -> Reply {
    with(&app, |s| {
        let cases = classification::cases_in_category(&s.conn, category_id, include_descendants)?;
        let documents = classification::documents_in_category(&s.conn, category_id, include_descendants)?;
        Ok(serde_json::json!({ "caseIds": cases, "documentIds": documents }))
    })
}

#[tauri::command]
fn matrix(app: State<App>, include_children: bool) -> Reply {
    with(&app, |s| view::matrix_json(&s.conn, include_children))
}

#[tauri::command]
fn framework(app: State<App>, request: Value) -> Reply {
    with(&app, |s| view::framework_json(&s.conn, &request))
}

#[tauri::command]
fn framework_cell(app: State<App>, case_id: Option<i64>, code_id: i64, include_children: bool) -> Reply {
    with(&app, |s| view::framework_cell_json(&s.conn, case_id, code_id, include_children))
}

#[tauri::command]
fn framework_summary_set(app: State<App>, case_id: i64, code_id: i64, body: String) -> Reply {
    with(&app, |s| nfreevo_store::framework::set_summary(&s.conn, case_id, code_id, &body))?;
    Ok(Value::Null)
}

#[tauri::command]
fn export_framework(app: State<App>, format: String, path: String, request: Value) -> Reply {
    let bytes = with(&app, |s| {
        let spec = view::framework_spec(&request)?;
        nfreevo_store::export::framework_file(&s.conn, &format, &spec)
    })?;
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(Value::Null)
}

#[tauri::command]
fn query_run(app: State<App>, op: String, code_a: i64, code_b: i64, distance: i64) -> Reply {
    with(&app, |s| view::query_json(&s.conn, &op, code_a, code_b, distance))
}

#[tauri::command]
fn expression_run(app: State<App>, request: Value) -> Reply {
    with(&app, |s| view::expression_json(&s.conn, &request))
}

#[tauri::command]
fn compare_run(app: State<App>, request: Value) -> Reply {
    with(&app, |s| advanced::compare(&s.conn, &request))
}

#[tauri::command]
fn compare_excerpts(app: State<App>, request: Value) -> Reply {
    with(&app, |s| view::excerpts_json(&s.conn, &request))
}

#[tauri::command]
fn pattern_run(app: State<App>, request: Value) -> Reply {
    with(&app, |s| advanced::co_occurrence(&s.conn, &request))
}

#[tauri::command]
fn saved_query_list(app: State<App>) -> Reply {
    with(&app, |s| advanced::list_saved(&s.conn))
}

#[tauri::command]
fn saved_query_save(app: State<App>, query_id: Option<i64>, name: String, description: String, definition: Value) -> Reply {
    with(&app, |s| advanced::save_query(&s.conn, query_id, &name, &description, &definition)).map(Value::from)
}

#[tauri::command]
fn saved_query_delete(app: State<App>, query_id: i64) -> Reply {
    with(&app, |s| advanced::delete_saved(&s.conn, query_id))?;
    Ok(Value::Null)
}

#[tauri::command]
fn saved_query_run(app: State<App>, query_id: i64) -> Reply {
    with(&app, |s| view::saved_run_json(&s.conn, query_id))
}

#[tauri::command]
fn word_tree(app: State<App>, word: String, document_id: Option<i64>) -> Reply {
    with(&app, |s| view::word_tree_json(&s.conn, &word, document_id))
}

#[tauri::command]
fn export_matrix(app: State<App>, format: String, path: String, include_children: bool) -> Reply {
    let bytes = with(&app, |s| nfreevo_store::export::matrix_file(&s.conn, &format, include_children))?;
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(Value::Null)
}

#[tauri::command]
fn frequency(app: State<App>, document_id: i64) -> Reply {
    with(&app, |s| view::frequency(&s.conn, document_id))
}

#[tauri::command]
fn stopword_add(app: State<App>, text: String) -> Reply {
    with(&app, |s| analysis::add_stopwords(&s.conn, &text)).map(|n| Value::from(n as i64))
}

#[tauri::command]
fn stopword_remove(app: State<App>, word: String) -> Reply {
    with(&app, |s| analysis::remove_stopword(&s.conn, &word))?;
    Ok(Value::Null)
}

#[tauri::command]
fn project_update(app: State<App>, title: String, researcher: String, description: String) -> Reply {
    with(&app, |s| update_project_properties(&s.conn, &title, &researcher, &description))?;
    Ok(Value::Null)
}

fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(App::default())
        .invoke_handler(tauri::generate_handler![
            new_project, open_project, snapshot, import_file, export_csv, export_file, document_view, new_code,
            code_selection, uncode_selection, in_vivo, undo_coding, references, search, default_color,
            folder_new, folder_rename, folder_move, folder_impact, folder_delete, document_move,
            code_update, code_move, code_impact, code_delete,
            note_new, note_update, note_delete, memo_new, memo_update, memo_delete,
            case_new, case_update, case_delete, case_assign, category_new, category_update, category_move, category_delete,
            category_set_case, category_set_document, category_filter, attribute_new, attribute_rename, attribute_delete,
            matrix, framework, framework_cell, framework_summary_set, export_framework, query_run, word_tree, export_matrix, frequency, stopword_add, stopword_remove,
            project_update, coding_context, history_list,
            expression_run, compare_run, compare_excerpts, pattern_run, saved_query_list, saved_query_save, saved_query_delete, saved_query_run
        ])
        .build(tauri::generate_context!())
        .expect("NFreeVo gagal dimulai");
    app.run(|handle, event| {
        if let RunEvent::Exit = event {
            // Remove the project lock file on a normal exit.
            if let Ok(mut guard) = handle.state::<App>().0.lock() {
                guard.take();
            }
        }
    });
}
