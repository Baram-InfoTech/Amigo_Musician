//! 세션마다 임의의 포트와 토큰을 발급한다. 파일 열기 IPC와 독립적이다.
use super::wire::*;
use crate::project::{Action, Project};
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    time::{Duration, Instant},
};
use tempfile::{NamedTempFile, TempPath};

pub enum Reply {
    Data(Value),
    Audio(Box<Project>, Render),
}
pub struct Request {
    pub name: String,
    pub args: Value,
    pub reply: SyncSender<Result<Reply>>,
    pub deadline: Instant,
}
pub struct Session {
    pub rx: Receiver<Request>,
    _descriptor: TempPath,
    live: Arc<AtomicBool>,
}
impl Drop for Session {
    fn drop(&mut self) {
        self.live.store(false, Ordering::Release);
    }
}
impl Session {
    pub fn open() -> Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        listener.set_nonblocking(true)?;
        let ep = Endpoint {
            port: listener.local_addr()?.port(),
            token: format!("{:032x}", rand::random::<u128>()),
        };
        let path = endpoint()?;
        std::fs::create_dir_all(path.parent().unwrap())?;
        let mut file = NamedTempFile::new_in(path.parent().unwrap())?;
        serde_json::to_writer(&mut file, &ep)?;
        let descriptor = file.into_temp_path();
        descriptor.persist(&path)?;
        let descriptor = TempPath::try_from_path(path)?;
        let (tx, rx) = mpsc::sync_channel(1);
        let live = Arc::new(AtomicBool::new(true));
        let active = live.clone();
        // Flatpak의 /tmp는 호스트 AI 클라이언트와 공유되지 않는다.
        // 세션 정보와 같은 사용자 데이터 경로라면 별도 파일 접근 권한 없이 WAV를 열 수 있다.
        let tmp = tempfile::Builder::new()
            .prefix("mcp-preview-")
            .tempdir_in(descriptor.parent().unwrap())?;
        std::thread::Builder::new()
            .name("amigo-ai".into())
            .spawn(move || {
                let mut files = VecDeque::new();
                while active.load(Ordering::Acquire) {
                    let mut stream = match listener.accept() {
                        Ok((s, _)) => s,
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(25));
                            continue;
                        }
                        Err(_) => break,
                    };
                    let result = (|| -> Result<Value> {
                        stream.set_read_timeout(Some(Duration::from_secs(2)))?;
                        stream.set_write_timeout(Some(Duration::from_secs(2)))?;
                        let mut line = String::new();
                        BufReader::new((&stream).take(MAX_REQUEST)).read_line(&mut line)?;
                        ensure!(line.ends_with('\n'), "invalid frame");
                        let msg: Value = serde_json::from_str(&line)?;
                        ensure!(msg["token"] == ep.token, "invalid session");
                        let (reply, wait) = mpsc::sync_channel(1);
                        tx.try_send(Request {
                            name: msg["name"].as_str().unwrap_or("").into(),
                            args: msg["args"].clone(),
                            reply,
                            deadline: Instant::now() + Duration::from_secs(3),
                        })?;
                        match wait.recv_timeout(Duration::from_secs(4))?? {
                            Reply::Data(v) => Ok(v),
                            Reply::Audio(p, range) => {
                                stream.set_nonblocking(true)?;
                                let (v, file) = render(*p, &range, tmp.path(), || {
                                    active.load(Ordering::Acquire) && connected(&stream)
                                })?;
                                stream.set_nonblocking(false)?;
                                files.push_back(file);
                                if files.len() > 8 {
                                    files.pop_front();
                                }
                                Ok(v)
                            }
                        }
                    })();
                    if !active.load(Ordering::Acquire) {
                        break;
                    }
                    let response = match result {
                        Ok(v) => json!({"result":v}),
                        Err(e) => json!({"error":e.to_string()}),
                    };
                    let mut data = response.to_string();
                    if data.len() >= MAX_REPLY as usize {
                        data = r#"{"error":"response too large"}"#.into();
                    }
                    let _ = writeln!(stream, "{data}");
                }
            })?;
        Ok(Self {
            rx,
            _descriptor: descriptor,
            live,
        })
    }
}
fn connected(s: &TcpStream) -> bool {
    matches!(s.peek(&mut [0]),Err(e) if e.kind()==std::io::ErrorKind::WouldBlock)
}

// 타임라인상의 구간은 반복 점프를 제외하고 처음부터 렌더해 잔향과 보이스를 유지한다.
fn render(
    mut p: Project,
    r: &Render,
    dir: &std::path::Path,
    live: impl Fn() -> bool,
) -> Result<(Value, TempPath)> {
    const RATE: u32 = 48000;
    let deadline = Instant::now() + Duration::from_secs(30);
    p.controls
        .retain(|c| !matches!(c.action, Action::Jump { .. }));
    p.song_info
        .initial_controls
        .retain(|a| !matches!(a, Action::Jump { .. }));
    let mut player =
        amm_runtime::Player::from_project(p, RATE, amm_runtime::spatial::Layout::Stereo)?;
    let [start, end] =
        [r.start, r.end].map(|b| (player.score_seconds(b) * RATE as f64).round() as u64);
    ensure!(
        (1..=30 * RATE as u64).contains(&end.saturating_sub(start)),
        "구간은 30초 이내로 지정하세요"
    );
    let (f, path) = tempfile::Builder::new()
        .suffix(".wav")
        .tempfile_in(dir)?
        .into_parts();
    let mut wav = crate::audio_export::Wave::new(f, crate::audio_export::Output::default())?;
    let mut peak = 0f32;
    let mut energy = 0f64;
    let mut buf = vec![0f32; 8192];
    player.play();
    for i in (0..end).step_by(4096) {
        ensure!(
            Instant::now() < deadline && live(),
            "렌더 취소 또는 시간 초과"
        );
        let n = (end - i).min(4096) as usize;
        player.render_for_playlist(&mut buf[..2 * n]);
        let skip = start.saturating_sub(i).min(n as u64) as usize;
        let block = &buf[2 * skip..2 * n];
        wav.floats(block)?;
        for &x in block {
            energy += f64::from(x).powi(2);
            peak = peak.max(x.abs());
        }
    }
    wav.finish()?;
    Ok((
        json!({"wav":path.to_str(),"revision":r.revision,"preview_id":r.preview_id,"frames":end-start,
        "peak":peak,"rms":(energy/(2*(end-start)) as f64).sqrt(),"peak_voices_including_preroll":player.voice_stats().peak}),
        path,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_render_and_cancellation() -> Result<()> {
        let mut p = Project::studio();
        p.tracks[0].notes.push(crate::project::Note {
            at: 0.,
            len: 4.,
            strength: 0.8,
            key: 60,
            patch: None,
            pitch_curve: None,
            articulation: None,
        });
        p.bpm = 120.;
        let dir = tempfile::tempdir()?;
        let mut r = Render {
            revision: "test".into(),
            preview_id: None,
            start: 0.5,
            end: 1.5,
        };
        let (stats, path) = render(p.clone(), &r, dir.path(), || true)?;
        assert_eq!(stats["frames"], 24000);
        assert!(stats["rms"].as_f64().unwrap() > 0.);
        let reader = hound::WavReader::open(&path)?;
        assert_eq!(reader.duration(), 24000);
        assert!(render(p.clone(), &r, dir.path(), || false).is_err());
        r.end = 100.;
        assert!(render(p, &r, dir.path(), || true).is_err());
        assert_eq!(dir.path().read_dir()?.count(), 1);
        Ok(())
    }
}
