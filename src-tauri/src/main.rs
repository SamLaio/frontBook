#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use frontbook::{server::Server, service::Service};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    time::Duration,
};
fn startup_path(args: Vec<OsString>, cwd: &Path) -> Result<(Option<PathBuf>, bool), String> {
    let mut no_browser = false;
    let mut files = vec![];
    for arg in args {
        if arg == "--no-browser" {
            no_browser = true;
        } else {
            files.push(arg);
        }
    }
    if files.len() > 1 {
        return Err("一次只能從命令列開啟一本書，含空白的路徑請加上引號。".into());
    }
    Ok((
        files.into_iter().next().map(PathBuf::from).map(|p| {
            if p.is_absolute() {
                p
            } else {
                cwd.join(p)
            }
        }),
        no_browser,
    ))
}
fn data_dir() -> Result<PathBuf, String> {
    #[cfg(debug_assertions)]
    if let Some(path) = std::env::var_os("FRONTBOOK_TEST_DATA_DIR") {
        return Ok(path.into());
    }
    if let Some(path) = std::env::var_os("FRONTBOOK_DATA_DIR") {
        return Ok(path.into());
    }
    dirs::data_local_dir()
        .map(|p| p.join("tw.frontbook.prototype"))
        .ok_or_else(|| "無法取得本機資料目錄".into())
}
#[tokio::main]
async fn main() {
    if let Err(error) = start().await {
        eprintln!("{error}");
        if !std::env::args_os().any(|a| a == "--no-browser") {
            rfd::MessageDialog::new()
                .set_title("frontBook 無法啟動")
                .set_description(&error)
                .set_level(rfd::MessageLevel::Error)
                .show();
        }
        std::process::exit(1);
    }
}
async fn start() -> Result<(), String> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let (path, no_browser) = startup_path(std::env::args_os().skip(1).collect(), &cwd)?;
    let service = Service::new(data_dir()?, path);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| format!("無法啟動本機服務：{e}"))?;
    let server = Server::new(
        service,
        listener.local_addr().map_err(|e| e.to_string())?.port(),
    );
    let url = server.url();
    if no_browser {
        println!("FRONTBOOK_URL={url}");
    } else {
        webbrowser::open(&url)
            .map_err(|e| format!("無法開啟預設瀏覽器，請確認電腦已有可用瀏覽器：{e}"))?;
    }
    let grace = Duration::from_secs(45);
    #[cfg(debug_assertions)]
    let grace = std::env::var("FRONTBOOK_TEST_IDLE_SECONDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .map(Duration::from_secs)
        .unwrap_or(grace);
    tokio::spawn(server.clone().expire(grace));
    let stop = server.clone();
    axum::serve(listener, server.router())
        .with_graceful_shutdown(async move { stop.shutdown.notified().await })
        .await
        .map_err(|e| e.to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn startup_paths() {
        let cwd = std::env::temp_dir();
        assert_eq!(startup_path(vec![], &cwd).unwrap(), (None, false));
        assert_eq!(
            startup_path(vec!["--no-browser".into(), "中文 書籍.epub".into()], &cwd).unwrap(),
            (Some(cwd.join("中文 書籍.epub")), true)
        );
        let absolute = cwd.join("書籍.frontbook");
        assert_eq!(
            startup_path(vec![absolute.clone().into_os_string()], &cwd).unwrap(),
            (Some(absolute), false)
        );
        assert!(startup_path(vec!["a.epub".into(), "b.epub".into()], &cwd).is_err());
    }
}
