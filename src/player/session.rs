use super::{App, playlist};
use serde::{Deserialize, Serialize};
use std::{
    ffi::OsString,
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

pub(crate) const ENQUEUE: &str = "--enqueue";

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
pub(super) struct Transport {
    pub position: f64,
    pub playing: bool,
}

impl App {
    pub fn start_session(&mut self, initial: Vec<OsString>) {
        self.session = crate::single_instance::directory("player")
            .ok()
            .map(|dir| Store::new(&dir));
        self.handle_launch(initial, true);
    }

    pub(super) fn handle_launch(&mut self, args: Vec<OsString>, startup: bool) {
        let enqueue = args.iter().any(|arg| arg == ENQUEUE);
        if startup
            && (args.is_empty() || enqueue)
            && let Some(mut state) = self.session.as_ref().and_then(|store| store.read().ok())
        {
            // 목록에 추가하려고 창을 새로 열었다면 마지막 곡의 위치만 복원한다.
            if enqueue {
                state.transport.playing = false;
            }
            self.restore_session(state);
        }
        if !enqueue {
            self.add_files(args.into_iter().map(PathBuf::from), usize::MAX, true);
            return;
        }

        let files = args
            .into_iter()
            .filter(|arg| arg != ENQUEUE)
            .map(PathBuf::from);
        let mut songs = Vec::new();
        for path in files {
            // AML을 일반 열기로 넘기면 기존 재생 목록이 교체된다.
            if playlist::is_list(&path) {
                self.file_error =
                    "재생목록에 추가할 곡 파일을 선택하세요. AML은 열기로 불러올 수 있습니다."
                        .into();
                continue;
            }
            songs.push(path);
        }
        self.playlist_open = true;
        if let Some(first) = self.insert_songs(self.list.entries.len(), songs) {
            if self.list.current.is_none() && self.wanted.is_none() {
                // 처음 추가하는 곡은 재생 버튼을 누르면 바로 시작할 수 있게 준비한다.
                self.wanted = Some((first, false));
                self.resume = Some((first, Transport::default()));
            } else if self.wanted.is_none()
                && !self.list.shuffle
                && self.planned.is_some()
                && self.planned != self.list.next()
            {
                // 전체 반복으로 첫 곡을 예약한 경우에만 다음 곡을 다시 고른다.
                self.invalidate_plan();
            }
        }
    }

    fn restore_session(&mut self, state: Session) {
        self.session_active = true;
        self.volume = state.volume.min(amm_runtime::project::MAX_VOLUME);
        self.repeat.store(state.repeat, Ordering::Relaxed);
        self.list.repeat_all = state.repeat_all && !state.repeat;
        self.list.shuffle = state.shuffle;
        self.playlist_open = state.playlist_open;
        self.insert_songs(0, state.files.into_iter().map(PathBuf::from).collect());
        self.list.restore_played(state.played);
        let current = state.current.and_then(|index| self.list.entries.get(index));
        if let Some(entry) = current.or_else(|| self.list.entries.first()) {
            self.resume = Some((
                entry.id,
                current.map_or_else(Transport::default, |_| state.transport),
            ));
            self.wanted = Some((entry.id, false));
        }
    }

    fn session_snapshot(&self) -> Session {
        let (current, transport) = if let Some((id, state)) = self.resume {
            (Some(id), state)
        } else if let Some(job) = &self.seeking {
            (self.list.current, job.target)
        } else {
            let song = self.song.lock().unwrap();
            let transport = song.as_ref().map_or_else(Transport::default, |p| {
                let (position, playing) =
                    self.output
                        .as_ref()
                        .map_or((p.position(), p.playing()), |out| {
                            let queue = out.renderer.shared.queue.lock().unwrap();
                            (
                                queue.cursor().map_or_else(|| p.position(), |c| c.position),
                                queue.playing(p.playing()),
                            )
                        });
                // 잔음은 재탐색으로 복원할 수 없으므로 곡 끝 위치에서는 일시정지한다.
                Transport {
                    position,
                    playing: playing && position < self.overview.end,
                }
            });
            (self.list.current, transport)
        };
        let portal_root = playlist::portal_root();
        Session {
            current: self.list.entries.iter().position(|e| Some(e.id) == current),
            files: self
                .list
                .entries
                .iter()
                .map(|e| {
                    if let Some(root) = &portal_root
                        && let Ok(path) = e.path.strip_prefix("/run/flatpak/doc")
                    {
                        root.join(path).into_os_string()
                    } else {
                        e.path.as_os_str().to_owned()
                    }
                })
                .collect(),
            played: self.list.played_indices(),
            transport,
            volume: self.volume,
            repeat: self.repeat.load(Ordering::Relaxed),
            repeat_all: self.list.repeat_all,
            shuffle: self.list.shuffle,
            playlist_open: self.playlist_open,
        }
    }

    pub(super) fn save_session(&mut self, force: bool) {
        if self.session_active
            && self
                .session
                .as_ref()
                .is_some_and(|store| force || store.due())
        {
            let state = self.session_snapshot();
            if let Err(error) = self.session.as_mut().unwrap().write(state) {
                eprintln!("플레이어 재생 상태 저장 실패 · {error}");
            }
        }
    }
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
pub(super) struct Session {
    // OS 경로는 문자열로 바꿀 수 없는 파일명도 그대로 보존한다.
    pub files: Vec<OsString>,
    pub current: Option<usize>,
    pub played: Vec<usize>,
    pub transport: Transport,
    pub volume: u8,
    pub repeat: bool,
    pub repeat_all: bool,
    pub shuffle: bool,
    pub playlist_open: bool,
}

pub(super) struct Store {
    path: PathBuf,
    next_save: Instant,
    last: Option<Session>,
}

impl Store {
    pub fn new(directory: &Path) -> Self {
        Self {
            path: directory.join("session.json"),
            next_save: Instant::now(),
            last: None,
        }
    }

    pub fn read(&self) -> anyhow::Result<Session> {
        // 앱이 작성한 JSON에서 OS 경로와 재생 위치를 정확히 복원한다.
        Ok(serde_json::from_reader(BufReader::new(File::open(
            &self.path,
        )?))?)
    }

    pub fn due(&self) -> bool {
        Instant::now() >= self.next_save
    }

    pub fn write(&mut self, state: Session) -> anyhow::Result<()> {
        self.next_save = Instant::now() + Duration::from_secs(5);
        if self.last.as_ref() != Some(&state) {
            let mut file = tempfile::NamedTempFile::new_in(self.path.parent().unwrap())?;
            serde_json::to_writer(&mut file, &state)?;
            file.persist(&self.path)?;
            self.last = Some(state);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enqueue_keeps_selection_and_appends_in_order() {
        let mut app = App::new(
            #[cfg(target_os = "linux")]
            None,
        );
        app.handle_launch(vec!["first.amm".into(), "second.amm".into()], false);
        let first = app.list.entries[0].id;
        let second = app.list.entries[1].id;
        assert_eq!(app.wanted, Some((first, true)));
        app.handle_launch(vec![ENQUEUE.into(), "세 번째.amm".into()], false);
        assert_eq!(app.wanted, Some((first, true)));
        assert!(app.resume.is_none());
        app.list.started(first);
        app.wanted = None;
        app.planned = Some(second);
        app.handle_launch(vec![ENQUEUE.into(), "a.amm".into(), "a.amm".into()], false);
        assert!(app.playlist_open);
        assert_eq!(app.list.current, Some(first));
        assert_eq!(app.planned, Some(second));
        assert_eq!(app.wanted, None);
        assert_eq!(
            app.session_snapshot().files,
            ["first.amm", "second.amm", "세 번째.amm", "a.amm", "a.amm"]
        );
        app.list.started(app.list.entries.last().unwrap().id);
        app.list.repeat_all = true;
        app.planned = Some(first);
        app.handle_launch(vec![ENQUEUE.into(), "last.amm".into()], false);
        assert_eq!(app.planned, None);
        assert_eq!(app.list.next(), Some(app.list.entries.last().unwrap().id));
        app.handle_launch(vec![ENQUEUE.into(), "never-replace.aml".into()], false);
        assert_eq!(app.list.entries.len(), 6);
        assert!(!app.file_error.is_empty());
        app.handle_launch(vec!["open.amm".into()], false);
        assert_eq!(
            app.wanted,
            Some((app.list.entries.last().unwrap().id, true))
        );
    }

    #[test]
    fn enqueue_on_startup_prepares_a_paused_queue() -> anyhow::Result<()> {
        let directory = tempfile::tempdir()?;
        let mut app = App::new(
            #[cfg(target_os = "linux")]
            None,
        );
        app.handle_launch(
            vec![ENQUEUE.into(), "examples/first-light.amm".into()],
            true,
        );
        let first = app.list.entries[0].id;
        assert_eq!(app.resume, Some((first, Transport::default())));
        let mut saved = app.session_snapshot();
        saved.transport = Transport {
            position: 1.25,
            playing: true,
        };
        let mut store = Store::new(directory.path());
        store.write(saved)?;
        let mut app = App::new(
            #[cfg(target_os = "linux")]
            None,
        );
        app.session = Some(store);
        app.handle_launch(vec![ENQUEUE.into(), "new.amm".into()], true);
        let snapshot = app.session_snapshot();
        assert_eq!(snapshot.files, ["examples/first-light.amm", "new.amm"]);
        assert_eq!(snapshot.current, Some(0));
        assert_eq!(snapshot.transport.position, 1.25);
        assert!(!snapshot.transport.playing);
        Ok(())
    }

    #[test]
    fn session_restores_the_selected_duplicate_and_its_paused_position() -> anyhow::Result<()> {
        let directory = tempfile::tempdir()?;
        let recording = OsString::from("examples/first-light.amm");
        let saved = Session {
            files: vec![recording.clone(), "unused.amm".into(), recording],
            current: Some(2),
            played: vec![0, 2],
            transport: Transport {
                position: 1.25,
                playing: false,
            },
            volume: 135,
            repeat: false,
            repeat_all: true,
            shuffle: true,
            playlist_open: true,
        };
        let mut store = Store::new(directory.path());
        store.write(saved)?;
        let saved = store.read()?;
        let mut app = App::new(
            #[cfg(target_os = "linux")]
            None,
        );
        app.restore_session(store.read()?);
        assert_eq!(app.session_snapshot(), saved);
        let deadline = Instant::now() + Duration::from_secs(3);
        while app.list.current.is_none() && Instant::now() < deadline {
            app.poll_load();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(app.list.current, Some(app.list.entries[2].id));
        assert_eq!(app.session_snapshot(), saved);
        assert!(!app.song.lock().unwrap().as_ref().unwrap().playing());
        Ok(())
    }
}
