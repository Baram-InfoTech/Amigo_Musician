//! 실행 인수로 받은 파일만 일회용 주소로 브라우저에 전달한다.
use axum::{
    body::Body,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use std::{
    collections::HashMap,
    ffi::OsString,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio_util::io::ReaderStream;

#[derive(Clone, Default)]
pub struct Imports(Arc<Mutex<HashMap<String, (Instant, PathBuf)>>>);

impl Imports {
    pub fn launch_url(&self, files: Vec<OsString>) -> String {
        let mut url = url::Url::parse(super::ORIGIN).unwrap();
        let mut params = url::form_urlencoded::Serializer::new(String::new());
        let mut entries = self.0.lock().unwrap();
        entries.retain(|_, (at, _)| at.elapsed() < Duration::from_secs(24 * 3600));
        for arg in files {
            let path = PathBuf::from(arg);
            let Some(name) = path.file_name() else {
                continue;
            };
            let token = format!("{:032x}", rand::random::<u128>());
            params.append_pair(&token, &name.to_string_lossy());
            entries.insert(token, (Instant::now(), path));
        }
        let fragment = params.finish();
        if !fragment.is_empty() {
            url.set_fragment(Some(&fragment));
        }
        url.into()
    }
}

pub async fn serve(
    State(imports): State<Imports>,
    Path(token): Path<String>,
    headers: HeaderMap,
) -> Response {
    if headers.get(header::HOST).and_then(|v| v.to_str().ok()) != Some(super::ADDRESS) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let entry = imports.0.lock().unwrap().remove(&token);
    let Some((_, path)) = entry else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(file) = tokio::fs::File::open(&path).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(info) = file.metadata().await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if !info.is_file() {
        return StatusCode::BAD_REQUEST.into_response();
    }
    Response::builder()
        .header(header::CACHE_CONTROL, "no-store")
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .header(header::CONTENT_LENGTH, info.len())
        .body(Body::from_stream(ReaderStream::new(file)))
        .unwrap()
}
