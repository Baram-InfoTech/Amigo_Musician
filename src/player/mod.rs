mod analyzer;
mod buffer;
mod buttons;
mod list_view;
mod meters;
mod openmpt;
mod output;
mod playback;
mod playlist;
mod seek;
mod session;
pub(crate) use session::ENQUEUE;
mod stage;
mod view;
#[cfg(test)]
mod voice_bench;
#[cfg(target_os = "linux")]
pub(crate) mod wayland_drop;
use amm_runtime::spatial::Layout;
use eframe::egui;
use output::{Monitor, Output};
use playback::Playback;
use std::{
    path::{Path, PathBuf},
    sync::mpsc,
    sync::{Arc, Mutex, atomic::AtomicBool},
};

type Song = Arc<Mutex<Option<Playback>>>;
mod overview;
use overview::{Lane, Overview};
type Loaded = anyhow::Result<(Playback, Overview)>;
struct FileBatch {
    at: usize,
    play: bool,
    task: crate::busy::Task<Vec<playlist::Import>>,
}
struct Loading {
    progress: crate::busy::Progress,
    id: u64,
    interactive: bool,
    result: mpsc::Receiver<Loaded>,
}
pub struct App {
    pub(crate) launcher: Option<crate::single_instance::Inbox>,
    loading: Option<Loading>,
    imports: std::collections::VecDeque<FileBatch>,
    list: playlist::Playlist,
    session: Option<session::Store>,
    session_active: bool,
    resume: Option<(u64, session::Transport)>,
    wanted: Option<(u64, bool)>,
    prepared: Option<(u64, Playback, Overview)>,
    planned: Option<u64>,
    finished: bool,
    buffering: Option<u8>,
    pinned: bool,
    window_menu_pos: Option<egui::Pos2>,
    rows: Vec<(usize, egui::Rect)>,
    list_rect: egui::Rect,
    playlist_open: bool,
    playlist_folder: Option<playlist::PlaylistFile>,
    playlist_folder_mismatch: bool,
    inspection: Option<mpsc::Receiver<list_view::Inspection>>,
    #[cfg(target_os = "linux")]
    wayland_drop: Option<wayland_drop::Receiver>,
    song: Song,
    seeking: Option<seek::Seeking>,
    saving: Option<crate::busy::Task<()>>,
    output: Option<Output>,
    output_dialog: crate::device_output::Dialog,
    monitor: Monitor,
    overview: Overview,
    lyric_height: f32,
    spectrum: analyzer::SpectrumDisplay,
    volume: u8,
    repeat: Arc<AtomicBool>,
    filename: String,
    pending_title: bool,
    file_error: String,
    format_notice: crate::dialogs::FormatNotice,
    audio_error: String,
    selected: usize,
    show_stage: bool,
    about: crate::about::Dialog,
    browser: crate::browser::Browser,
    show_info: bool,
    cover: Option<egui::TextureHandle>,
}
impl App {
    fn update_title(&self, ctx: &egui::Context) {
        let name = crate::i18n::tr("아미고 플레이어");
        let title = if self.filename.is_empty() {
            name.into()
        } else {
            format!("{name} — {}", self.filename)
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
    }
    pub fn new(#[cfg(target_os = "linux")] wayland_drop: Option<wayland_drop::Receiver>) -> Self {
        let song = Song::default();
        let monitor = Arc::new(Mutex::new([0.; analyzer::N]));
        let repeat = Arc::new(AtomicBool::new(false));
        let preferred = crate::single_instance::directory("player")
            .ok()
            .and_then(|dir| crate::device_output::Request::startup(&dir));
        let connect = |s| Output::connect(song.clone(), monitor.clone(), repeat.clone(), s);
        let output = preferred
            .as_ref()
            .and_then(|s| connect(Some(s)).ok())
            .map_or_else(|| connect(None), Ok);
        let audio_error = output
            .as_ref()
            .err()
            .map(ToString::to_string)
            .unwrap_or_default();
        Self {
            #[cfg(target_os = "linux")]
            wayland_drop,
            song,
            seeking: None,
            saving: None,
            monitor,
            output: output.ok(),
            output_dialog: Default::default(),
            overview: Overview::default(),
            lyric_height: 0.,
            spectrum: Default::default(),
            volume: 100,
            repeat,
            filename: String::new(),
            pending_title: false,
            file_error: String::new(),
            format_notice: Default::default(),
            audio_error,
            launcher: None,
            loading: None,
            imports: Default::default(),
            list: Default::default(),
            session: None,
            session_active: false,
            resume: None,
            wanted: None,
            prepared: None,
            planned: None,
            finished: false,
            buffering: None,
            pinned: false,
            window_menu_pos: None,
            rows: Vec::new(),
            list_rect: egui::Rect::NOTHING,
            playlist_open: false,
            playlist_folder: None,
            playlist_folder_mismatch: false,
            inspection: None,
            selected: 0,
            show_stage: false,
            about: Default::default(),
            browser: Default::default(),
            show_info: false,
            cover: None,
        }
    }
    fn wayland_window_menu(&self) -> bool {
        #[cfg(target_os = "linux")]
        {
            self.wayland_drop.is_some()
        }
        #[cfg(not(target_os = "linux"))]
        {
            false
        }
    }
    pub fn add_files(&mut self, paths: impl IntoIterator<Item = PathBuf>, at: usize, play: bool) {
        self.add_files_with_portal(paths, at, play, playlist::portal_root().as_deref());
    }
    fn add_files_with_portal(
        &mut self,
        paths: impl IntoIterator<Item = PathBuf>,
        at: usize,
        play: bool,
        portal_root: Option<&Path>,
    ) {
        let paths: Vec<_> = paths.into_iter().collect();
        if paths.is_empty() {
            return;
        }
        if self.imports.is_empty() && !paths.iter().any(|path| playlist::is_list(path)) {
            let first = self.insert_songs(at.min(self.list.entries.len()), paths);
            self.start_added_songs(first.map(|id| (id, true)), play);
            return;
        }
        let portal = portal_root.map(Path::to_owned);
        match crate::busy::Task::start("player-playlist", move || {
            Ok(playlist::read_files(paths, portal.as_deref()))
        }) {
            Ok(task) => self.imports.push_back(FileBatch { at, play, task }),
            Err(e) => self.file_error = e.to_string(),
        }
    }

    fn poll_imports(&mut self) {
        // 먼저 연 큰 목록의 처리가 늦더라도 파일을 받은 순서대로 적용한다.
        let Some(result) = self.imports.front().and_then(|batch| batch.task.poll()) else {
            return;
        };
        let FileBatch { at, play, .. } = self.imports.pop_front().unwrap();
        let imports = match result {
            Ok(imports) => imports,
            Err(e) => {
                self.file_error = e.to_string();
                return;
            }
        };
        let mut index = at.min(self.list.entries.len());
        let mut first = None;
        for item in imports {
            use playlist::Import;
            let (songs, interactive) = match item {
                Import::Song(path) => (vec![path], true),
                Import::Error(error) => {
                    self.file_error = if self.format_notice.capture(&error) {
                        error.root_cause().to_string()
                    } else {
                        format!("{error:#}")
                    };
                    continue;
                }
                Import::Folder(file) => {
                    self.playlist_folder = Some(file);
                    self.playlist_folder_mismatch = false;
                    continue;
                }
                Import::Replace(songs) => {
                    self.reset_playlist();
                    index = 0;
                    first = None;
                    (songs, false)
                }
            };
            let count = songs.len();
            if let Some(id) = self.insert_songs(index, songs) {
                first.get_or_insert((id, interactive));
            }
            index += count;
        }
        self.start_added_songs(first, play);
    }
    fn reset_playlist(&mut self) {
        self.session_active = true;
        self.list.clear();
        self.loading = None;
        self.inspection = None;
        self.clear_playback();
        self.file_error.clear();
        self.playlist_open = true;
        self.playlist_folder = None;
    }
    fn insert_songs(&mut self, index: usize, songs: Vec<PathBuf>) -> Option<u64> {
        let mut first = None;
        for (offset, song) in songs.into_iter().enumerate() {
            first.get_or_insert(self.list.insert(index + offset, song));
        }
        self.session_active |= first.is_some();
        first
    }
    fn start_added_songs(&mut self, first: Option<(u64, bool)>, play: bool) {
        if let Some((id, interactive)) = first {
            self.invalidate_plan();
            if play || (self.list.current.is_none() && self.wanted.is_none()) {
                self.select(id);
                self.wanted = Some((id, interactive));
            }
        }
    }
    fn connect_playlist_folder(&mut self, base: &Path) {
        let Some(file) = &self.playlist_folder else {
            return;
        };
        if !file.has_relative_song(base) {
            self.playlist_folder_mismatch = true;
            return;
        }
        let songs = file.resolve(base);
        self.reset_playlist();
        let first = self.insert_songs(0, songs);
        self.start_added_songs(first.map(|id| (id, false)), true);
    }
    fn invalidate_plan(&mut self) {
        self.planned = None;
        self.prepared = None;
    }
    fn select(&mut self, id: u64) {
        self.resume = None;
        self.wanted = Some((id, true));
        self.finished = false;
        if let Some(e) = self.list.entries.iter_mut().find(|e| e.id == id) {
            e.error = None;
        }
    }
    fn start_load(&mut self, id: u64, interactive: bool) {
        let Some(entry) = self.list.entries.iter().find(|e| e.id == id) else {
            return;
        };
        let source = entry.path.clone();
        let volume = self.volume;
        let resume = self.resume.filter(|(target, _)| *target == id);
        let (rate, layout) = self
            .output
            .as_ref()
            .map_or((48000, Layout::Stereo), |o| (o.rate, o.layout));
        let (send, result) = mpsc::channel();
        let progress = crate::busy::Progress::default();
        let reporter = progress.clone();
        std::thread::spawn(move || {
            reporter.track(|| {
                let loaded = if interactive {
                    Playback::open(&source, rate, layout)
                } else {
                    Playback::open_list_entry(&source, rate, layout, false)
                }
                .map(|(mut p, v)| {
                    if let Playback::Sequence(engine) = &mut p {
                        engine.volume(volume);
                        crate::audio_gpu::configure(engine, crate::audio_gpu::Mode::Ahead);
                        engine.enable_playback_cache(amm_runtime::checkpoint::Cache::shared());
                    }
                    if let Some((_, state)) = resume
                        && state.position.is_finite()
                        && state.position > 0.
                    {
                        p.seek(state.position);
                    }
                    (p, v)
                });
                let _ = send.send(loaded);
            })
        });
        self.loading = Some(Loading {
            progress,
            id,
            interactive,
            result,
        });
    }
    fn poll_load(&mut self) {
        self.poll_imports();
        self.poll_seek();
        if let Some(result) = self.saving.as_ref().and_then(crate::busy::Task::poll) {
            self.saving = None;
            if let Err(e) = result {
                self.file_error = format!("저장 실패 · {e}");
            }
        }
        if let Some(load) = &self.loading {
            let result = match load.result.try_recv() {
                Ok(r) => Some(r),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(_) => Some(Err(anyhow::anyhow!("파일 로딩이 중단되었습니다"))),
            };
            if let Some(result) = result {
                let load = self.loading.take().unwrap();
                if (self.planned == Some(load.id) || self.wanted.is_some_and(|w| w.0 == load.id))
                    && let Some(entry) = self.list.entries.iter_mut().find(|e| e.id == load.id)
                {
                    match result {
                        Ok((p, v)) => {
                            entry.title = v.title.clone();
                            entry.duration = Some(p.seconds().1);
                            self.prepared = Some((load.id, p, v));
                        }
                        Err(_) if self.wanted == Some((load.id, true)) && !load.interactive => {}
                        Err(e) => {
                            let reason = format!("{e:#}");
                            entry.error = Some(reason.clone());
                            if self.wanted == Some((load.id, true)) {
                                self.format_notice.capture(&e);
                                self.file_error = reason;
                            }
                            if self.wanted == Some((load.id, false)) {
                                self.wanted =
                                    self.list.next_after(Some(load.id)).map(|id| (id, false));
                                if let Some((_, state)) =
                                    self.resume.take().filter(|r| r.0 == load.id)
                                {
                                    self.resume = self.wanted.map(|(next, _)| {
                                        (
                                            next,
                                            session::Transport {
                                                position: 0.,
                                                ..state
                                            },
                                        )
                                    });
                                }
                                self.finished = self.wanted.is_none();
                            } else if self.wanted == Some((load.id, true)) {
                                self.wanted = None;
                            }
                            self.invalidate_plan();
                        }
                    }
                }
            }
        }
        let (ended, near_end, buffering) = self
            .output
            .as_ref()
            .and_then(|out| {
                let song = self.song.lock().unwrap();
                let p = song.as_ref()?;
                let q = out.renderer.shared.queue.lock().unwrap();
                let (now, total) = p.seconds();
                Some((
                    q.finished(),
                    q.playing(p.playing()) && total - q.cursor().map_or(now, |c| c.seconds) <= 15.,
                    q.buffer_percent(p.playing()),
                ))
            })
            .unwrap_or_default();
        self.buffering = buffering;
        if self.wanted.is_none()
            && !self.finished
            && (ended || near_end)
            && !self.repeat.load(std::sync::atomic::Ordering::Relaxed)
        {
            if self.planned.is_none() {
                self.planned = self.list.next();
            }
            if ended {
                self.wanted = self.planned.map(|id| (id, false));
                self.finished = self.wanted.is_none();
            }
        }
        if let Some((id, _)) = self.wanted
            && self.prepared.as_ref().is_some_and(|p| p.0 == id)
        {
            let (_, p, v) = self.prepared.take().unwrap();
            self.wanted = None;
            self.planned = None;
            self.finished = false;
            self.list.started(id);
            let path = self
                .list
                .entries
                .iter()
                .find(|e| e.id == id)
                .unwrap()
                .path
                .clone();
            let play = self.resume.take().is_none_or(|(target, state)| {
                target != id || (state.playing && p.position() < v.end)
            });
            self.install(p, v, &path, play);
        }
        let target = self.wanted.or(self.planned.map(|id| (id, false)));
        if let Some((id, manual)) = target
            && self.loading.is_none()
            && !self.prepared.as_ref().is_some_and(|p| p.0 == id)
        {
            self.prepared = None;
            self.start_load(id, manual);
        }
    }
    fn install(&mut self, mut p: Playback, overview: Overview, path: &Path, play: bool) {
        self.seeking = None;
        self.filename = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        self.pending_title = true;
        self.spectrum = Default::default();
        self.overview = overview;
        self.lyric_height = 0.;
        self.cover = None;
        self.show_info = false;
        self.show_stage = false;
        self.selected = 0;
        if let Some(out) = &self.output
            && p.output_layout() != out.layout
        {
            p.set_output_layout(out.layout);
        }
        p.volume(self.volume);
        let play = play && self.output.is_some();
        self.buffering = play.then_some(0);
        if play {
            p.play();
        } else {
            p.pause();
        }
        let mut song = self.song.lock().unwrap();
        *self.monitor.lock().unwrap() = [0.; analyzer::N];
        self.reset_buffer(!play);
        *song = Some(p);
        self.file_error.clear();
    }
    fn change_output(&mut self, request: crate::device_output::Request) {
        if let Some(out) = &mut self.output
            && (out.layout, out.rate, out.format)
                == (
                    request.settings.layout,
                    request.settings.rate,
                    request.settings.format,
                )
        {
            self.audio_error = out
                .streams
                .replace(&request.devices)
                .and_then(|_| Ok(request.save(&crate::single_instance::directory("player")?)?))
                .err()
                .map_or_else(String::new, |e| format!("{e:#}"));
            return;
        }
        match Output::connect(
            self.song.clone(),
            self.monitor.clone(),
            self.repeat.clone(),
            Some(&request),
        ) {
            Ok(next) => {
                // 장치를 바꿀 때에도 미리 렌더한 위치가 아닌 실제 들리던 박으로 복원한다.
                let player = self.song.lock().unwrap().take();
                let target = player.as_ref().map(|p| {
                    let mut t = session::Transport {
                        position: p.position(),
                        playing: p.playing(),
                    };
                    if let Some(old) = &self.output {
                        let mut q = old.renderer.shared.queue.lock().unwrap();
                        t.playing = q.playing(t.playing);
                        if let Some(cursor) = q.cursor() {
                            t.position = cursor.position;
                        }
                        q.reset();
                        q.pause(true);
                    }
                    t
                });
                // 미리 읽은 다음 곡도 새 샘플레이트와 채널 수로 다시 준비한다.
                if self.output.as_ref().map(|o| (o.rate, o.layout))
                    != Some((next.rate, next.layout))
                {
                    self.loading = None;
                    self.prepared = None;
                }
                self.output = Some(next);
                if let (Some(player), Some(target)) = (player, target) {
                    self.prepare_seek(
                        player,
                        target,
                        Some((request.settings.rate, request.settings.layout)),
                    );
                }
                self.audio_error = crate::single_instance::directory("player")
                    .and_then(|d| request.save(&d))
                    .err()
                    .map_or_else(String::new, |e| format!("출력 설정 저장 실패 · {e}"));
            }
            Err(e) => self.audio_error = e.to_string(),
        }
    }
    // Transport edits and producer publication both acquire song before queue.
    fn reset_buffer(&self, paused: bool) {
        if let Some(out) = &self.output {
            let mut q = out.renderer.shared.queue.lock().unwrap();
            q.reset();
            q.pause(paused);
            out.renderer.shared.notify();
        }
    }
    fn finish_track(&mut self) {
        if self.wanted.is_some() {
            return;
        }
        if let Some(job) = &mut self.seeking {
            job.target.playing = false;
            job.move_to(self.overview.end);
        }
        self.control(|p| {
            p.pause();
            p.seek(self.overview.end);
            self.reset_buffer(true);
        });
        // 미리 준비한 곡을 우선 사용한다. 명시적인 끝 이동은 한 곡 반복을 건너뛴다.
        self.wanted = self
            .planned
            .or_else(|| self.list.next())
            .map(|id| (id, false));
        self.finished = self.wanted.is_none();
    }
    fn clear_playback(&mut self) {
        self.buffering = None;
        self.seeking = None;
        self.resume = None;
        self.wanted = None;
        self.invalidate_plan();
        self.finished = true;
        {
            let mut song = self.song.lock().unwrap();
            self.reset_buffer(true);
            *song = None;
        }
        *self.monitor.lock().unwrap() = [0.; analyzer::N];
        self.overview = Default::default();
        self.spectrum = Default::default();
        self.lyric_height = 0.;
        self.cover = None;
        self.show_info = false;
        self.show_stage = false;
        self.selected = 0;
        self.filename.clear();
        self.pending_title = true;
    }
    fn toggle(&mut self) {
        self.finished = false;
        if let Some(job) = &mut self.seeking {
            job.target.playing = !job.target.playing;
            if job.target.playing && job.target.position >= self.overview.end {
                job.move_to(0.);
            }
            return;
        }
        if let Some(out) = &self.output {
            self.control(|p| {
                let mut q = out.renderer.shared.queue.lock().unwrap();
                if q.playing(p.playing()) {
                    q.pause(true);
                    p.pause();
                } else {
                    q.pause(false);
                    if !q.draining_end() {
                        if q.cursor().is_none() {
                            q.reset();
                            if p.position() >= self.overview.end {
                                p.seek(0.);
                            }
                        }
                        p.play();
                    }
                }
                out.renderer.shared.notify();
            });
        }
    }
    fn control(&self, f: impl FnOnce(&mut Playback)) {
        if let Some(p) = self.song.lock().unwrap().as_mut() {
            f(p)
        }
    }
    fn save_async(&mut self, save: impl FnOnce() -> anyhow::Result<()> + Send + 'static) {
        self.file_error.clear();
        match crate::busy::Task::start("player-save", save) {
            Ok(task) => self.saving = Some(task),
            Err(e) => self.file_error = e.to_string(),
        }
    }
    fn save_copy(&mut self) {
        if self.saving.is_some() {
            return;
        }
        if let Some(mut path) = rfd::FileDialog::new()
            .add_filter("AMM", &["amm"])
            .set_file_name(format!("{} - spatial.amm", self.overview.title))
            .save_file()
        {
            if path.extension().is_none() {
                path.set_extension("amm");
            }
            let project = self.song.lock().unwrap().as_ref().and_then(|p| match p {
                Playback::Sequence(p) => Some(p.project().clone()),
                Playback::Tracker(_) => None,
            });
            if let Some(p) = project {
                self.save_async(move || p.save(&path));
            }
        }
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        while self.imports.is_empty()
            && let Some(args) = self.launcher.as_ref().and_then(|l| l.next(ctx))
        {
            self.handle_launch(args, false);
        }
    }
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let _timer = crate::acceleration::FrameTimer::start(ui, "player");
        #[cfg(target_os = "linux")]
        if let Some(result) = self.wayland_drop.as_mut().and_then(|drop| drop.poll()) {
            match result {
                Ok((paths, pos)) => self.drop_files(
                    paths,
                    Some(egui::pos2(pos.0 as f32, pos.1 as f32) / ui.ctx().zoom_factor()),
                ),
                Err(error) => self.file_error = error.to_string(),
            }
        }
        let dropped = ui.input_mut(|i| std::mem::take(&mut i.raw.dropped_files));
        if !dropped.is_empty() {
            self.drop_files(
                dropped.iter().map(|f| f.path().to_owned()).collect(),
                ui.input(|i| i.pointer.latest_pos()),
            );
        }
        if let Some(out) = &mut self.output
            && let Some(err) = out.streams.error()
        {
            self.audio_error = err;
            if out.streams.empty() {
                self.output = None;
                self.control(Playback::pause);
            }
        }
        self.poll_load();
        self.inspect_entries();
        self.save_session(false);
        if self.pending_title {
            crate::formula_input::clear(ui.ctx());
            self.update_title(ui.ctx());
            self.pending_title = false;
        }
        view::show(self, ui);
        if let Some(pos) = self.window_menu_pos.take()
            && let Some(window) = frame.winit_window()
        {
            #[cfg(target_os = "linux")]
            window.show_window_menu(winit::dpi::PhysicalPosition::new(
                f64::from(pos.x * ui.ctx().pixels_per_point()),
                f64::from(pos.y * ui.ctx().pixels_per_point()),
            ));
            #[cfg(not(target_os = "linux"))]
            let _ = (pos, window);
        }
        if let Some(s) = self
            .output_dialog
            .show(ui.ctx(), self.seeking.is_none() && self.wanted.is_none())
        {
            self.change_output(s);
        }
        self.info_dialog(ui.ctx());
        self.about.show(ui.ctx(), "player");
        self.browser.update(ui.ctx(), frame, self.pinned);
        if self.show_stage {
            stage::show(self, ui.ctx());
        }
        view::playlist_folder(self, ui.ctx());
        self.format_notice.show(ui.ctx());
        if self.saving.is_some() && ui.input(|i| i.viewport().close_requested()) {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        if self.wanted.is_some()
            || self.seeking.is_some()
            || self.saving.is_some()
            || self.buffering.is_some()
            || !self.imports.is_empty()
        {
            // 대기 중인 다음 곡의 미리 읽기 진행률은 현재 작업에 표시하지 않는다.
            let percent = if let Some((id, _)) = self.wanted {
                self.loading
                    .as_ref()
                    .filter(|load| load.id == id)
                    .and_then(|load| load.progress.percent())
            } else if let Some(job) = &self.seeking {
                job.task.progress.percent()
            } else if let Some(job) = &self.saving {
                job.progress.percent()
            } else if let Some(batch) = self.imports.front() {
                batch.task.progress.percent()
            } else {
                self.buffering
            };
            crate::busy::playback(ui, percent);
        }
    }
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        crate::acceleration::shutdown(_gl);
        self.save_session(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finish_track_uses_preloaded_next_song_even_with_single_repeat() -> anyhow::Result<()> {
        use std::sync::atomic::Ordering;

        let mut app = App::new(
            #[cfg(target_os = "linux")]
            None,
        );
        let path = Path::new("examples/first-light.amm");
        let first = app.list.insert(0, path.to_owned());
        let next = app.list.insert(1, path.to_owned());
        let (current, overview) = Playback::open_list_entry(path, 48000, Layout::Stereo, false)?;
        let (prepared, next_overview) =
            Playback::open_list_entry(path, 48000, Layout::Stereo, false)?;
        app.overview = overview;
        *app.song.lock().unwrap() = Some(current);
        app.list.started(first);
        app.planned = Some(next);
        app.prepared = Some((next, prepared, next_overview));
        app.repeat.store(true, Ordering::Relaxed);

        app.finish_track();
        assert_eq!(app.wanted, Some((next, false)));
        {
            let song = app.song.lock().unwrap();
            let song = song.as_ref().unwrap();
            assert_eq!(song.position(), app.overview.end);
            assert!(!song.playing());
        }
        app.poll_load();
        assert_eq!(app.list.current, Some(next));
        assert!(app.loading.is_none());
        assert!(app.repeat.load(Ordering::Relaxed));

        app.finish_track();
        assert!(app.wanted.is_none());
        assert!(app.finished);
        Ok(())
    }

    fn finish_imports(app: &mut App) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        assert!(!app.imports.is_empty());
        while !app.imports.is_empty() {
            app.poll_imports();
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    #[test]
    fn aml_open_and_drop_replace_the_queue_and_show_the_panel() -> anyhow::Result<()> {
        let directory = tempfile::tempdir()?;
        let list = directory.path().join("winter.aml");
        let broken = directory.path().join("broken.aml");
        let empty = directory.path().join("empty.aml");
        std::fs::write(&list, r#"{"version":1,"paths":["first.amm","second.amm"]}"#)?;
        std::fs::write(&broken, "[")?;
        std::fs::write(&empty, r#"{"version":1,"paths":[]}"#)?;
        let mut app = App::new(
            #[cfg(target_os = "linux")]
            None,
        );
        app.add_files([PathBuf::from("old.amm")], usize::MAX, true);
        let old_id = app.wanted.unwrap().0;
        app.list.started(old_id);
        app.planned = Some(old_id);
        let (_sender, result) = mpsc::channel();
        app.loading = Some(Loading {
            progress: Default::default(),
            id: old_id,
            interactive: false,
            result,
        });

        app.add_files([broken], usize::MAX, true);
        finish_imports(&mut app);
        assert_eq!(app.list.current, Some(old_id));
        assert!(!app.playlist_open);
        assert!(!app.file_error.is_empty());

        let newer = directory.path().join("newer.aml");
        std::fs::write(&newer, r#"{"version":3,"items":[]}"#)?;
        app.add_files([newer], usize::MAX, true);
        finish_imports(&mut app);
        assert_eq!(app.list.current, Some(old_id));
        assert!(
            app.file_error
                .starts_with(amm_runtime::archive::UPDATE_MESSAGE)
        );

        app.add_files([list.clone()], usize::MAX, true);
        finish_imports(&mut app);
        assert!(app.playlist_open);
        assert!(app.loading.is_none() && app.planned.is_none());
        assert_eq!(app.list.current, None);
        assert_eq!(app.list.entries.len(), 2);
        let first = &app.list.entries[0];
        assert_eq!(first.path, directory.path().join("first.amm"));
        assert_ne!(first.id, old_id);
        assert_eq!(app.wanted, Some((first.id, false)));

        app.list_rect = egui::Rect::from_min_max(egui::pos2(100., 0.), egui::pos2(200., 300.));
        let in_panel = Some(app.list_rect.center());
        app.drop_files(vec![PathBuf::from("extra.amm")], in_panel);
        assert_eq!(app.list.entries.len(), 3);
        assert_eq!(app.wanted, Some((app.list.entries[0].id, false)));
        app.drop_files(vec![list], in_panel);
        finish_imports(&mut app);
        assert!(app.playlist_open);
        assert_eq!(app.list.entries.len(), 2);
        assert_eq!(app.wanted, Some((app.list.entries[0].id, false)));

        app.playlist_open = false;
        app.drop_files(vec![empty], None);
        finish_imports(&mut app);
        assert!(app.playlist_open);
        assert!(app.list.entries.is_empty());
        assert!(app.wanted.is_none());
        Ok(())
    }

    #[test]
    fn forwarded_aml_waits_for_its_folder_then_replaces_the_queue() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let portal_root = dir.path().join("doc");
        let forwarded = portal_root.join("125e119d/winter.aml");
        std::fs::create_dir_all(forwarded.parent().unwrap())?;
        let source = portal_root.join("folder-id/Carols");
        std::fs::create_dir_all(source.join("곡"))?;
        let song = source.join("곡/첫 곡.amm");
        std::fs::copy("examples/first-light.amm", &song)?;
        let absolute = dir.path().join("absolute.amm");
        let body = serde_json::json!({
            "version": 1,
            "paths": ["곡/첫 곡.amm", absolute, "missing.amm"]
        })
        .to_string();
        std::fs::write(&forwarded, &body)?;
        let via_folder = source.join("winter.aml");
        std::fs::write(&via_folder, &body)?;

        let mut app = App::new(
            #[cfg(target_os = "linux")]
            None,
        );
        let old = app.list.insert(0, "old.amm".into());
        app.list.started(old);
        app.add_files_with_portal([forwarded], usize::MAX, true, Some(&portal_root));
        finish_imports(&mut app);
        assert!(app.playlist_folder.is_some());
        assert_eq!(app.list.current, Some(old));
        app.connect_playlist_folder(dir.path());
        assert!(app.playlist_folder_mismatch);
        assert_eq!(app.list.current, Some(old));

        app.connect_playlist_folder(&source);
        assert!(app.playlist_folder.is_none());
        assert!(app.playlist_open);
        assert_eq!(app.list.current, None);
        assert_eq!(app.list.entries[0].path, song);
        assert_eq!(app.list.entries[1].path, absolute);
        assert_eq!(app.list.entries[2].path, source.join("missing.amm"));
        assert_eq!(app.wanted, Some((app.list.entries[0].id, false)));
        let (_, overview) = Playback::open_list_entry(&song, 48000, Layout::Stereo, false)?;
        assert!(overview.end > 0.);

        app.add_files_with_portal([via_folder], usize::MAX, true, Some(&portal_root));
        finish_imports(&mut app);
        assert!(app.playlist_folder.is_none());
        assert_eq!(app.list.entries[0].path, song);
        Ok(())
    }
}
