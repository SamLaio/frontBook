#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use base64::{engine::general_purpose::STANDARD, Engine};
use frontbook::{
    book::{Asset, Book},
    epub, format_check, storage,
};
use serde::Serialize;
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::{Manager, State};
use tauri_plugin_dialog::DialogExt;

struct StartupFile(Mutex<Result<Option<PathBuf>, String>>);

fn startup_path(args: Vec<OsString>, cwd: &Path) -> Result<Option<PathBuf>, String> {
    if args.len() > 1 {
        return Err("一次只能從命令列開啟一本書，含空白的路徑請加上引號。".into());
    }
    Ok(args.into_iter().next().map(PathBuf::from).map(|path| {
        if path.is_absolute() {
            path
        } else {
            cwd.join(path)
        }
    }))
}

#[tauri::command]
fn take_startup_file(startup: State<StartupFile>) -> Result<Option<String>, String> {
    let request = std::mem::replace(
        &mut *startup.0.lock().map_err(|_| "啟動檔案狀態無法存取")?,
        Ok(None),
    );
    request.map(|path| path.map(|p| p.to_string_lossy().into_owned()))
}

#[derive(Default, Clone)]
struct Session {
    path: Option<PathBuf>,
    book_id: String,
    source_epub: Option<PathBuf>,
}
#[derive(Serialize)]
struct Opened {
    book: Option<Book>,
    path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    import_id: Option<String>,
    project_id: Option<String>,
}
#[tauri::command]
fn new_book(session: State<Mutex<Session>>) -> Result<Book, String> {
    let book = Book::new();
    *session.lock().map_err(|_| "專案狀態無法存取")? = Session {
        path: None,
        book_id: book.id.clone(),
        source_epub: None,
    };
    Ok(book)
}
#[tauri::command]
async fn open_book(app: tauri::AppHandle, path: Option<String>) -> Result<Option<Opened>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let path = if let Some(path) = path {
            PathBuf::from(path)
        } else {
            let Some(file) = app
                .dialog()
                .file()
                .add_filter("所有支援的書籍", &["frontbook", "epub"])
                .add_filter("frontBook 專案", &["frontbook"])
                .add_filter("EPUB 電子書", &["epub"])
                .blocking_pick_file()
            else {
                return Ok(None);
            };
            file.into_path().map_err(|e| e.to_string())?
        };
        let mut file = std::fs::File::open(&path).map_err(|e| e.to_string())?;
        let mut signature = [0u8; 4];
        use std::io::Read;
        let count = file.read(&mut signature).map_err(|e| e.to_string())?;
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("epub"))
            || (count == 4 && signature == *b"PK\x03\x04")
        {
            let mut bytes = Vec::new();
            use std::io::{Seek, SeekFrom};
            file.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
            file.take(80 * 1024 * 1024 + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            if bytes.len() > 80 * 1024 * 1024 {
                return Err("來源超過 80 MiB。".into());
            }
            let jobs = app.state::<Mutex<frontbook::import_jobs::ImportJobs>>();
            let mut jobs = jobs.lock().map_err(|_| "匯入工作鎖定失敗。")?;
            let id = jobs.insert(path, bytes);
            jobs.start(&id, None)?;
            return Ok(Some(Opened {
                book: None,
                path: None,
                import_id: Some(id),
                project_id: None,
            }));
        }
        let book = storage::load(&path)?;
        let token = frontbook::book::id();
        *app.state::<Mutex<Option<OpenTicket>>>()
            .lock()
            .map_err(|_| "開啟狀態鎖定失敗。")? = Some(OpenTicket {
            id: token.clone(),
            path: path.clone(),
            book_id: book.id.clone(),
        });
        Ok(Some(Opened {
            book: Some(book),
            path: Some(path.to_string_lossy().into_owned()),
            import_id: None,
            project_id: Some(token),
        }))
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn save_book(
    app: tauri::AppHandle,
    book: Book,
    save_as: bool,
) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        book.validate(false)?;
        let existing = {
            let s = app.state::<Mutex<Session>>();
            let s = s.lock().map_err(|_| "專案狀態無法存取")?;
            if !save_as && s.book_id == book.id {
                s.path.clone()
            } else {
                None
            }
        };
        let path = if let Some(path) = existing {
            path
        } else {
            let Some(file) = app
                .dialog()
                .file()
                .add_filter("frontBook 專案", &["frontbook"])
                .set_file_name(
                    book.import_info
                        .as_ref()
                        .map(|i| {
                            format!(
                                "{}.frontbook",
                                std::path::Path::new(&i.source_name)
                                    .file_stem()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                            )
                        })
                        .unwrap_or_else(|| "book.frontbook".into()),
                )
                .blocking_save_file()
            else {
                return Ok(None);
            };
            let mut path = file.into_path().map_err(|e| e.to_string())?;
            if path.extension().is_none() {
                path.set_extension("frontbook");
            }
            path
        };
        if !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("frontbook"))
        {
            return Err("專案請儲存為 .frontbook，不可覆寫 EPUB。".into());
        }
        storage::save(&path, &book)?;
        let state = app.state::<Mutex<Session>>();
        let mut session = state.lock().map_err(|_| "專案狀態無法存取")?;
        let source = if session.book_id == book.id {
            session.source_epub.clone()
        } else {
            None
        };
        *session = Session {
            path: Some(path.clone()),
            book_id: book.id,
            source_epub: source,
        };
        Ok(Some(path.to_string_lossy().into_owned()))
    })
    .await
    .map_err(|e| e.to_string())?
}
fn recovery_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    if cfg!(debug_assertions) {
        if let Some(dir) = std::env::var_os("FRONTBOOK_TEST_DATA_DIR") {
            let dir = PathBuf::from(dir);
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            return Ok(dir.join("recovery.frontbook"));
        }
    }
    let dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("recovery.frontbook"))
}
#[tauri::command]
async fn save_recovery(app: tauri::AppHandle, book: Book) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        book.validate(false)?;
        let bytes = serde_json::to_vec(&book).map_err(|e| e.to_string())?;
        if bytes.len() as u64 > storage::MAX_PROJECT_BYTES {
            return Err("專案超過自動復原容量限制。".into());
        }
        storage::atomic_write(&recovery_path(&app)?, &bytes)
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
fn get_recovery(app: tauri::AppHandle) -> Result<Option<Book>, String> {
    let path = recovery_path(&app)?;
    if path.exists() {
        storage::load(&path)
            .map(Some)
            .map_err(|e| format!("自動復原資料無法讀取，正式專案未變更。{e}"))
    } else {
        Ok(None)
    }
}
#[tauri::command]
fn clear_recovery(app: tauri::AppHandle) -> Result<(), String> {
    let path = recovery_path(&app)?;
    if path.exists() {
        std::fs::remove_file(path).map_err(|e| e.to_string())?;
    }
    Ok(())
}
#[tauri::command]
fn validate_book(book: Book) -> Result<serde_json::Value, String> {
    book.validate(true)?;
    let outlines = book
        .chapters
        .iter()
        .map(|c| epub::outline(&c.document))
        .collect::<Vec<_>>();
    Ok(
        serde_json::json!({"outlines":outlines,"css":epub::css(&book),"chapters":(0..book.chapters.len()).map(|i|epub::chapter_xhtml(&book,i)).collect::<Vec<_>>()}),
    )
}
#[tauri::command]
fn preview_chapter(book: Book, index: usize) -> Result<serde_json::Value, String> {
    book.validate(false)?;
    if index >= book.chapters.len() {
        return Err("章節不存在。".into());
    }
    Ok(serde_json::json!({"xhtml":epub::chapter_xhtml(&book,index),"css":epub::css(&book)}))
}
#[tauri::command]
async fn import_image(app: tauri::AppHandle) -> Result<Option<Asset>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(file) = app
            .dialog()
            .file()
            .add_filter("圖片", &["png", "jpg", "jpeg"])
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        let path = file.into_path().map_err(|e| e.to_string())?;
        if std::fs::metadata(&path).map_err(|e| e.to_string())?.len() > 20_000_000 {
            return Err("單張圖片不可超過 20 MB。".into());
        }
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        let asset = Asset {
            id: frontbook::book::id(),
            name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            mime: if bytes.starts_with(b"\x89PNG") {
                "image/png"
            } else {
                "image/jpeg"
            }
            .into(),
            data: STANDARD.encode(bytes),
        };
        asset.bytes()?;
        Ok(Some(asset))
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn check_format(book: Book) -> Result<format_check::ValidationReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = epub::build(&book)?;
        Ok(format_check::validate_epub(&bytes))
    })
    .await
    .map_err(|e| e.to_string())?
}
#[derive(Serialize)]
struct ExportResult {
    path: Option<String>,
    report: String,
}
#[tauri::command]
async fn export_book(app: tauri::AppHandle, book: Book) -> Result<ExportResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = epub::build(&book)?;
        let checked = format_check::validate_epub(&bytes);
        checked.ensure_valid()?;
        let report = checked.summary();
        let Some(file) = app
            .dialog()
            .file()
            .add_filter("EPUB 電子書", &["epub"])
            .set_file_name(
                book.import_info
                    .as_ref()
                    .map(|i| {
                        format!(
                            "{}-編輯.epub",
                            std::path::Path::new(&i.source_name)
                                .file_stem()
                                .unwrap_or_default()
                                .to_string_lossy()
                        )
                    })
                    .unwrap_or_else(|| "book.epub".into()),
            )
            .blocking_save_file()
        else {
            return Ok(ExportResult { path: None, report });
        };
        let mut path = file.into_path().map_err(|e| e.to_string())?;
        if path.extension().is_none() {
            path.set_extension("epub");
        }
        let source = app
            .state::<Mutex<Session>>()
            .lock()
            .map_err(|_| "專案鎖定失敗。")?
            .source_epub
            .clone();
        if book.import_info.as_ref().is_some_and(|i| {
            path.file_name()
                .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(&i.source_name))
        }) || source.as_ref().is_some_and(|source| {
            source == &path
                || std::fs::canonicalize(source)
                    .ok()
                    .zip(std::fs::canonicalize(&path).ok())
                    .is_some_and(|(a, b)| a == b)
        }) {
            return Err("為保護原稿，請另選輸出檔名，不可覆寫來源 EPUB。".into());
        }
        storage::atomic_write(&path, &bytes)?;
        Ok(ExportResult {
            path: Some(path.to_string_lossy().into_owned()),
            report,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

struct OpenTicket {
    id: String,
    path: PathBuf,
    book_id: String,
}
#[tauri::command]
fn activate_opened_project(app: tauri::AppHandle, id: String, accept: bool) -> Result<(), String> {
    let state = app.state::<Mutex<Option<OpenTicket>>>();
    let mut pending = state.lock().map_err(|_| "開啟狀態鎖定失敗。")?;
    let ticket = pending.as_ref().ok_or("開啟工作不存在。")?;
    if ticket.id != id {
        return Err("開啟工作不符。".into());
    }
    if accept {
        *app.state::<Mutex<Session>>()
            .lock()
            .map_err(|_| "專案鎖定失敗。")? = Session {
            path: Some(ticket.path.clone()),
            book_id: ticket.book_id.clone(),
            source_epub: None,
        };
    }
    pending.take();
    Ok(())
}
struct ImportRollback {
    id: String,
    session: Session,
    recovery: Option<Vec<u8>>,
}
#[tauri::command]
fn import_status(
    app: tauri::AppHandle,
    id: String,
) -> Result<frontbook::import_jobs::ImportStatus, String> {
    let jobs = app.state::<Mutex<frontbook::import_jobs::ImportJobs>>();
    let job = jobs.lock().map_err(|_| "匯入工作鎖定失敗。")?.get(&id)?;
    let value = job.lock().map_err(|_| "匯入狀態鎖定失敗。")?.status.clone();
    Ok(value)
}
#[tauri::command]
fn analyze_import_root(app: tauri::AppHandle, id: String, index: usize) -> Result<(), String> {
    app.state::<Mutex<frontbook::import_jobs::ImportJobs>>()
        .lock()
        .map_err(|_| "匯入工作鎖定失敗。")?
        .start(&id, Some(index))
}
#[tauri::command]
fn cancel_import(app: tauri::AppHandle, id: String) -> Result<(), String> {
    app.state::<Mutex<frontbook::import_jobs::ImportJobs>>()
        .lock()
        .map_err(|_| "匯入工作鎖定失敗。")?
        .cancel(&id);
    Ok(())
}
#[tauri::command]
async fn commit_epub_import(app: tauri::AppHandle, id: String) -> Result<Book, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let rollback = app.state::<Mutex<Option<ImportRollback>>>();
        let mut transaction = rollback.lock().map_err(|_| "匯入交易鎖定失敗。")?;
        if transaction.is_some() {
            return Err("另一筆匯入尚未完成。".into());
        }
        let jobs = app.state::<Mutex<frontbook::import_jobs::ImportJobs>>();
        let job = jobs.lock().map_err(|_| "匯入工作鎖定失敗。")?.get(&id)?;
        let mut job = job.lock().map_err(|_| "匯入狀態鎖定失敗。")?;
        if job.status.state != "ready" {
            return Err("匯入結果尚未就緒。".into());
        }
        let book = job.book.as_ref().ok_or("沒有可匯入的書籍。")?.clone();
        book.validate(false)?;
        let bytes = serde_json::to_vec_pretty(&book).map_err(|e| e.to_string())?;
        if bytes.len() as u64 > storage::MAX_PROJECT_BYTES {
            return Err("匯入專案超過 80 MB。".into());
        }
        let recovery = recovery_path(&app)?;
        let old = if recovery.exists() {
            Some(std::fs::read(&recovery).map_err(|e| e.to_string())?)
        } else {
            None
        };
        let session = app.state::<Mutex<Session>>();
        let mut current = session.lock().map_err(|_| "專案狀態鎖定失敗。")?;
        storage::atomic_write(&recovery, &bytes)?;
        *transaction = Some(ImportRollback {
            id: id.clone(),
            session: current.clone(),
            recovery: old,
        });
        *current = Session {
            path: None,
            book_id: book.id.clone(),
            source_epub: Some(job.source.clone()),
        };
        job.status.state = "committed".into();
        Ok(book)
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
fn finish_epub_import(app: tauri::AppHandle, id: String, accept: bool) -> Result<(), String> {
    let state = app.state::<Mutex<Option<ImportRollback>>>();
    let mut pending = state.lock().map_err(|_| "匯入交易鎖定失敗。")?;
    let transaction = pending.as_ref().ok_or("沒有待完成的匯入交易。")?;
    if transaction.id != id {
        return Err("匯入交易不符。".into());
    }
    if !accept {
        let path = recovery_path(&app)?;
        if let Some(bytes) = &transaction.recovery {
            storage::atomic_write(&path, bytes)?;
        } else if path.exists() {
            std::fs::remove_file(&path).map_err(|e| e.to_string())?;
        }
        *app.state::<Mutex<Session>>()
            .lock()
            .map_err(|_| "專案狀態鎖定失敗。")? = transaction.session.clone();
    }
    pending.take();
    app.state::<Mutex<frontbook::import_jobs::ImportJobs>>()
        .lock()
        .map_err(|_| "匯入工作鎖定失敗。")?
        .cancel(&id);
    Ok(())
}
fn main() {
    let startup = std::env::current_dir()
        .map_err(|e| format!("無法取得啟動目錄：{e}"))
        .and_then(|cwd| startup_path(std::env::args_os().skip(1).collect(), &cwd));
    tauri::Builder::default()
        .manage(StartupFile(Mutex::new(startup)))
        .plugin(tauri_plugin_dialog::init())
        .manage(Mutex::new(Session::default()))
        .manage(Mutex::new(frontbook::import_jobs::ImportJobs::default()))
        .manage(Mutex::new(None::<ImportRollback>))
        .manage(Mutex::new(None::<OpenTicket>))
        .invoke_handler(tauri::generate_handler![
            new_book,
            open_book,
            take_startup_file,
            activate_opened_project,
            import_status,
            analyze_import_root,
            cancel_import,
            commit_epub_import,
            finish_epub_import,
            save_book,
            save_recovery,
            get_recovery,
            clear_recovery,
            validate_book,
            preview_chapter,
            import_image,
            export_book,
            check_format
        ])
        .run(tauri::generate_context!())
        .expect("無法啟動 frontBook");
}

#[cfg(test)]
mod startup_tests {
    use super::*;
    #[test]
    fn accepts_unicode_spaces_relative_and_absolute_paths() {
        let cwd = std::env::temp_dir();
        assert_eq!(startup_path(vec![], &cwd).unwrap(), None);
        let relative = PathBuf::from("中文 書籍.epub");
        assert_eq!(
            startup_path(vec![relative.clone().into_os_string()], &cwd).unwrap(),
            Some(cwd.join(relative))
        );
        let absolute = cwd.join("專案 檔案.frontbook");
        assert_eq!(
            startup_path(vec![absolute.clone().into_os_string()], &cwd).unwrap(),
            Some(absolute)
        );
        assert!(startup_path(vec!["a.epub".into(), "b.epub".into()], &cwd).is_err());
    }
}
