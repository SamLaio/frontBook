use crate::{
    book::{Book, ImportIssue},
    epub_import,
};
use serde::Serialize;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};
#[derive(Clone, Serialize)]
pub struct ImportStatus {
    pub id: String,
    pub state: String,
    pub phase: String,
    pub source_name: String,
    pub roots: Vec<String>,
    pub issues: Vec<ImportIssue>,
    pub title: String,
    pub author: String,
    pub version: String,
    pub chapters: usize,
    pub images: usize,
    pub toc_items: usize,
    pub preview: String,
}
pub struct Job {
    pub source: PathBuf,
    pub bytes: Arc<Vec<u8>>,
    pub cancelled: Arc<AtomicBool>,
    pub status: ImportStatus,
    pub book: Option<Book>,
}
#[derive(Default)]
pub struct ImportJobs {
    pub jobs: HashMap<String, Arc<Mutex<Job>>>,
}
impl ImportJobs {
    pub fn insert(&mut self, source: PathBuf, bytes: Vec<u8>) -> String {
        for job in self.jobs.values() {
            if let Ok(j) = job.lock() {
                j.cancelled.store(true, Ordering::Relaxed);
            }
        }
        self.jobs.clear();
        let id = crate::book::id();
        let name = source
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        self.jobs.insert(
            id.clone(),
            Arc::new(Mutex::new(Job {
                source,
                bytes: Arc::new(bytes),
                cancelled: Arc::new(AtomicBool::new(false)),
                status: ImportStatus {
                    id: id.clone(),
                    state: "queued".into(),
                    phase: "準備分析".into(),
                    source_name: name,
                    roots: vec![],
                    issues: vec![],
                    title: String::new(),
                    author: String::new(),
                    version: String::new(),
                    chapters: 0,
                    images: 0,
                    toc_items: 0,
                    preview: String::new(),
                },
                book: None,
            })),
        );
        id
    }
    pub fn get(&self, id: &str) -> Result<Arc<Mutex<Job>>, String> {
        self.jobs
            .get(id)
            .cloned()
            .ok_or("匯入工作已取消或不存在。".into())
    }
    pub fn start(&self, id: &str, root: Option<usize>) -> Result<(), String> {
        let job = self.get(id)?;
        let (bytes, name, cancelled) = {
            let mut j = job.lock().map_err(|_| "匯入狀態鎖定失敗。")?;
            if !["queued", "choose"].contains(&j.status.state.as_str()) {
                return Err("此匯入工作不能重新分析。".into());
            }
            j.status.state = "analyzing".into();
            (
                j.bytes.clone(),
                j.status.source_name.clone(),
                j.cancelled.clone(),
            )
        };
        std::thread::spawn(move || {
            let result = epub_import::analyze(&bytes, &name, root, &cancelled, &|phase| {
                if let Ok(mut j) = job.lock() {
                    j.status.phase = phase.into();
                }
            });
            if let Ok(mut j) = job.lock() {
                if cancelled.load(Ordering::Relaxed) {
                    j.status.state = "cancelled".into();
                    return;
                }
                match result {
                    Ok(result) => {
                        j.status.roots = result.roots;
                        j.status.issues = result.issues;
                        if let Some(book) = result.book {
                            j.status.title = book.metadata.title.clone();
                            j.status.author = book.metadata.author.clone();
                            j.status.version = book
                                .import_info
                                .as_ref()
                                .map(|i| i.version.clone())
                                .unwrap_or_default();
                            j.status.chapters = book.chapters.len();
                            j.status.images = book.assets.len();
                            fn count(toc: &[crate::book::TocEntry]) -> usize {
                                toc.iter().map(|e| 1 + count(&e.children)).sum()
                            }
                            j.status.toc_items = count(&book.toc);
                            j.status.preview = import_preview(&book);
                            j.status.state = "ready".into();
                            j.status.phase = "分析完成".into();
                            j.book = Some(book);
                        } else {
                            j.status.state = if j.status.roots.len() > 1
                                && !j.status.issues.iter().any(|i| i.blocking)
                            {
                                "choose"
                            } else {
                                "blocked"
                            }
                            .into();
                            j.status.phase = "請查看分析結果".into();
                        }
                    }
                    Err(error) => {
                        j.status.state = "error".into();
                        j.status.phase = error;
                    }
                }
            }
        });
        Ok(())
    }
    pub fn cancel(&mut self, id: &str) {
        if let Some(job) = self.jobs.remove(id) {
            if let Ok(j) = job.lock() {
                j.cancelled.store(true, Ordering::Relaxed);
            }
        }
    }
}

fn import_preview(book: &Book) -> String {
    let cover = book
        .cover_id
        .as_ref()
        .and_then(|id| book.assets.iter().find(|a| &a.id == id));
    let mut html = if let Some(index) = book.chapters.iter().position(|c| c.cover) {
        crate::epub::chapter_xhtml(book, index)
    } else if let Some(cover) = cover {
        format!("<html><head><title>封面</title></head><body><img src=\"../images/{}\" alt=\"{}\" /></body></html>", cover.filename(), crate::epub::escape(&book.metadata.title))
    } else {
        crate::epub::chapter_xhtml(book, 0)
    };
    html = html.replace(
        "</head>",
        &format!(
            "<style>{}</style></head>",
            crate::epub::book_css(book, true)
        ),
    );
    for asset in &book.assets {
        html = html.replace(
            &format!("src=\"../images/{}\"", asset.filename()),
            &format!("src=\"data:{};base64,{}\"", asset.mime, asset.data),
        );
    }
    html
}
