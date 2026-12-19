#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#[path = "../instrument_desktop/bridge.rs"]
mod bridge;
#[path = "../credits.rs"]
mod credits;
#[path = "../instrument_desktop/imports.rs"]
mod imports;
#[path = "../instrument_surface.rs"]
mod instrument_surface;
#[allow(dead_code)]
#[path = "../single_instance.rs"]
mod single_instance;

use axum::{
    Router,
    body::Body,
    extract::{Path, WebSocketUpgrade},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use std::{
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};
use tokio::{net::TcpListener, sync::Notify};

const ADDRESS: &str = "127.0.0.1:45828";
const ORIGIN: &str = "http://127.0.0.1:45828";
static CLIENTS: AtomicUsize = AtomicUsize::new(0);

async fn socket(headers: HeaderMap, upgrade: WebSocketUpgrade) -> Response {
    if headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) != Some(ORIGIN)
        || headers.get(header::HOST).and_then(|v| v.to_str().ok()) != Some(ADDRESS)
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    upgrade.max_message_size(1024).on_upgrade(|ws| async {
        CLIENTS.fetch_add(1, Ordering::Relaxed);
        let _ = bridge::session(ws).await;
        CLIENTS.fetch_sub(1, Ordering::Relaxed);
    })
}

async fn index() -> Response {
    let html = include_str!("../../android/assets/index.html").replace(
        "<script src=\"app.js\">",
        "<script src=\"desktop.js\"></script><script src=\"app.js\">",
    );
    ([(header::CONTENT_TYPE,"text/html; charset=utf-8"),
      (header::CONTENT_SECURITY_POLICY,"default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; connect-src 'self' ws://127.0.0.1:45828; frame-ancestors 'none'; object-src 'none'; base-uri 'none'"),
      (header::X_FRAME_OPTIONS,"DENY")], html).into_response()
}
async fn asset(Path(path): Path<String>) -> Response {
    if let Some(entry) = path.strip_prefix("about/notices/") {
        return match credits::notice(entry) {
            Ok(text) => (
                [(
                    header::CONTENT_TYPE,
                    if entry == "index.json" {
                        "application/json"
                    } else {
                        "text/plain; charset=utf-8"
                    },
                )],
                text,
            )
                .into_response(),
            Err(_) => StatusCode::NOT_FOUND.into_response(),
        };
    }
    if path == "about/version" {
        return env!("CARGO_PKG_VERSION").into_response();
    }
    if path == "about/catalog.json" {
        return (
            [(header::CONTENT_TYPE, "application/json")],
            credits::CATALOG,
        )
            .into_response();
    }
    macro_rules! asset {
        ($($path:literal => $mime:literal),+) => { match path.as_str() {
            $($path => ($mime, &include_bytes!(concat!("../../android/assets/",$path))[..]),)+
            "amigo-instrument.svg" => ("image/svg+xml", &include_bytes!("../../packaging/linux/amigo-instrument.svg")[..]),
            "desktop.js" => ("text/javascript", &include_bytes!("../instrument_desktop/desktop.js")[..]),
            "fonts/unifont-18.0.01.otf" => ("font/otf", &include_bytes!("../../assets/fonts/unifont-18.0.01.otf")[..]),
            "fonts/unifont_upper-18.0.01.otf" => ("font/otf", &include_bytes!("../../assets/fonts/unifont_upper-18.0.01.otf")[..]),
            _ => return StatusCode::NOT_FOUND.into_response(),
        } };
    }
    let (mime, data) = asset!(
        "about/index.html"=>"text/html; charset=utf-8", "about/style.css"=>"text/css", "about/about.js"=>"text/javascript",
        "languages.js"=>"text/javascript", "i18n.js"=>"text/javascript",
        "app.js"=>"text/javascript", "instrument-bank.js"=>"text/javascript",
        "bank-picker.js"=>"text/javascript", "bank-reader.js"=>"text/javascript",
        "ami-flac.js"=>"text/javascript", "vendor/zip-core-2.25.1.min.js"=>"text/javascript", "vendor/fzstd-0.1.1.js"=>"text/javascript",
        "vendor/zip-LICENSE.txt"=>"text/plain", "vendor/fzstd-LICENSE.txt"=>"text/plain", "app.css"=>"text/css",
        "photos/keys.png"=>"image/png", "photos/drums.png"=>"image/png",
        "photos/strings.png"=>"image/png", "photos/wind.png"=>"image/png",
        "sounds/keys.ami"=>"application/octet-stream", "sounds/strings.ami"=>"application/octet-stream",
        "sounds/wind.ami"=>"application/octet-stream", "sounds/drums.ami"=>"application/octet-stream",
        "sounds/FluidR3-LICENSE.txt"=>"text/plain"
    );
    ([(header::CONTENT_TYPE, mime)], Body::from(data)).into_response()
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    // 탭은 실행할 때마다 새로 열고, 같은 출처의 보관함과 파일 전달 서버만 공유한다.
    let Some(mut primary) =
        single_instance::start("instrument", None).map_err(|e| anyhow::anyhow!("{e}"))?
    else {
        return Ok(());
    };
    let initial = std::mem::take(&mut primary.initial);
    let wake = std::sync::Arc::new(Notify::new());
    let signal = wake.clone();
    let inbox = primary.attach_with_waker(move || signal.notify_one())?;
    let listener = TcpListener::bind(ADDRESS).await?;
    let imports = imports::Imports::default();
    let app = Router::new()
        .route("/", get(index))
        .route("/bridge", get(socket))
        .route("/identity", get(|| async { "amigo.instrument/1" }))
        .route("/imports/{token}", get(imports::serve))
        .route("/{*path}", get(asset))
        .with_state(imports.clone());
    let serving = tokio::spawn(async move { axum::serve(listener, app).await });
    webbrowser::open(&imports.launch_url(initial))?;
    // Close the companion when its last browser tab has gone away.
    let mut idle = 0;
    loop {
        tokio::select! {
            _ = wake.notified() => {
                while let Some(args) = inbox.try_next() {
                    if let Err(error) = webbrowser::open(&imports.launch_url(args)) {
                        eprintln!("브라우저 열기 실패 · {error}");
                    }
                }
                idle = 0;
                continue;
            }
            _ = tokio::time::sleep(Duration::from_secs(5)) => {}
        }
        if serving.is_finished() {
            serving.await??;
            break;
        }
        idle = if CLIENTS.load(Ordering::Relaxed) == 0 {
            idle + 1
        } else {
            0
        };
        if idle >= 12 {
            break;
        }
    }
    Ok(())
}
