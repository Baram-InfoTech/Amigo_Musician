//! Wayland의 활성화 토큰과 X11의 시작 ID는 창마다 클릭 직후 요청한다.
use std::{
    collections::HashMap,
    process::Command,
    sync::{Mutex, OnceLock, mpsc},
    time::Duration,
};
use winit::{
    application::ApplicationHandler,
    event::{DeviceEvent, DeviceId, StartCause, WindowEvent},
    event_loop::{ActiveEventLoop, AsyncRequestSerial},
    platform::startup_notify::WindowExtStartupNotify,
    window::{Window, WindowId},
};

type Request = (WindowId, AsyncRequestSerial);
static WAITING: Mutex<Vec<(Request, mpsc::Sender<String>)>> = Mutex::new(Vec::new());

pub(super) fn launch(window: &Window, url: &str) -> bool {
    let request = window
        .request_activation_token()
        .ok()
        .map(|s| (window.id(), s));
    let url = url.to_owned();
    let (tx, rx) = mpsc::channel();
    // 이벤트는 이 함수가 UI 스레드로 반환된 뒤에 도착한다.
    let mut waiting = WAITING.lock().unwrap();
    let worker = std::thread::Builder::new()
        .name("open-link".into())
        .spawn(move || {
            let token = request.and_then(|key| {
                let result = rx.recv_timeout(Duration::from_millis(500)).ok();
                WAITING.lock().unwrap().retain(|(k, _)| *k != key);
                result
            });
            open(&url, token.as_deref());
        });
    if worker.is_err() {
        return false;
    }
    if let Some(key) = request {
        waiting.push((key, tx));
    }
    true
}

fn open(url: &str, token: Option<&str>) {
    // 포털이 수락한 요청은 한 번만 처리한다. 포털이 없으면 자식 프로세스에만
    // 시작 정보를 전달해 다른 앱 실행이나 동시에 누른 링크에 섞이지 않게 한다.
    let mut options = HashMap::new();
    if let Some(id) = token {
        options.insert("activation_token", zbus::zvariant::Value::from(id));
    }
    // OpenURI 반환 뒤에도 선택 창이나 브라우저가 뜰 때까지 발신 연결이 살아 있어야 한다.
    static PORTAL: OnceLock<zbus::blocking::Connection> = OnceLock::new();
    if PORTAL.get().is_none()
        && let Ok(bus) = zbus::blocking::Connection::session()
    {
        let _ = PORTAL.set(bus);
    }
    if let Some(bus) = PORTAL.get()
        && bus
            .call_method(
                Some("org.freedesktop.portal.Desktop"),
                "/org/freedesktop/portal/desktop",
                Some("org.freedesktop.portal.OpenURI"),
                "OpenURI",
                &("", url, options),
            )
            .is_ok()
    {
        return;
    }
    let mut opener = Command::new("xdg-open");
    if let Some(id) = token {
        opener
            .env("XDG_ACTIVATION_TOKEN", id)
            .env("DESKTOP_STARTUP_ID", id);
    }
    if !opener.arg(url).status().is_ok_and(|s| s.success()) {
        let _ = webbrowser::open(url);
    }
}

// eframe은 ActivationTokenDone을 앱에 노출하지 않아 winit 경계에서만 읽는다.
// 기존 파일 드롭, 절전, 다시 그리기 등 모든 이벤트 처리는 eframe에 위임한다.
pub struct Handler<'a>(pub eframe::EframeWinitApplication<'a>);

impl ApplicationHandler<eframe::UserEvent> for Handler<'_> {
    fn window_event(&mut self, l: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if let WindowEvent::ActivationTokenDone { serial, token } = &event
            && let Some((_, tx)) = WAITING
                .lock()
                .unwrap()
                .iter()
                .find(|(key, _)| *key == (id, *serial))
        {
            let _ = tx.send(token.clone().into_raw());
        }
        self.0.window_event(l, id, event);
    }
    fn resumed(&mut self, l: &ActiveEventLoop) {
        self.0.resumed(l)
    }
    fn new_events(&mut self, l: &ActiveEventLoop, cause: StartCause) {
        self.0.new_events(l, cause)
    }
    fn user_event(&mut self, l: &ActiveEventLoop, event: eframe::UserEvent) {
        self.0.user_event(l, event)
    }
    fn device_event(&mut self, l: &ActiveEventLoop, id: DeviceId, event: DeviceEvent) {
        self.0.device_event(l, id, event)
    }
    fn about_to_wait(&mut self, l: &ActiveEventLoop) {
        self.0.about_to_wait(l)
    }
    fn suspended(&mut self, l: &ActiveEventLoop) {
        self.0.suspended(l)
    }
    fn exiting(&mut self, l: &ActiveEventLoop) {
        self.0.exiting(l)
    }
    fn memory_warning(&mut self, l: &ActiveEventLoop) {
        self.0.memory_warning(l)
    }
}
