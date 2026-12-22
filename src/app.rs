//! 모드와 도킹 패널을 연결하는 편집기 상태다.
//! 같은 패널을 여러 개 열 수 있으므로 곡 데이터는 하나만 두고 패널별 표시 상태와 구분한다.

use crate::{
    audio::*,
    input::{self, Event, Mapping, Server},
    layout::{self, View},
    project::*,
    transport::Transport,
};
use anyhow::Result;
use eframe::egui::{self, Ui};
use egui_dock::DockState;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    path::PathBuf,
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};
#[cfg(feature = "ace-lego")]
#[path = "ace.rs"]
mod ace;
#[cfg(feature = "ace-lego")]
pub(crate) use ace::Lego;
#[path = "ai.rs"]
mod ai;
#[path = "history_files.rs"]
mod history_files;
#[path = "recovery.rs"]
mod recovery;
#[path = "shortcuts.rs"]
pub(crate) mod shortcuts;
#[path = "song_range.rs"]
mod song_range;
#[path = "workspace_ui.rs"]
mod workspace_ui;
pub(crate) fn settings() -> PathBuf {
    #[cfg(target_os = "windows")]
    if let Some(path) = std::env::var_os("APPDATA") {
        return PathBuf::from(path).join("Amigo Musician");
    }
    let dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")
        });
    dir.join("amigo-musician")
}
const LAYOUT_VERSION: u8 = 1;
const WORKSPACE_COUNT: usize = layout::MIX_WORKSPACE + 1;

// 저장 시에는 도킹 트리를 빌리고, 읽을 때만 소유한다.
#[derive(serde::Serialize, serde::Deserialize)]
struct Workspaces<D = Vec<DockState<View>>> {
    version: u8,
    docks: D,
}
impl Workspaces {
    fn write(docks: &mut [DockState<View>], writer: impl std::io::Write) -> Result<()> {
        // 한 번도 열지 않은 모드의 화면 좌표는 무한대다. 그대로 저장하면 JSON의
        // null로 바뀌어 전체 배치를 읽을 수 없다. 탭 순서와 분할 비율은 유지하고
        // 다음 프레임에 다시 계산할 미확정 좌표만 유한한 값으로 초기화한다.
        for dock in docks.iter_mut() {
            for (_, node) in dock.iter_all_nodes_mut() {
                if node.rect().is_some_and(|rect| !rect.is_finite()) {
                    node.set_rect(egui::Rect::ZERO);
                }
                if let egui_dock::Node::Leaf(leaf) = node
                    && !leaf.viewport.is_finite()
                {
                    leaf.viewport = egui::Rect::ZERO;
                }
            }
        }
        serde_json::to_writer(
            writer,
            &Workspaces {
                version: LAYOUT_VERSION,
                docks,
            },
        )?;
        Ok(())
    }

    fn into_docks(self) -> Option<Vec<DockState<View>>> {
        // 모드 번호를 인덱스로 쓰므로 일부 모드가 누락된 배치는 통째로 기본값으로 돌린다.
        (self.version == LAYOUT_VERSION && self.docks.len() == WORKSPACE_COUNT)
            .then_some(self.docks)
    }
}

#[derive(Clone, Copy)]
pub enum Removal {
    Instrument { id: usize, replacement: usize },
    Channel(usize),
}
pub enum Status {
    Message(String),
    Error(String),
}
impl From<&str> for Status {
    fn from(text: &str) -> Self {
        Self::Message(text.to_owned())
    }
}
#[derive(Clone, Copy)]
pub struct AuditionNote {
    track: usize,
    pub voice: u64,
    pub key: u8,
    instrument: usize,
    pub region: Option<usize>,
}

// 폰의 NOTE와 UP이 한 프레임에 도착해도 드럼 타격은 보이게 한다.
// 실제 발음과 녹음에는 held만 쓰고, 표시에는 배정 후의 채널·악기·음으로 구분한다.
#[derive(Default)]
struct DrumFlashes(HashMap<(usize, usize, u8), Instant>);

impl DrumFlashes {
    fn hit(&mut self, note: AuditionNote, now: Instant) {
        self.0.insert(
            (note.track, note.instrument, note.key),
            now + Duration::from_millis(140),
        );
    }

    fn expire(&mut self, now: Instant) {
        self.0.retain(|_, end| *end > now);
    }

    fn extend_keys(&self, track: Option<usize>, instrument: usize, keys: &mut Vec<u8>) {
        for &(t, patch, key) in self.0.keys() {
            if patch == instrument && track.is_none_or(|i| t == i) && !keys.contains(&key) {
                keys.push(key);
            }
        }
    }
}

enum Launch {
    Open(std::ffi::OsString),
    Extract(PathBuf),
}

enum SongRequest {
    New,
    Open(PathBuf),
}

pub struct Studio {
    pub(crate) live: crate::live::State,
    pub(crate) live_pad: crate::live_pad::State,
    pub(crate) vocal: crate::vocal::State,
    pub(crate) library: crate::library::State,
    pub(crate) timeline_index: Option<std::sync::Arc<crate::timeline::Index>>,
    #[cfg(feature = "ace-lego")]
    ace: ace::Panel,
    ai: Option<ai::Bridge>,
    recovery: recovery::Recovery,
    pub(crate) shortcuts: shortcuts::Shortcuts,
    pub(crate) song_range: song_range::RangeEditor,
    pub(crate) note_clipboard: Vec<Note>,
    pub(crate) wave_clipboard: Option<crate::wave_tools::Clip>,
    clear_formulas: bool,
    pub(crate) wave_focus: Option<u64>,
    pub song_editor: crate::song_editor::Editor,
    pub about: crate::about::Dialog,
    browser: crate::browser::Browser,
    pub loading: Option<crate::file_load::FileLoad>,
    pub dropped: Vec<PathBuf>,
    #[cfg(target_os = "linux")]
    pub wayland_drop: Option<crate::wayland_drop::Receiver>,
    launcher: Option<crate::single_instance::Inbox>,
    launch_args: std::collections::VecDeque<Launch>,
    pub sheet: crate::sheet::Preview,
    pub audition_strength: f32,
    pub rhythm: crate::rhythm::Rhythm,
    pub file_dialog: rfd::FileDialog,
    pub export_dialog: Option<crate::mix_ui::ExportDialog>,
    pub effects_target: Option<usize>,
    pub console: crate::console_ui::State,
    pub(crate) show_inspector: bool,
    pub(crate) can_fold_inspector: bool,
    pub(crate) live_grid: crate::pattern_grid::Grid,
    pub(crate) arrange: crate::arrange::State,
    pub(crate) recording: Option<crate::arrange::Recording>,
    pub(crate) composition: crate::composition::Tools,
    pub pattern_grid: crate::pattern_grid::Grid,
    pub(crate) ensemble_editor: Option<crate::ensemble_ui::Editor>,
    pub command_editor: Option<crate::command_ui::CommandEditor>,
    pub p: Project,
    pub tr: Transport,
    pub audio: Audio,
    output_dialog: crate::device_output::Dialog,
    pub track: usize,
    pub patch: usize,
    pub mode: usize,
    pub live_direction: crate::timeline::Flow,
    pub record_direction: crate::timeline::Flow,
    pub selected_note: usize,
    pub(crate) note_selection: BTreeSet<usize>,
    // Shift 범위의 채널, 고정된 시작 박과 마지막 커서 박. 다른 위치에서 시작하면 새 범위를 만든다.
    pub(crate) selection_origin: Option<(usize, f64, f64)>,
    pub note_snap: f64,
    pub timeline_views: [crate::timeline::Window; 3],
    pub layout_edit: bool,
    pub dirty: bool,
    pub bank_selection: Option<crate::bank_ui::BankDialog>,
    pub removal: Option<Removal>,
    docks: Vec<DockState<View>>,
    pub status: Status,
    pub format_notice: crate::dialogs::FormatNotice,
    pub mic: Option<Mic>,
    pub mic_target: usize,
    pub path: Option<PathBuf>,
    pub last_open: Option<PathBuf>,
    rx: Receiver<(Instant, Event)>,
    bus: input::Bus,
    pub routes: BTreeMap<String, input_zones::Device>,
    pub server: Option<Server>,
    pub map: Mapping,
    held: HashMap<(String, u32), Vec<AuditionNote>>,
    drum_flashes: DrumFlashes,
    last_audition: Option<AuditionNote>,
    serial: u64,
    last: Instant,
    pub(crate) history: crate::edit_history::History,
    pending: Option<SongRequest>,
    record_conflict: Option<crate::edit_history::History>,
    confirm_quit: bool,
    allow_quit: bool,
    pub reference: Option<std::process::Child>,
}
impl Studio {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        ctx.set_fonts(crate::fonts::definitions());
        let appearance = crate::ui_theme::Appearance::read(
            &fs::read_to_string(settings().join("appearance")).unwrap_or_default(),
        );
        appearance.apply(ctx);
        let docks = fs::read(settings().join("layouts.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Workspaces>(&b).ok())
            .and_then(Workspaces::into_docks)
            .unwrap_or_else(|| (0..WORKSPACE_COUNT).map(layout::defaults).collect());
        let mut map: Mapping = fs::read_to_string(settings().join("controllers.json5"))
            .ok()
            .and_then(|s| json5::from_str(&s).ok())
            .unwrap_or_default();
        if let Some(octave) = fs::read_to_string(settings().join("keyboard-q-octave"))
            .ok()
            .and_then(|s| s.trim().parse().ok())
        {
            map.set_q_octave(octave);
        }
        let (tx, rx) = mpsc::channel();
        input::hardware(tx.clone());
        let p = Project::studio();
        let preferred = crate::device_output::Request::startup(&settings());
        let audio = Audio::new(preferred);
        if let Ok(saved) = fs::read_to_string(settings().join("audio-engine")) {
            audio.engine.restore(&saved);
        }
        audio.sync_channels(&p);
        audio.sync_effects(&p);
        Self {
            timeline_index: None,
            #[cfg(feature = "ace-lego")]
            ace: Default::default(),
            ai: None,
            recovery: Default::default(),
            shortcuts: shortcuts::Shortcuts::load(),
            export_dialog: None,
            show_inspector: false,
            can_fold_inspector: false,
            live_grid: Default::default(),
            arrange: Default::default(),
            live: Default::default(),
            live_pad: Default::default(),
            vocal: Default::default(),
            library: Default::default(),
            recording: None,
            composition: Default::default(),
            pattern_grid: Default::default(),
            console: Default::default(),
            effects_target: None,
            history: crate::edit_history::History::new(&p),
            song_range: Default::default(),
            note_clipboard: Vec::new(),
            wave_clipboard: None,
            clear_formulas: false,
            wave_focus: None,
            rhythm: Default::default(),
            song_editor: Default::default(),
            about: Default::default(),
            browser: Default::default(),
            dropped: Vec::new(),
            #[cfg(target_os = "linux")]
            wayland_drop: None,
            loading: None,
            launcher: None,
            launch_args: Default::default(),
            sheet: Default::default(),
            audition_strength: DIGITAL_STRENGTH,
            ensemble_editor: None,
            command_editor: None,
            file_dialog: rfd::FileDialog::new().set_parent(cc),
            bank_selection: None,
            removal: None,
            p,
            audio,
            output_dialog: Default::default(),
            tr: Default::default(),
            track: 0,
            patch: 0,
            mode: 0,
            live_direction: crate::timeline::Flow::Horizontal,
            record_direction: crate::timeline::Flow::Horizontal,
            selected_note: 0,
            note_selection: Default::default(),
            selection_origin: None,
            note_snap: 0.25,
            timeline_views: crate::timeline::Window::defaults(),
            layout_edit: false,
            dirty: false,
            docks,
            status: "준비".into(),
            format_notice: Default::default(),
            mic: None,
            mic_target: 0,
            path: None,
            last_open: None,
            rx,
            bus: tx,
            routes: BTreeMap::new(),
            server: None,
            map,
            held: Default::default(),
            drum_flashes: Default::default(),
            last_audition: None,
            serial: 0,
            last: Instant::now(),
            record_conflict: None,
            pending: None,
            confirm_quit: false,
            allow_quit: false,
            reference: None,
        }
    }
    fn workspace(&self) -> usize {
        match self.mode {
            layout::MIX_MODE => layout::MIX_WORKSPACE,
            0 => 0,
            1 if self.live_direction.vertical() => 1,
            1 => 2,
            2 => 3,
            layout::SCORE_MODE => layout::SCORE_WORKSPACE,
            layout::SONG_MODE => layout::SONG_WORKSPACE,
            _ => layout::SPACE_WORKSPACE,
        }
    }
    pub fn set_q_octave(&mut self, octave: Option<u8>) {
        let id = self.current_patch();
        if self.p.patches[id].keyboard_q_octave != octave {
            self.p.patches[id].keyboard_q_octave = octave;
            self.history.mark_assets("건반 옥타브 변경");
            self.dirty = true;
        }
    }
    fn persist(&mut self) {
        let r = (|| -> Result<()> {
            fs::create_dir_all(settings())?;
            let mut f = tempfile::NamedTempFile::new_in(settings())?;
            Workspaces::write(&mut self.docks, f.as_file_mut())?;
            f.persist(settings().join("layouts.json"))?;
            Ok(())
        })();
        if let Err(e) = r {
            self.status = Status::Error(e.to_string())
        }
    }
    pub fn idle(&self) -> bool {
        self.recording.is_none()
            && self.loading.is_none()
            && !self.tr.playing
            && self.mic.is_none()
            && self.reference.is_none()
    }
    pub(crate) fn next_preview_id(&mut self) -> u64 {
        self.serial += 1;
        self.serial
    }
    pub fn select_track(&mut self, i: usize) {
        if self.track != i {
            self.clear_note_selection();
        }
        self.track = i;
    }
    pub fn current_patch(&self) -> usize {
        if self.mode == 0 {
            self.patch
        } else {
            self.p.tracks[self.track].patch
        }
    }
    fn keyboard_octave(&self) -> Option<u8> {
        self.surface_octave(self.current_patch(), self.track)
    }
    pub fn surface_octave(&self, instrument: usize, track: usize) -> Option<u8> {
        let patch = &self.p.patches[instrument];
        crate::piano::keyboard_octave(
            &self.map,
            patch,
            patch.technique(self.tr.performance.technique(track)),
        )
    }
    fn held_keys(&self, track: Option<usize>, instrument: usize) -> impl Iterator<Item = u8> + '_ {
        self.held
            .values()
            .flatten()
            .filter(move |n| n.instrument == instrument && track.is_none_or(|t| n.track == t))
            .map(|n| n.key)
    }
    pub fn has_active_key(&self) -> bool {
        self.held_keys((self.mode != 0).then_some(self.track), self.current_patch())
            .next()
            .is_some()
    }
    pub(crate) fn surface_keys(&self, track: Option<usize>, instrument: usize) -> Vec<u8> {
        let mut keys = self.held_keys(track, instrument).collect();
        self.drum_flashes.extend_keys(track, instrument, &mut keys);
        keys
    }
    pub fn audition_note(&self, instrument: usize) -> Option<AuditionNote> {
        let matches = |n: &AuditionNote| {
            n.instrument == instrument
                && (self.p.patches[instrument].regions.is_empty() || n.region.is_some())
        };
        self.held
            .values()
            .flatten()
            .filter(|n| matches(n))
            .max_by_key(|n| n.voice)
            .copied()
            .or_else(|| self.last_audition.filter(matches))
    }
    fn remember_audition(&mut self, note: AuditionNote) {
        if self.mode == 0
            && self
                .p
                .patches
                .get(note.instrument)
                .is_some_and(|p| p.regions.is_empty() || note.region.is_some())
        {
            self.last_audition = Some(note);
        }
    }
    pub fn live(&mut self, e: Event) {
        match e {
            Event::Control(s, param, value) => self.route_control(&s, 0, param, value),
            Event::MidiExpression(s, channel, param, value) => {
                self.route_control(&s, channel, param, value)
            }
            Event::MidiCc(s, channel, cc, value) => {
                if let Some(param) = crate::project::MixParameter::from_cc(cc) {
                    self.route_control(&s, channel, param, value as f32 / 127.);
                }
            }
            Event::Device(n) => {
                self.connect_device(n);
            }
            Event::Surface(name, surface) => self.update_surface(name, surface),
            Event::Gone(n) => {
                let slots: Vec<_> = self.held.keys().filter(|(s, _)| s == &n).cloned().collect();
                for (s, id) in slots {
                    self.live(Event::Up(s, id));
                }
                self.disconnect_device(&n);
            }
            Event::Down(s, id, k, v) => {
                let dest = (self.track, self.current_patch(), k, v);
                self.play_input(s, id, vec![dest]);
            }
            Event::Up(s, id) => {
                if let Some(notes) = self.held.remove(&(s, id)) {
                    for note in notes {
                        self.tr.performance.off(note.voice, &self.audio.tx);
                        self.tr.up(note.voice);
                        self.remember_audition(note);
                    }
                }
            }
            Event::Keypad(..) => {}
            Event::Pad(..) | Event::Axis(..) => unreachable!("입력 어댑터에서 처리"),
        }
    }
    fn play_input(&mut self, s: String, id: u32, notes: Vec<(usize, usize, u8, f32)>) {
        if self.command_editor.is_some()
            || self.ensemble_editor.is_some()
            || self.export_dialog.is_some()
            || self.layout_edit
            || self.bank_selection.is_some()
            || self.removal.is_some()
            || self.pending.is_some()
            || self.confirm_quit
            || self.reference.is_some()
        {
            return;
        }
        self.live(Event::Up(s.clone(), id));
        let mut voices = Vec::new();
        let latency_ms = self.input_latency(&s);
        for (t, instrument, k, v) in notes {
            self.serial += 1;
            let slot = self.serial;
            if let Some(&v) = self.p.patches[instrument].switches.get(&k) {
                self.tr.controller_with_latency(
                    t,
                    MixParameter::Technique,
                    f32::from(v),
                    latency_ms,
                    &self.audio.tx,
                );
                continue;
            }
            let channel = (self.mode != 0
                || self.audio.plugins.iter().any(|s| s.track == t)
                || self.p.patches[instrument].tone.is_some()
                || !self.p.patches[instrument].regions.is_empty())
            .then_some(t);
            let first = self.tr.down_with_latency(slot, t, k, v, latency_ms);
            // 첫 음의 여러 샘플 레이어와 클릭이 오디오 콜백 경계에서 서로 갈라지지 않게 한 번에 보낸다.
            let batch = (first && self.rhythm.audible).then(mpsc::channel);
            let output = batch.as_ref().map_or(&self.audio.tx, |(tx, _)| tx);
            if first {
                self.tr.sync_effect_clock(output);
            }
            self.tr.performance.live(
                &self.p,
                amm_runtime::performance::NoteInput {
                    id: slot,
                    track: t,
                    channel,
                    instrument,
                    key: k,
                    strength: v,
                },
                self.tr.playing.then_some(self.tr.beat),
                self.mode == 0,
                output,
            );
            if let Some(source) = self.input_source(&s) {
                self.tr.performance.set_input_source(slot, source);
            }
            if let Some((_, notes)) = batch {
                let _ = self
                    .audio
                    .tx
                    .send(Sound::AlignMetronome(0., notes.try_iter().collect()));
            }
            let patch = &self.p.patches[instrument];
            let matched = &self.tr.performance.last_regions;
            let region = matched
                .iter()
                .copied()
                .find(|&i| patch.regions[i].trigger != Trigger::Release)
                .or_else(|| matched.first().copied());
            let note = AuditionNote {
                track: t,
                voice: slot,
                key: k,
                instrument,
                region,
            };
            if patch.family == Family::Drums || self.drum_surface(&s) {
                self.drum_flashes.hit(note, Instant::now());
            }
            self.remember_audition(note);
            voices.push(note);
        }
        if !voices.is_empty() {
            self.held.insert((s, id), voices);
        }
    }
    // 음원 디코더를 공유하는 명령행 변환기는 UI 언어팩 없이도 빌드할 수 있어야 한다.
    pub(crate) fn sample_dialog(&self) -> rfd::FileDialog {
        self.file_dialog
            .clone()
            .add_filter(
                crate::i18n::tr("오디오"),
                &crate::file_types::extensions(&["sample"]),
            )
            .add_filter(crate::i18n::tr("모든 파일"), &["*"])
    }

    fn removal_dialog(&mut self, ui: &Ui) {
        let Some(mut removal) = self.removal else {
            return;
        };
        let mut confirm = false;
        let dismiss = crate::dialogs::modal(ui.ctx(), "remove-project-item", |ui| {
            match &mut removal {
                Removal::Channel(id) => {
                    let t = &self.p.tracks[*id];
                    ui.heading(crate::i18n::tr("채널 삭제"));
                    let commands = self
                        .p
                        .controls
                        .iter()
                        .filter(|c| c.action.targets() == Some(&[*id]))
                        .count();
                    ui.label(format!(
                        "‘{}’ 채널의 음표 {}개와 이 채널만 대상으로 하는 명령 {}개를 삭제합니다.",
                        t.name,
                        t.notes.len(),
                        commands
                    ));
                }
                Removal::Instrument { id, replacement } => {
                    ui.heading(format!("‘{}’ 악기 삭제", self.p.patches[*id].name));
                    ui.label(crate::i18n::paragraph(
                        ui,
                        "이 악기를 사용하는 채널, 음표, 건반에 대신 연결할 악기",
                    ));
                    egui::ComboBox::from_id_salt("replacement")
                        .selected_text(&self.p.patches[*replacement].name)
                        .show_ui(ui, |ui| {
                            for (i, p) in self.p.patches.iter().enumerate() {
                                if i != *id && !p.auxiliary {
                                    ui.selectable_value(replacement, i, &p.name);
                                }
                            }
                        });
                }
            }
            ui.horizontal(|ui| {
                if ui.button(crate::i18n::tr("취소")).clicked() {
                    self.removal = None;
                }
                if ui.button(crate::i18n::tr("삭제")).clicked() {
                    confirm = true;
                }
            });
        });
        if dismiss || self.removal.is_none() {
            self.removal = None;
            return;
        }
        self.removal = Some(removal);
        if !confirm {
            return;
        }
        self.stop();
        match removal {
            Removal::Channel(id) => {
                self.audio.detach_plugin();
                self.p.remove_track(id);
                self.tr.remove_track_controls(id);
                self.shortcuts.remove_pedal_track(id);
                self.audio.sync_channels(&self.p);
                self.audio.sync_effects(&self.p);
                self.track = id.min(self.p.tracks.len() - 1);
                self.selected_note = 0;
            }
            Removal::Instrument { id, replacement } => {
                self.p.remove_patch(id, replacement);
                for patch in self
                    .note_clipboard
                    .iter_mut()
                    .filter_map(|note| note.patch.as_mut())
                {
                    if *patch == id {
                        *patch = replacement;
                    }
                    *patch -= usize::from(*patch > id);
                }
                self.patch = replacement - usize::from(replacement > id);
                for dock in &mut self.docks {
                    for (_, view) in dock.iter_all_tabs_mut() {
                        view.pinned = view.pinned.and_then(|p| {
                            if p == id {
                                None
                            } else {
                                Some(p - usize::from(p > id))
                            }
                        });
                    }
                }
            }
        }
        self.clear_note_selection();
        match removal {
            Removal::Channel(_) => self.history.mark("채널 삭제", None),
            _ => self.history.mark_assets("악기 삭제"),
        }
        self.dirty = true;
        self.removal = None;
    }
    fn play_reference(&mut self) {
        let Some(path) = &self.last_open else {
            return;
        };
        match std::process::Command::new("ffplay")
            .args(["-v", "error", "-nodisp", "-autoexit", "-af"])
            .arg(format!(
                "volume={},alimiter=limit=0.98:level=false:latency=true",
                f32::from(self.audio.master_percent) / 100.
            ))
            .args(["-f", "libopenmpt", "-i"])
            .arg(path)
            .spawn()
        {
            Ok(child) => self.reference = Some(child),
            Err(e) => self.status = Status::Error(e.to_string()),
        }
    }
    fn stop_reference(&mut self) {
        if let Some(mut c) = self.reference.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
    pub(crate) fn clear_note_selection(&mut self) {
        self.selection_origin = None;
        self.note_selection.clear();
        self.selected_note = 0;
    }

    pub(crate) fn remember_channel_edit(&mut self, label: &'static str) {
        self.history.mark(label, Some(self.track));
        self.dirty = true;
    }

    fn finish_edits(&mut self) {
        let (updated, conflict) = self.history.sync_phrases(&mut self.p);
        if updated {
            self.clear_note_selection();
        }
        if conflict {
            self.status =
                "서로 다른 동시 편집을 보존하기 위해 해당 구절 연결을 해제했습니다.".into();
        }
        self.history.finish(&self.p);
    }
    pub(crate) fn history_step(&mut self, redo: bool) {
        self.finish_edits();
        if let Some(target) = self.history.target(redo) {
            self.restore_edit(target);
        }
    }

    fn restore_edit(&mut self, target: usize) {
        self.finish_edits();
        self.stop();
        let restored = match self.history.restore(target) {
            Ok(p) => p,
            Err(e) => {
                self.status = Status::Error(format!("편집 시점 복원 실패 · {e}"));
                return;
            }
        };
        // 다른 가지에서 악기 번호가 달라졌으면 복사한 음표도 같은 악기를 가리키도록 맞춘다.
        let mut patch_map = BTreeMap::new();
        for note in &mut self.note_clipboard {
            let Some(id) = note.patch else {
                continue;
            };
            note.patch = *patch_map.entry(id).or_insert_with(|| {
                let old = self.p.patches.get(id)?;
                let same =
                    |p: &Patch| p.name == old.name && p.root == old.root && p.family == old.family;
                if restored.patches.get(id).is_some_and(same) {
                    return Some(id);
                }
                restored.patches.iter().position(|p| {
                    same(p)
                        && std::sync::Arc::ptr_eq(
                            &self.p.samples[old.sample].pcm,
                            &restored.samples[p.sample].pcm,
                        )
                })
            });
        }
        self.audio.detach_plugin();
        self.timeline_index = None;
        self.song_range.span = [0.; 2];
        self.arrange.clear_selection();
        self.vocal = Default::default();
        self.live.suggestion.clear();
        self.p = restored;
        self.console = Default::default();
        if self.mode == layout::MIX_MODE {
            self.audio.meters = amm_runtime::fx::Meters::new(self.p.tracks.len() + 69);
        }
        self.track = self.track.min(self.p.tracks.len() - 1);
        if self.mode != 0 || !self.p.patches.get(self.patch).is_some_and(|p| !p.auxiliary) {
            self.patch = self.p.tracks[self.track].patch;
        }
        let beat = self.tr.beat;
        self.shortcuts.reset_project();
        self.tr = Transport::default();
        self.tr.beat = beat;
        self.clear_note_selection();
        self.command_editor = None;
        self.ensemble_editor = None;
        self.song_editor = Default::default();
        self.sheet = Default::default();
        for dock in &mut self.docks {
            for (_, view) in dock.iter_all_tabs_mut() {
                view.pinned = view.pinned.filter(|&i| i < self.p.patches.len());
            }
        }
        self.audio.sync_channels(&self.p);
        self.audio.sync_effects(&self.p);
        self.dirty = !self.history.is_saved();
        self.status = "편집 시점 복원됨".into();
    }
    fn tick(&mut self, now: Instant) {
        let repeat = self.shortcuts.repeat && self.tr.playing && !self.tr.record;
        if let Err(error) = self.audio.poll_song() {
            self.stop();
            self.status = Status::Error(format!("재생 준비 실패 · {error}"));
            return;
        }
        // 준비 중에는 직접 재생 경로에서 박자가 따로 흐르지 않게 한다.
        if self.audio.preparing() {
            self.last = now;
        } else if let Some((beat, playing)) = self.audio.song_position() {
            self.tr.beat = beat;
            self.tr.playing = playing;
            self.last = now;
        } else if now > self.last {
            self.tr
                .advance(&self.p, (now - self.last).as_secs_f64(), &self.audio.tx);
            self.last = now;
        }
        // 수동 정지와 녹음 종료에는 반복하지 않는다.
        if repeat && !self.tr.playing && self.p.playback_end() > 0. {
            self.tr.beat = 0.;
            self.start(false);
        }
    }
    pub(crate) fn stop(&mut self) {
        if let Some(rec) = self.recording.as_mut() {
            // 오디오 콜백이 정지한 뒤 편곡 화면에서 테이크를 한꺼번에 반영한다.
            rec.stop_requested = true;
            return;
        }
        if let Some((beat, _)) = self.audio.song_position() {
            self.tr.beat = beat;
        }
        crate::live::finish(self);
        self.audio.stop_song();
        self.rhythm.idle_tempo_at = None;
        if self.tr.record && !self.tr.waiting_for_note {
            // 첫 음 없이 취소한 경우에는 직전 녹음의 되돌리기 기록을 보존한다.
            self.history.mark("연주 녹음", None);
            self.clear_note_selection();
            self.dirty = true;
        }
        self.tr.stop(&mut self.p, &self.audio.tx);
        self.held.clear();
        self.drum_flashes.0.clear();
        self.last_audition = None;
    }
    pub(crate) fn start(&mut self, rec: bool) {
        if !self.idle() || self.layout_edit {
            return;
        }
        if self.mode == layout::LIVE_MODE {
            crate::live::play(self, rec);
            return;
        }
        self.rhythm.idle_tempo_at = None;
        self.tr.set_recording_step(self.rhythm.step());
        // 악보 재생은 선행 렌더러에서, 녹음은 지연을 줄이기 위해 직접 처리한다.
        if !rec && self.audio.output_available() {
            match self.audio.start_song(&self.p, self.tr.beat) {
                Ok(()) => {
                    self.tr.prepare_spatial(&self.p);
                    self.tr.playing = true;
                    self.last = Instant::now();
                }
                Err(e) => self.status = Status::Error(e.to_string()),
            }
            return;
        }
        self.audio.sync_effects(&self.p);
        let armed = self.input_tracks();
        self.last = Instant::now();
        self.tr.set_output_rate(self.audio.rate);
        self.tr.start(&self.p, rec, armed, &self.audio.tx);
    }
    pub fn attach_launcher(
        &mut self,
        inbox: crate::single_instance::Inbox,
        args: Vec<std::ffi::OsString>,
    ) {
        self.launcher = Some(inbox);
        self.launch_args.extend(args.into_iter().map(Launch::Open));
        self.process_launches();
    }
    // 비동기 기준음 분석 결과도 요청한 파형 탭에서만 표시한다.
    pub(crate) fn wave_editor_mut(
        &mut self,
        view_id: u64,
    ) -> Option<&mut crate::wave_tools::Editor> {
        self.docks[0]
            .iter_all_tabs_mut()
            .find(|(_, v)| v.id == view_id)?
            .1
            .wave_editor
            .as_deref_mut()
    }
    pub fn can_import(&self) -> bool {
        self.idle()
            && !self.layout_edit
            && self.pending.is_none()
            && self.record_conflict.is_none()
            && self.bank_selection.is_none()
            && self.removal.is_none()
            && self.ensemble_editor.is_none()
            && self.command_editor.is_none()
            && self.export_dialog.is_none()
            && !self.confirm_quit
    }
    fn enqueue_files(&mut self, args: Vec<std::ffi::OsString>) {
        if !args.is_empty() && self.tr.playing && !self.tr.record {
            self.stop();
        }
        self.launch_args.extend(args.into_iter().map(Launch::Open));
        if !self.launch_args.is_empty() && !self.idle() {
            self.status = "녹음 또는 미리 듣기를 마치면 요청한 파일을 엽니다.".into();
        }
    }
    pub fn extract_dropped_trackers(&mut self) {
        self.launch_args
            .extend(self.dropped.drain(..).map(Launch::Extract));
    }
    fn process_launches(&mut self) {
        use crate::file_types::{Import, musician};
        while !self.launch_args.is_empty() && self.can_import() {
            let arg = match self.launch_args.pop_front().unwrap() {
                Launch::Open(arg) => arg,
                Launch::Extract(path) => {
                    self.open_instruments(path);
                    continue;
                }
            };
            if arg == "--listen" {
                if self.server.is_none() {
                    self.launch_server();
                }
                if let Some(server) = &self.server {
                    println!("Amigo {}  {}", server.address, server.pin);
                }
            } else {
                let path = PathBuf::from(arg);
                #[cfg(feature = "ace-lego")]
                if path.is_dir() && self.open_ace_folder(&path) {
                    continue;
                }
                match musician(&path) {
                    Some(Import::Song | Import::Tracker) => {
                        self.request_song(SongRequest::Open(path))
                    }
                    Some(Import::Instrument) => self.open_instruments(path),
                    Some(Import::Sample) => {
                        let mut paths = vec![path];
                        while let Some(Launch::Open(arg)) = self.launch_args.front()
                            && musician(std::path::Path::new(arg)) == Some(Import::Sample)
                        {
                            paths.push(PathBuf::from(arg));
                            self.launch_args.pop_front();
                        }
                        let root = self.current_patch();
                        crate::region_ui::import_samples(self, root, paths, None);
                    }
                    None if !crate::file_types::recognized(&path) => {
                        // 확장자가 생략되었거나 목록 밖이어도 기존 샘플 디코더로 내용을 판별한다.
                        let root = self.current_patch();
                        crate::region_ui::import_samples(self, root, vec![path], None);
                    }
                    None => {
                        self.status = Status::Error(format!(
                            "뮤지션에서 가져올 수 없는 파일 · {}",
                            path.display()
                        ))
                    }
                }
            }
        }
    }
    pub(crate) fn library_open(&mut self, path: PathBuf) {
        self.request_song(SongRequest::Open(path));
    }
    fn request_song(&mut self, request: SongRequest) {
        if self.dirty {
            self.pending = Some(request);
        } else {
            self.start_song_request(request);
        }
    }
    fn start_song_request(&mut self, request: SongRequest) {
        match request {
            SongRequest::Open(path) => self.load(path),
            SongRequest::New => self.read_file(
                "새 곡을 준비하는 중".into(),
                || {
                    let project = Project::studio();
                    let history = crate::edit_history::History::new(&project);
                    (project, history)
                },
                |studio, (project, history)| {
                    studio.install_project(project, None, history);
                    studio.status = "새 곡을 만들었습니다.".into();
                },
            ),
        }
    }
    fn install_project(
        &mut self,
        p: Project,
        path: Option<PathBuf>,
        history: crate::edit_history::History,
    ) {
        self.ai = None;
        #[cfg(feature = "ace-lego")]
        self.ace.new_document();
        self.song_range = Default::default();
        self.stop();
        self.audio.detach_plugin();
        self.shortcuts.reset_project();
        self.pattern_grid.reset_song();
        self.live_grid.reset_song();
        self.console = Default::default();
        self.audio.meters = Default::default();
        self.effects_target = None;
        self.command_editor = None;
        self.ensemble_editor = None;
        self.export_dialog = None;
        self.record_conflict = None;
        self.sheet = Default::default();
        self.tr = Default::default();
        self.song_editor = Default::default();
        self.note_clipboard.clear();
        self.wave_focus = None;
        self.clear_formulas = true;
        self.timeline_index = None;
        self.arrange = Default::default();
        self.live = Default::default();
        self.live_pad = Default::default();
        self.vocal = Default::default();
        self.p = p;
        self.audio.sync_channels(&self.p);
        self.audio.sync_effects(&self.p);
        self.select_track(0);
        self.selected_note = 0;
        self.patch = self.p.tracks[0].patch;
        self.removal = None;
        self.bank_selection = None;
        for dock in &mut self.docks {
            for (_, v) in dock.iter_all_tabs_mut() {
                v.pinned = None;
                v.wave_editor = None;
            }
        }
        self.tr.beat = 0.;
        self.timeline_views = crate::timeline::Window::defaults();
        for (mode, flow) in [(1, self.live_direction), (2, self.record_direction)] {
            if flow.vertical() {
                self.timeline_views[mode].swap_axes();
            }
        }
        self.mode = if path.is_some() { 2 } else { 0 };
        self.clear_note_selection();
        self.history = history;
        self.new_recovery_session();
        // 새 곡은 첫 저장 때 경로를 묻는다. 가져온 곡과 복구본도 원본을 덮어쓰지 않는다.
        self.dirty = path
            .as_deref()
            .is_some_and(|p| recovery::is_copy(p) || !is_project_path(p));
        if self.dirty {
            self.history.saved = None;
        }
        self.path = if self.dirty { None } else { path.clone() };
        self.last_open = path;
    }
    fn save_with_banks(&mut self) {
        self.finish_edits();
        if !self.can_save_song_info() {
            return;
        }
        let Some(banks) = self
            .file_dialog
            .clone()
            .set_title("곡에 사용한 악기 모음 선택")
            .add_filter("AMI", &["ami"])
            .pick_files()
        else {
            return;
        };
        let Some(mut path) = self
            .file_dialog
            .clone()
            .add_filter("AMM", &["amm"])
            .set_file_name(format!("{}.amm", self.p.title))
            .save_file()
        else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension("amm");
        }
        self.save_project(path, Some(banks));
    }
    fn save_as(&mut self, choose: bool) {
        self.finish_edits();
        if !self.can_save_song_info() {
            return;
        }
        let path = if choose || self.path.is_none() {
            self.file_dialog
                .clone()
                .add_filter("Amigo Musician Module", &["amm"])
                .set_file_name(format!("{}.amm", self.p.title))
                .save_file()
        } else {
            self.path.clone()
        };
        if let Some(mut path) = path {
            if path.extension().is_none() {
                path.set_extension("amm");
            }
            self.save_project(path, None);
        }
    }
    fn save_project(&mut self, path: PathBuf, banks: Option<Vec<PathBuf>>) {
        let project = self.p.clone();
        self.read_file(
            "곡을 저장하는 중".into(),
            move || {
                let result = match &banks {
                    Some(paths) => amm_runtime::linked::save(&project, &path, paths),
                    None => project.save(&path),
                };
                result.map(|()| (path, banks))
            },
            |app, result| match result {
                Ok((path, banks)) => {
                    if let Some(banks) = banks {
                        app.p.linked_banks = banks;
                        app.history.mark_assets("외부 악기 모음 연결");
                    }
                    app.finish_edits();
                    app.history.mark_saved();
                    app.dirty = false;
                    app.status = Status::Message(format!("저장됨 · {}", path.display()));
                    app.path = Some(path);
                }
                Err(e) => app.status = Status::Error(format!("저장 실패 · {e}")),
            },
        );
    }
    fn input(&mut self, ui: &Ui) {
        if self.ai_reviewing() {
            // 비교 청취 중에는 외부 입력으로 녹음이나 추가 편집이 시작되지 않게 한다.
            while let Ok((_, e)) = self.rx.try_recv() {
                if matches!(
                    e,
                    Event::Up(..) | Event::Gone(..) | Event::Device(..) | Event::Surface(..)
                ) {
                    self.live(e);
                }
            }
            self.tick(Instant::now());
            return;
        }
        while let Ok((at, e)) = self.rx.try_recv() {
            self.tick(at);
            self.hardware_event(ui, e)
        }
        self.flush_midi_seek();
        self.tick(Instant::now());
        if ui.input(|i| i.pointer.any_pressed() || !i.focused) {
            self.selection_origin = None;
        }
        let allow_keys = self.poll_keys(ui);
        let events = ui.input(|i| i.events.clone());
        for event in events {
            match event {
                egui::Event::Key {
                    key,
                    physical_key,
                    pressed,
                    repeat: false,
                    modifiers,
                    ..
                } => {
                    if allow_keys
                        && self.merged_keys()
                        && (!pressed || !(modifiers.command || modifiers.alt))
                    {
                        self.keyboard_event(
                            "Keyboard".into(),
                            physical_key.unwrap_or(key),
                            pressed,
                        );
                    }
                }
                egui::Event::PointerButton {
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    ..
                } => self.live(Event::Gone("Surface".into())),
                egui::Event::WindowFocused(false) => {
                    self.pause_keys();
                    self.live(Event::Gone("Surface".into()));
                }
                _ => (),
            }
        }
    }
    pub fn launch_server(&mut self) {
        match Server::start(self.bus.clone()) {
            Ok(s) => self.server = Some(s),
            Err(e) => self.status = Status::Error(e.to_string()),
        }
    }
}
impl eframe::App for Studio {
    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        crate::acceleration::shutdown(gl);
    }
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        crate::live_pad::update(self);
        self.drum_flashes.expire(Instant::now());
        while let Some(args) = self.launcher.as_ref().and_then(|l| l.next(ctx)) {
            self.enqueue_files(args);
        }
        self.poll_file();
        if let Some(streams) = &mut self.audio.streams
            && let Some(error) = streams.error()
        {
            self.status = Status::Error(error);
            if streams.empty() {
                self.stop();
                self.audio.streams = None;
                self.audio.status = "오디오 출력 없음".into();
            }
        }
        if !self.audio.plugins.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
            if let Some((i, error)) = self
                .audio
                .plugins
                .iter()
                .enumerate()
                .find_map(|(i, s)| s.errors.try_recv().ok().map(|e| (i, e)))
            {
                self.audio.remove_plugin(i);
                self.audio.sync_effects(&self.p);
                self.status = Status::Error(error);
            }
        }
        self.process_launches();
    }
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        if std::mem::take(&mut self.clear_formulas) {
            crate::formula_input::clear(ui.ctx());
        }
        let _timer = crate::acceleration::FrameTimer::start(
            ui,
            match self.mode {
                0 => "instrument",
                1 => "perform",
                2 => "edit",
                _ => "other",
            },
        );
        if self
            .reference
            .as_mut()
            .is_some_and(|child| child.try_wait().ok().flatten().is_some())
        {
            self.reference = None
        }
        self.dropped = ui
            .input_mut(|i| std::mem::take(&mut i.raw.dropped_files))
            .into_iter()
            .map(|f| f.path().to_owned())
            .collect();
        #[cfg(target_os = "linux")]
        if let Some(result) = self.wayland_drop.as_mut().and_then(|d| d.poll()) {
            match result {
                Ok((paths, _)) => self.dropped.extend(paths),
                Err(e) => self.status = Status::Error(e.to_string()),
            }
        }
        let file_dialog_visible = self.loading.is_some();
        if file_dialog_visible && ui.input(|i| i.viewport().close_requested()) {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::CancelClose);
        } else if ui.input(|i| i.viewport().close_requested())
            && !self.allow_quit
            && (self.dirty || self.tr.record || self.mic.is_some() || self.recording.is_some())
        {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.confirm_quit = true;
        }
        if self.loading.is_some() || self.record_conflict.is_some() {
            self.pause_keys();
        }
        if let Some(load) = &self.loading {
            load.show(ui);
            // Consume releases and disconnects so audition notes cannot be left hanging.
            while let Ok((_, e)) = self.rx.try_recv() {
                if matches!(
                    e,
                    Event::Up(..) | Event::Gone(..) | Event::Device(..) | Event::Surface(..)
                ) {
                    self.live(e);
                }
            }
            let keys: Vec<_> = self
                .held
                .keys()
                .filter(|(source, _)| matches!(source.as_str(), "Keyboard" | "Surface"))
                .cloned()
                .collect();
            for (source, id) in keys {
                self.live(Event::Up(source, id));
            }
        } else if self.record_conflict.is_some() {
            ui.add_enabled_ui(false, |ui| self.workspace_ui(ui));
            self.record_conflict_dialog(ui);
        } else {
            self.input(ui);
            self.workspace_ui(ui);
            self.refresh_idle_tempo();
            self.about.show(ui.ctx(), "musician");
            self.show_output_dialog(ui.ctx());
            self.shortcut_dialog(ui.ctx());
            self.midi_dialog(ui.ctx());
            self.command_shortcuts_dialog(ui.ctx());
            self.zone_dialog(ui.ctx());
            self.forget_phone_dialog(ui.ctx());
            crate::composition::show(self, ui.ctx());
            self.show_effects(ui.ctx());
            self.show_export(ui.ctx());
            self.removal_dialog(ui);
            self.bank_dialog(ui);
            self.command_dialog(ui);
            self.ensemble_dialog(ui);
            if let Some(server) = &self.server
                && let Some(req) = server.pairing.first()
            {
                let mut choice = None;
                let dismiss = crate::dialogs::modal(ui.ctx(), "approve-phone", |ui| {
                    ui.heading(crate::i18n::tr("인스트루먼트 연결 요청"));
                    ui.label(format!("{} · {}", req.name, req.ip));
                    ui.label(crate::i18n::paragraph(
                        ui,
                        "폰에 표시된 번호와 일치하면 승인하세요.",
                    ));
                    ui.colored_label(
                        crate::ui_theme::Palette::of(ui).warning,
                        format!("확인 번호  {}", req.code),
                    );
                    ui.push_id(&req.id, |ui| {
                        ui.horizontal(|ui| {
                            if ui.button(crate::i18n::tr("거절")).clicked() {
                                choice = Some(false);
                            }
                            if ui.button(crate::i18n::tr("연결 승인")).clicked() {
                                choice = Some(true);
                            }
                        })
                    });
                });
                if let Some(allow) = choice.or(dismiss.then_some(false)) {
                    server.pairing.decide(&req.id, allow);
                }
            }
            if let Some(request) = &self.pending {
                let discard = match request {
                    SongRequest::New => "저장하지 않고 새 곡 만들기",
                    SongRequest::Open(_) => "저장하지 않고 열기",
                };
                if crate::dialogs::modal(ui.ctx(), "replace-project", |ui| {
                    ui.heading(crate::i18n::tr("현재 편집을 닫을까요?"));
                    ui.label(crate::i18n::paragraph(
                        ui,
                        "현재 곡에 저장되지 않은 변경이 있습니다.",
                    ));
                    if ui.button(crate::i18n::tr("편집 계속")).clicked() {
                        self.pending = None
                    }
                    if ui.button(discard).clicked()
                        && let Some(request) = self.pending.take()
                    {
                        self.start_song_request(request);
                    }
                }) {
                    self.pending = None;
                }
            }
        }
        self.browser.update(ui.ctx(), frame, false);
        if self.confirm_quit
            && crate::dialogs::modal(ui.ctx(), "confirm-quit", |ui| {
                ui.heading(crate::i18n::tr("종료하기"));
                ui.label(crate::i18n::paragraph(
                    ui,
                    "저장되지 않은 편집 또는 녹음이 있습니다.",
                ));
                if ui.button(crate::i18n::tr("계속 작업")).clicked() {
                    self.confirm_quit = false
                }
                if ui.button(crate::i18n::tr("저장하지 않고 종료")).clicked() {
                    self.allow_quit = true;
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close)
                }
            })
        {
            self.confirm_quit = false;
        }
        if !self.dropped.is_empty() {
            let paths = std::mem::take(&mut self.dropped);
            self.enqueue_files(paths.into_iter().map(PathBuf::into_os_string).collect());
            self.process_launches();
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            self.finish_edits();
            self.recovery_tick();
        }
        self.ai_update(ui);
        #[cfg(feature = "ace-lego")]
        self.ace_update(ui);
        if !file_dialog_visible && (self.loading.is_some() || self.audio.buffering()) {
            let percent = match &self.loading {
                Some(file) => file.progress.percent(),
                None => self.audio.buffer_percent(),
            };
            crate::busy::playback(ui, percent);
        }
        self.format_notice.show(ui.ctx());
        if let Some(err) = self.history.storage_warning() {
            self.status =
                Status::Error(format!("임시 기록을 쓰지 못해 메모리에 보관합니다 · {err}"));
        }
        ui.ctx().request_repaint_after(Duration::from_millis(
            if self.tr.playing || !self.held.is_empty() {
                8
            } else {
                22
            },
        ));
    }
}
impl Drop for Studio {
    fn drop(&mut self) {
        self.stop_reference();
    }
}

#[cfg(test)]
mod workspace_tests {
    use super::*;
    #[test]
    fn drum_feedback_survives_short_taps_and_is_scoped_to_the_assigned_row() {
        let mut flashes = DrumFlashes::default();
        let start = Instant::now();
        let hit = AuditionNote {
            track: 3,
            instrument: 3,
            key: 36,
            voice: 1,
            region: None,
        };
        flashes.hit(hit, start);
        flashes.hit(AuditionNote { key: 42, ..hit }, start);
        let keys = |flashes: &DrumFlashes, track, instrument| {
            let mut keys = Vec::new();
            flashes.extend_keys(Some(track), instrument, &mut keys);
            keys.sort_unstable();
            keys
        };
        flashes.expire(start + Duration::from_millis(50));
        assert_eq!(keys(&flashes, 3, 3), [36, 42]);
        assert!(keys(&flashes, 0, 3).is_empty());
        assert!(keys(&flashes, 3, 0).is_empty());

        // 같은 패드만 다시 두드리면 그 패드의 표시만 연장한다.
        flashes.hit(hit, start + Duration::from_millis(100));
        flashes.expire(start + Duration::from_millis(150));
        assert_eq!(keys(&flashes, 3, 3), [36]);
        let mut held = vec![36, 38];
        flashes.extend_keys(Some(3), 3, &mut held);
        assert_eq!(held, [36, 38]);
        flashes.expire(start + Duration::from_millis(250));
        assert!(keys(&flashes, 3, 3).is_empty());
    }

    #[test]
    fn metronome_is_opt_in_and_saved_per_workspace() {
        use layout::Panel;
        assert!(Panel::ALL.contains(&Panel::Metronome));
        for mode in 0..layout::ARRANGE_MODE {
            assert!(Panel::Metronome.available(mode));
        }
        let mut docks: Vec<_> = (0..WORKSPACE_COUNT).map(layout::defaults).collect();
        let has_panel =
            |dock: &DockState<View>| dock.find_tab_from(|v| v.kind == Panel::Metronome).is_some();
        assert!(!docks.iter().any(has_panel));
        docks[2].push_to_focused_leaf(View::new(Panel::Metronome));
        let mut bytes = Vec::new();
        Workspaces::write(&mut docks, &mut bytes).unwrap();
        let saved = serde_json::from_slice::<Workspaces>(&bytes)
            .unwrap()
            .into_docks()
            .unwrap();
        for (idx, dock) in saved.iter().enumerate() {
            assert_eq!(has_panel(dock), idx == 2);
        }
        assert!(!has_panel(&layout::defaults(2)));
    }

    #[test]
    fn layout_requires_all_modes_and_current_version() {
        let mut docks: Vec<_> = (0..WORKSPACE_COUNT).map(layout::defaults).collect();
        let mut bytes = Vec::new();
        Workspaces::write(&mut docks, &mut bytes).unwrap();
        let restore = || serde_json::from_slice::<Workspaces>(&bytes).unwrap();
        assert!(restore().into_docks().is_some());
        assert!(
            Workspaces {
                version: 7,
                ..restore()
            }
            .into_docks()
            .is_none()
        );
        for len in [WORKSPACE_COUNT - 1, 4] {
            let mut saved = restore();
            saved.docks.truncate(len);
            assert!(saved.into_docks().is_none());
        }
    }
}
