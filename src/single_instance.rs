//! One desktop window per application and user. The OS releases the election
//! lock even after a crash. Each owner publishes a fresh loopback endpoint.
use eframe::egui;
use std::{
    ffi::OsString,
    fs::{self, File},
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

type Arguments = Vec<OsString>;
const LIMIT: usize = 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(20);

#[derive(serde::Serialize, serde::Deserialize)]
struct Endpoint {
    port: u16,
    server: [u8; 16],
    client: [u8; 16],
}

pub struct Primary {
    _lock: File,
    listener: TcpListener,
    endpoint: Endpoint,
    pub initial: Arguments,
}

// Wayland는 창 ID와 .desktop 파일명이 일치해야 등록한 아이콘과 창을 연결한다.
pub(crate) fn linux_desktop_id(app: &str, flatpak_suffix: &str) -> String {
    if let Ok(id) = std::env::var("FLATPAK_ID") {
        return format!("{id}{flatpak_suffix}");
    }
    let bundled = std::env::var_os("APPDIR").is_some_and(|root| {
        std::env::current_exe().is_ok_and(|exe| exe == Path::new(&root).join("usr/bin").join(app))
    });
    if bundled {
        format!("{app}-appimage")
    } else {
        app.to_owned()
    }
}

pub(crate) fn directory(app: &str) -> io::Result<PathBuf> {
    #[cfg(windows)]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")));
    Ok(base
        .ok_or_else(|| io::Error::other("사용자 데이터 경로를 찾을 수 없습니다"))?
        .join("amigo-suite")
        .join(app))
}

// 두 번째 실행의 작업 디렉터리는 기존 창과 다를 수 있어 전달 전에 경로를 확정한다.
fn launch_args(
    cwd: &Path,
    args: impl Iterator<Item = OsString>,
    option: Option<&str>,
) -> Arguments {
    let mut options = true;
    args.filter_map(|arg| {
        if options && arg == "--" {
            options = false;
            None
        } else if options && option.is_some_and(|flag| arg == flag) {
            Some(arg)
        } else {
            Some(cwd.join(arg).into_os_string())
        }
    })
    .collect()
}

pub fn start(app: &str, option: Option<&str>) -> eframe::Result<Option<Primary>> {
    let result = (|| -> io::Result<_> {
        let cwd = std::env::current_dir()?;
        let args = launch_args(&cwd, std::env::args_os().skip(1), option);
        elect(&directory(app)?, args)
    })();
    result.map_err(|e| eframe::Error::AppCreation(Box::new(e)))
}

fn elect(directory: &Path, args: Arguments) -> io::Result<Option<Primary>> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(directory)?;
    let lock = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(directory.join("window.lock"))?;
    let address = directory.join("endpoint");
    let deadline = Instant::now() + TIMEOUT;
    loop {
        match lock.try_lock() {
            Ok(()) => {
                let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
                let endpoint = Endpoint {
                    port: listener.local_addr()?.port(),
                    server: rand::random(),
                    client: rand::random(),
                };
                // A connector sees either the previous complete record or the new one.
                let mut temp = tempfile::NamedTempFile::new_in(directory)?;
                serde_json::to_writer(&mut temp, &endpoint)?;
                temp.persist(&address)?;
                return Ok(Some(Primary {
                    _lock: lock,
                    listener,
                    endpoint,
                    initial: args,
                }));
            }
            Err(fs::TryLockError::WouldBlock) => {}
            Err(fs::TryLockError::Error(e)) => return Err(e),
        }
        if let Ok(record) = fs::read(&address)
            && let Ok(endpoint) = serde_json::from_slice::<Endpoint>(&record)
            && let Ok(mut stream) = TcpStream::connect_timeout(
                &SocketAddrV4::new(Ipv4Addr::LOCALHOST, endpoint.port).into(),
                Duration::from_millis(300),
            )
        {
            stream.set_read_timeout(Some(TIMEOUT))?;
            stream.set_write_timeout(Some(TIMEOUT))?;
            let mut proof = [0; 16];
            if stream.read_exact(&mut proof).is_ok() && proof == endpoint.server {
                let payload = serde_json::to_vec(&args)?;
                if payload.len() > LIMIT {
                    return Err(io::Error::other("실행 인수가 너무 깁니다"));
                }
                stream.write_all(&endpoint.client)?;
                stream.write_all(&(payload.len() as u32).to_be_bytes())?;
                stream.write_all(&payload)?;
                let mut ack = [0];
                stream.read_exact(&mut ack)?;
                if ack == [1] {
                    return Ok(None);
                }
                return Err(io::Error::other("기존 창에서 요청을 받지 못했습니다"));
            }
        }
        if Instant::now() >= deadline {
            return Err(io::Error::other("기존 창에 연결할 수 없습니다"));
        }
        thread::sleep(Duration::from_millis(30));
    }
}

impl Primary {
    pub fn attach(self, ctx: egui::Context) -> io::Result<Inbox> {
        self.attach_with_waker(move || ctx.request_repaint())
    }

    pub fn attach_with_waker(self, wake: impl Fn() + Send + 'static) -> io::Result<Inbox> {
        let (send, requests) = mpsc::channel();
        let listener = self.listener;
        let endpoint = self.endpoint;
        let port = endpoint.port;
        let closed = Arc::new(AtomicBool::new(false));
        let stop = closed.clone();
        thread::Builder::new()
            .name("amigo-launch".into())
            .spawn(move || {
                for stream in listener.incoming() {
                    if stop.load(Ordering::Acquire) {
                        break;
                    }
                    let Ok(stream) = stream else { break };
                    let _ = receive(stream, &endpoint, |args| {
                        send.send(args).map_err(io::Error::other)?;
                        wake();
                        Ok(())
                    });
                }
            })?;
        Ok(Inbox {
            closed,
            port,
            _lock: self._lock,
            requests,
        })
    }
}

fn receive(
    mut stream: TcpStream,
    endpoint: &Endpoint,
    deliver: impl FnOnce(Arguments) -> io::Result<()>,
) -> io::Result<()> {
    let timeout = Some(Duration::from_secs(2));
    stream.set_read_timeout(timeout)?;
    stream.set_write_timeout(timeout)?;
    stream.write_all(&endpoint.server)?;
    let mut token = [0; 16];
    stream.read_exact(&mut token)?;
    if token != endpoint.client {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let mut len = [0; 4];
    stream.read_exact(&mut len)?;
    let len = u32::from_be_bytes(len) as usize;
    if len > LIMIT {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut payload = vec![0; len];
    stream.read_exact(&mut payload)?;
    deliver(serde_json::from_slice(&payload)?)?;
    stream.write_all(&[1])
}

pub struct Inbox {
    closed: Arc<AtomicBool>,
    port: u16,
    _lock: File,
    requests: mpsc::Receiver<Arguments>,
}

impl Inbox {
    pub fn try_next(&self) -> Option<Arguments> {
        self.requests.try_recv().ok()
    }

    pub fn next(&self, ctx: &egui::Context) -> Option<Arguments> {
        let args = self.try_next()?;
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        Some(args)
    }
}

impl Drop for Inbox {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::Release);
        // Wake the blocking accept on shutdown.
        let _ = TcpStream::connect_timeout(
            &SocketAddrV4::new(Ipv4Addr::LOCALHOST, self.port).into(),
            Duration::from_millis(100),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forwards_files_and_empty_launches_then_recovers_after_owner_exits() {
        let root = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let primary = elect(root.path(), vec![])
            .unwrap()
            .unwrap()
            .attach(ctx.clone())
            .unwrap();
        let enqueue = launch_args(
            root.path(),
            ["--enqueue", "--", "한글 파일.amm", "--enqueue"]
                .into_iter()
                .map(OsString::from),
            Some("--enqueue"),
        );
        assert_eq!(enqueue[0], "--enqueue");
        assert_eq!(
            enqueue[1],
            root.path().join("한글 파일.amm").into_os_string()
        );
        assert_eq!(enqueue[2], root.path().join("--enqueue").into_os_string());
        for args in [vec![OsString::from("한글 파일.amm")], enqueue, vec![]] {
            assert!(elect(root.path(), args.clone()).unwrap().is_none());
            assert_eq!(primary.requests.try_recv().unwrap(), args);
        }
        drop(primary);
        assert!(elect(root.path(), vec![]).unwrap().is_some());
    }
}
