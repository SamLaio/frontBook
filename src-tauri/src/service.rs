use crate::{
    book::{Asset, Book},
    epub, format_check, storage,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

pub struct Service {
    session: Mutex<Session>,
    jobs: Mutex<crate::import_jobs::ImportJobs>,
    pending_open: Mutex<Option<OpenTicket>>,
    rollback: Mutex<Option<ImportRollback>>,
    startup: Mutex<Option<PathBuf>>,
    pub data_dir: PathBuf,
    preferences: Mutex<Value>,
    #[cfg(debug_assertions)]
    scripted_dialogs: Mutex<Option<std::collections::VecDeque<Option<PathBuf>>>>,
}

enum DialogKind {
    OpenBook,
    SaveBook,
    Image,
    Export,
}
impl Service {
    pub fn new(data_dir: PathBuf, startup: Option<PathBuf>) -> Arc<Self> {
        let preferences = std::fs::read(data_dir.join("preferences.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .filter(Value::is_object)
            .unwrap_or_else(|| serde_json::json!({}));
        Arc::new(Self {
            session: Mutex::new(Session::default()),
            jobs: Mutex::new(Default::default()),
            pending_open: Mutex::new(None),
            rollback: Mutex::new(None),
            startup: Mutex::new(startup),
            data_dir,
            preferences: Mutex::new(preferences),
            #[cfg(debug_assertions)]
            scripted_dialogs: Mutex::new(
                std::env::var_os("FRONTBOOK_TEST_DIALOGS")
                    .and_then(|p| std::fs::read(p).ok())
                    .and_then(|b| serde_json::from_slice(&b).ok()),
            ),
        })
    }
    fn pick(&self, kind: DialogKind, default: &str) -> Result<Option<PathBuf>, String> {
        #[cfg(debug_assertions)]
        if let Some(queue) = self
            .scripted_dialogs
            .lock()
            .map_err(|_| "測試對話框鎖定失敗")?
            .as_mut()
        {
            return queue
                .pop_front()
                .ok_or_else(|| "測試對話框佇列已用完".into());
        }
        let dialog = rfd::FileDialog::new().set_file_name(default);
        Ok(match kind {
            DialogKind::OpenBook => dialog
                .add_filter("所有支援的書籍", &["frontbook", "epub"])
                .pick_file(),
            DialogKind::SaveBook => dialog
                .add_filter("frontBook 專案", &["frontbook"])
                .save_file(),
            DialogKind::Image => dialog
                .add_filter("圖片", &["png", "jpg", "jpeg"])
                .pick_file(),
            DialogKind::Export => dialog.add_filter("EPUB 電子書", &["epub"]).save_file(),
        })
    }
    pub async fn invoke(self: Arc<Self>, command: &str, args: Value) -> Result<Value, String> {
        fn arg<T: DeserializeOwned>(args: &Value, key: &str) -> Result<T, String> {
            serde_json::from_value(args.get(key).cloned().unwrap_or(Value::Null))
                .map_err(|e| format!("指令參數 {key} 無效：{e}"))
        }
        fn value<T: Serialize>(v: Result<T, String>) -> Result<Value, String> {
            serde_json::to_value(v?).map_err(|e| e.to_string())
        }
        match command {
            "new_book" => value(new_book(self)),
            "prepare_recovery" => {
                // 草稿另存前解除舊儲存位置，保留原 EPUB 的來源保護。
                self.session.lock().map_err(|_| "專案狀態無法存取")?.path = None;
                Ok(Value::Null)
            }
            "take_startup_file" => Ok(serde_json::to_value(
                self.startup
                    .lock()
                    .map_err(|_| "啟動檔案鎖定失敗")?
                    .take()
                    .map(|p| p.to_string_lossy().into_owned()),
            )
            .map_err(|e| e.to_string())?),
            "resume_session" => {
                let path = self
                    .session
                    .lock()
                    .map_err(|_| "專案狀態無法存取")?
                    .path
                    .clone();
                if let Some(path) = path {
                    let book = storage::load(&path)?;
                    value(Ok(Opened {
                        book: Some(book),
                        path: Some(path.to_string_lossy().into_owned()),
                        import_id: None,
                        project_id: None,
                    }))
                } else {
                    Ok(Value::Null)
                }
            }
            "open_book" => value(open_book(self, arg(&args, "path")?).await),
            "activate_opened_project" => value(activate_opened_project(
                self,
                arg(&args, "id")?,
                arg(&args, "accept")?,
            )),
            "save_book" => value(save_book(self, arg(&args, "book")?, arg(&args, "saveAs")?).await),
            "save_recovery" => value(save_recovery(self, arg(&args, "book")?).await),
            "get_recovery" => value(get_recovery(self)),
            "clear_recovery" => value(clear_recovery(self)),
            "validate_book" => value(validate_book(arg(&args, "book")?)),
            "preview_chapter" => value(preview_chapter(arg(&args, "book")?, arg(&args, "index")?)),
            "validate_css" => value(format_check::validate_css(&arg::<String>(&args, "css")?)),
            "parse_chapter" => {
                let mut book: Book = arg(&args, "book")?;
                let index: usize = arg(&args, "index")?;
                if index >= book.chapters.len() {
                    return Err("章節不存在。".into());
                }
                book.validate(false)?;
                book.chapters[index].document =
                    crate::xhtml_edit::parse(&book, index, &arg::<String>(&args, "source")?)?;
                book.validate(false)?;
                value(Ok(&book.chapters[index].document))
            }
            "import_image" => value(import_image(self).await),
            "check_format" => value(check_format(arg(&args, "book")?).await),
            "export_book" => value(export_book(self, arg(&args, "book")?).await),
            "import_status" => value(import_status(self, arg(&args, "id")?)),
            "analyze_import_root" => value(analyze_import_root(
                self,
                arg(&args, "id")?,
                arg(&args, "index")?,
            )),
            "cancel_import" => value(cancel_import(self, arg(&args, "id")?)),
            "commit_epub_import" => value(commit_epub_import(self, arg(&args, "id")?).await),
            "finish_epub_import" => value(finish_epub_import(
                self,
                arg(&args, "id")?,
                arg(&args, "accept")?,
            )),
            "get_preferences" => Ok(self.preferences.lock().map_err(|_| "偏好鎖定失敗")?.clone()),
            "set_preferences" => {
                let v = args
                    .get("preferences")
                    .filter(|v| v.is_object())
                    .ok_or("偏好格式錯誤")?
                    .clone();
                let bytes = serde_json::to_vec(&v).map_err(|e| e.to_string())?;
                if bytes.len() > 100_000 {
                    return Err("偏好資料過大".into());
                }
                let mut saved = self.preferences.lock().map_err(|_| "偏好鎖定失敗")?;
                std::fs::create_dir_all(&self.data_dir).map_err(|e| e.to_string())?;
                storage::atomic_write(&self.data_dir.join("preferences.json"), &bytes)?;
                *saved = v;
                Ok(Value::Null)
            }
            _ => Err("不支援的本機指令".into()),
        }
    }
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
fn new_book(app: Arc<Service>) -> Result<Book, String> {
    let book = Book::new();
    *app.session.lock().map_err(|_| "專案狀態無法存取")? = Session {
        path: None,
        book_id: book.id.clone(),
        source_epub: None,
    };
    Ok(book)
}
async fn open_book(app: Arc<Service>, path: Option<String>) -> Result<Option<Opened>, String> {
    tokio::task::spawn_blocking(move || {
        let path = if let Some(path) = path {
            PathBuf::from(path)
        } else {
            let Some(file) = app.pick(DialogKind::OpenBook, "")? else {
                return Ok(None);
            };
            file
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
            let jobs = &app.jobs;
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
        let token = crate::book::id();
        *app.pending_open.lock().map_err(|_| "開啟狀態鎖定失敗。")? = Some(OpenTicket {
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
async fn save_book(app: Arc<Service>, book: Book, save_as: bool) -> Result<Option<String>, String> {
    tokio::task::spawn_blocking(move || {
        book.validate(false)?;
        let existing = {
            let s = &app.session;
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
            let default = book
                .import_info
                .as_ref()
                .map(|i| {
                    format!(
                        "{}.frontbook",
                        Path::new(&i.source_name)
                            .file_stem()
                            .unwrap_or_default()
                            .to_string_lossy()
                    )
                })
                .unwrap_or_else(|| "book.frontbook".into());
            let Some(mut path) = app.pick(DialogKind::SaveBook, &default)? else {
                return Ok(None);
            };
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
        let state = &app.session;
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
fn recovery_path(app: &Service) -> Result<PathBuf, String> {
    let dir = &app.data_dir;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    Ok(dir.join("recovery.frontbook"))
}
async fn save_recovery(app: Arc<Service>, book: Book) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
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
fn get_recovery(app: Arc<Service>) -> Result<Option<Book>, String> {
    let path = recovery_path(&app)?;
    if path.exists() {
        storage::load(&path)
            .map(Some)
            .map_err(|e| format!("自動復原資料無法讀取，正式專案未變更。{e}"))
    } else {
        Ok(None)
    }
}
fn clear_recovery(app: Arc<Service>) -> Result<(), String> {
    let path = recovery_path(&app)?;
    if path.exists() {
        std::fs::remove_file(path).map_err(|e| e.to_string())?;
    }
    Ok(())
}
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
fn preview_chapter(book: Book, index: usize) -> Result<serde_json::Value, String> {
    book.validate(false)?;
    if index >= book.chapters.len() {
        return Err("章節不存在。".into());
    }
    Ok(serde_json::json!({"xhtml":epub::chapter_xhtml(&book,index),"css":epub::css(&book)}))
}
async fn import_image(app: Arc<Service>) -> Result<Option<Asset>, String> {
    tokio::task::spawn_blocking(move || {
        let Some(path) = app.pick(DialogKind::Image, "")? else {
            return Ok(None);
        };
        if std::fs::metadata(&path).map_err(|e| e.to_string())?.len() > 20_000_000 {
            return Err("單張圖片不可超過 20 MB。".into());
        }
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        let asset = Asset {
            id: crate::book::id(),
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
async fn check_format(book: Book) -> Result<format_check::ValidationReport, String> {
    tokio::task::spawn_blocking(move || {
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
async fn export_book(app: Arc<Service>, book: Book) -> Result<ExportResult, String> {
    tokio::task::spawn_blocking(move || {
        let bytes = epub::build(&book)?;
        let checked = format_check::validate_epub(&bytes);
        checked.ensure_valid()?;
        let report = checked.summary();
        let default = book
            .import_info
            .as_ref()
            .map(|i| {
                format!(
                    "{}-編輯.epub",
                    Path::new(&i.source_name)
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                )
            })
            .unwrap_or_else(|| "book.epub".into());
        let Some(mut path) = app.pick(DialogKind::Export, &default)? else {
            return Ok(ExportResult { path: None, report });
        };
        if path.extension().is_none() {
            path.set_extension("epub");
        }
        let source = app
            .session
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
fn activate_opened_project(app: Arc<Service>, id: String, accept: bool) -> Result<(), String> {
    let state = &app.pending_open;
    let mut pending = state.lock().map_err(|_| "開啟狀態鎖定失敗。")?;
    let ticket = pending.as_ref().ok_or("開啟工作不存在。")?;
    if ticket.id != id {
        return Err("開啟工作不符。".into());
    }
    if accept {
        *app.session.lock().map_err(|_| "專案鎖定失敗。")? = Session {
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
fn import_status(
    app: Arc<Service>,
    id: String,
) -> Result<crate::import_jobs::ImportStatus, String> {
    let jobs = &app.jobs;
    let job = jobs.lock().map_err(|_| "匯入工作鎖定失敗。")?.get(&id)?;
    let value = job.lock().map_err(|_| "匯入狀態鎖定失敗。")?.status.clone();
    Ok(value)
}
fn analyze_import_root(app: Arc<Service>, id: String, index: usize) -> Result<(), String> {
    app.jobs
        .lock()
        .map_err(|_| "匯入工作鎖定失敗。")?
        .start(&id, Some(index))
}
fn cancel_import(app: Arc<Service>, id: String) -> Result<(), String> {
    app.jobs
        .lock()
        .map_err(|_| "匯入工作鎖定失敗。")?
        .cancel(&id);
    Ok(())
}
async fn commit_epub_import(app: Arc<Service>, id: String) -> Result<Book, String> {
    tokio::task::spawn_blocking(move || {
        let rollback = &app.rollback;
        let mut transaction = rollback.lock().map_err(|_| "匯入交易鎖定失敗。")?;
        if transaction.is_some() {
            return Err("另一筆匯入尚未完成。".into());
        }
        let jobs = &app.jobs;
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
        let session = &app.session;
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
fn finish_epub_import(app: Arc<Service>, id: String, accept: bool) -> Result<(), String> {
    let state = &app.rollback;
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
        *app.session.lock().map_err(|_| "專案狀態鎖定失敗。")? = transaction.session.clone();
    }
    pending.take();
    app.jobs
        .lock()
        .map_err(|_| "匯入工作鎖定失敗。")?
        .cancel(&id);
    Ok(())
}
