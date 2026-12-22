//! Local, opt-in generation stays separate from the MCP project editing session.
#[path = "ace/audition.rs"]
mod audition;
#[path = "ace/auto_ui.rs"]
mod auto_ui;
#[path = "ace/cleanup.rs"]
mod cleanup;
#[path = "ace/finish.rs"]
mod finish;
#[path = "ace/install.rs"]
mod install;
#[path = "ace/local.rs"]
mod local;
pub(crate) use local::Lego;
#[path = "ace/part.rs"]
mod part;
#[path = "ace/repeat.rs"]
mod repeat;
#[path = "ace/selection.rs"]
mod selection;
use selection::{Region, Selection};

use super::Studio;
use crate::{
    audio::Sound,
    busy::Task,
    project::{Family, Project},
};
use anyhow::Result;
use audition::{Alternation, Audition, Monitor, Target};
use eframe::egui::{self, Ui};
use local::{Album, Environment, MANUAL, Progress, Song};
use part::choice::{Manual, Model};
use std::{
    path::PathBuf,
    sync::mpsc::Receiver,
    time::{Duration, Instant},
};

#[derive(Default, PartialEq, Eq, Clone, Copy)]
enum Page {
    #[cfg(feature = "ace-flash")]
    #[default]
    Generate,
    #[cfg_attr(not(feature = "ace-flash"), default)]
    Part,
    Listen,
    Setup,
}

enum Outcome {
    #[cfg(feature = "ace-flash")]
    Cleaned(Vec<PathBuf>, usize, Result<()>),
    Installed(local::Lego),
    Prepared(Box<finish::Approval>),
    Detected(Box<Environment>),
    Ready(Album),
    Suggested(Selection),
    Mixed(Manual, crate::project::Sample, bool),
}

// 약관 수락은 현재 세션에만 유지한다. 다운로드 허가는 설치 요청 한 번에만 사용한다.
#[derive(Default)]
struct InstallConsent {
    terms: bool,
    download: bool,
}

impl InstallConsent {
    fn allowed(&self) -> bool {
        self.terms && self.download
    }

    fn install_button(&mut self, ui: &mut Ui, available: bool, label: &str) -> bool {
        let response = ui.add_enabled(
            available && self.allowed(),
            egui::Button::new(crate::i18n::tr(label)),
        );
        if response.clicked() {
            self.download = false;
            return true;
        }
        false
    }

    fn request(&mut self, ui: &mut Ui, label: &str) {
        if !self.terms {
            self.download = false;
        }
        ui.add_enabled_ui(self.terms, |ui| {
            ui.checkbox(&mut self.download, checkbox_text(ui, label));
        });
    }
}

#[derive(Default)]
pub(super) struct Panel {
    visible: bool,
    page: Page,
    env: Environment,
    checked: bool,
    #[cfg(feature = "ace-flash")]
    flash_consent: InstallConsent,
    lego_connected: bool,
    lego_root: Option<PathBuf>,
    lego_checked: bool,
    install_dir: Option<PathBuf>,
    install_device: Option<install::Device>,
    lego_consent: InstallConsent,
    install_progress: Option<Receiver<Progress>>,
    #[cfg(feature = "ace-flash")]
    probe: Option<Task<bool>>,
    #[cfg(feature = "ace-flash")]
    last_probe: Option<Instant>,
    approval: Option<Box<finish::Approval>>,
    outputs: cleanup::Outputs,
    task: Option<Task<Outcome>>,
    rx: Option<Receiver<Progress>>,
    message: String,
    error: String,
    song: Song,
    form: part::Form,
    document: u64,
    folder: Option<PathBuf>,
    album: Option<Album>,
    index: usize,
    selection: Selection,
    before_auto: Option<Selection>,
    auto_beats: u8,
    region_edit: bool,
    preparing: Option<Task<Audition>>,
    audition: Option<Audition>,
    monitor: Monitor,
    alternation: Option<Alternation>,
    audition_error: String,
    position: f32,
    repeat: repeat::Repeat,
    voice: Option<(Instant, u64)>,
}

fn checkbox_text<'a>(ui: &egui::Ui, key: &'a str) -> std::borrow::Cow<'a, str> {
    let spacing = ui.spacing();
    let width = ui.available_width() - spacing.interact_size.y - 2.0 * spacing.item_spacing.x;
    crate::i18n::wrapped(ui, key, width, egui::TextStyle::Button)
}

pub(super) fn home(ui: &mut Ui) {
    #[cfg(feature = "ace-flash")]
    ui.hyperlink_to("ACE Music", "https://acemusic.ai");
    #[cfg(not(feature = "ace-flash"))]
    ui.hyperlink_to(
        "ACE-Step 1.5 · Lego",
        "https://github.com/ACE-Music/ACE-Step-1.5",
    );
}

impl Panel {
    pub(super) fn menu(&mut self, ui: &mut Ui) {
        home(ui);
        self.discover_lego();
        #[cfg(feature = "ace-flash")]
        if self.env.running
            && ui
                .button(crate::i18n::tr("새 곡 생성 · AMM 비교…"))
                .clicked()
        {
            self.open(false);
            ui.close();
        }
        if self.connected() && ui.button(crate::i18n::tr("현재 곡에 채널 작곡…")).clicked()
        {
            self.open_part();
            ui.close();
        }
        if ui.button(crate::i18n::tr("설치 및 연결…")).clicked() {
            self.open(true);
            ui.close();
        }
        ui.separator();
    }

    fn connected(&self) -> bool {
        self.env.running || (self.lego_connected && self.env.lego.is_some())
    }

    // Opening the AI menu only checks files. Never launch a discovered interpreter here.
    fn discover_lego(&mut self) {
        if !self.lego_checked {
            self.lego_checked = true;
            self.env.lego = local::Lego::detect();
            self.lego_connected = self.env.lego.is_some();
            if self.lego_connected {
                self.select_lego();
            }
        }
    }

    fn use_lego(&mut self, lego: local::Lego) {
        self.error.clear();
        if let Err(e) = install::remember(&lego.root) {
            self.error = format!("이번 실행에만 연결됨 · 설치 경로 저장 실패 · {e:#}");
        }
        self.lego_root = Some(lego.root.clone());
        self.env.lego = Some(lego);
        self.lego_checked = true;
        self.lego_connected = true;
        self.select_lego();
    }

    fn refresh_connection(&mut self, _ctx: &egui::Context, _app: &Studio) {
        if !self.visible || self.task.is_some() {
            return;
        }
        if !self.checked {
            self.detect(None, None);
        } else {
            #[cfg(feature = "ace-flash")]
            self.probe_flash(_ctx, _app);
        }
    }

    #[cfg(feature = "ace-flash")]
    fn probe_flash(&mut self, ctx: &egui::Context, app: &Studio) {
        if self.env.cli.is_none() {
            return;
        }
        let interval = Duration::from_secs(5);
        if let Some(probe) = &self.probe {
            if let Some(status) = probe.poll() {
                self.probe = None;
                self.env.running = status.unwrap_or(false);
                if !self.connected() {
                    self.stop(app);
                    self.approval = None;
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(180));
                return;
            }
        }
        if self.last_probe.is_none_or(|t| t.elapsed() >= interval) {
            self.last_probe = Some(Instant::now());
            let env = self.env.clone();
            self.probe = Task::start("ace-status", move || env.connected()).ok();
            ctx.request_repaint_after(Duration::from_millis(180));
        } else {
            ctx.request_repaint_after(interval);
        }
    }

    fn open(&mut self, setup: bool) {
        self.visible = true;
        self.page = if setup {
            Page::Setup
        } else if self.album.is_some() {
            Page::Listen
        } else {
            Page::default()
        };
        if !self.checked && self.task.is_none() {
            self.detect(None, None);
        }
    }

    fn start(&mut self, step: &str, run: impl FnOnce() -> Result<Outcome> + Send + 'static) {
        #[cfg(feature = "ace-flash")]
        {
            self.probe = None;
        }
        self.message = step.to_owned();
        self.error.clear();
        match Task::start("ace-music", run) {
            Ok(task) => self.task = Some(task),
            Err(e) => self.error = e.to_string(),
        }
    }

    fn detect(&mut self, cli: Option<PathBuf>, bank: Option<PathBuf>) {
        self.checked = true;
        if self.env.cli != cli || self.page == Page::Setup {
            self.env.running = false;
        }
        self.start("설치 환경 확인 중", move || {
            Ok(Outcome::Detected(Box::new(Environment::detect(cli, bank)?)))
        });
    }

    fn poll(&mut self, ctx: &egui::Context, app: &mut Studio) {
        if let Some(job) = &self.preparing {
            if let Some(result) = job.poll() {
                self.preparing = None;
                match result {
                    Ok(audio) => self.audition = Some(audio),
                    Err(e) => self.audition_error = format!("독주 준비 실패 · {e:#}"),
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(140));
            }
        }
        let Some(task) = &self.task else { return };
        let result = task.poll();
        if let Some(rx) = &self.install_progress {
            for msg in rx.try_iter() {
                if let Progress::Step(s) = msg {
                    self.message = s;
                }
            }
        }
        if let Some(rx) = &self.rx {
            for event in rx.try_iter() {
                match event {
                    #[cfg(feature = "ace-flash")]
                    Progress::Library(id) => self.outputs.library(id),
                    #[cfg(feature = "ace-flash")]
                    Progress::Connected => self.env.running = true,
                    Progress::Step(s) => self.message = s,
                    Progress::Directory(path) => {
                        self.outputs.created(path.clone());
                        self.folder = Some(path);
                    }
                }
            }
        }
        let Some(result) = result else {
            ctx.request_repaint_after(Duration::from_millis(180));
            return;
        };
        self.task = None;
        self.install_progress = None;
        if self.rx.take().is_some() {
            if let Some(dir) = &self.folder {
                if let Err(e) = self.outputs.finish(dir) {
                    self.error = format!("임시 파일 확인 실패 · {e}");
                }
            } else {
                self.outputs.abandon();
            }
        }
        match result {
            #[cfg(feature = "ace-flash")]
            Ok(Outcome::Cleaned(left, count, library)) => {
                let mut errors = vec![];
                if let Some(path) = left.first() {
                    errors.push(format!(
                        "변경 또는 삭제 실패 {}개 · {}",
                        left.len(),
                        path.display()
                    ));
                }
                if let Err(e) = library {
                    errors.push(format!("Flash 라이브러리 삭제 실패 · {e:#}"));
                }
                app.status = if errors.is_empty() {
                    super::Status::Message(format!(
                        "현재 곡 반영 완료 · 임시 파일 {count}개와 생성 기록 정리 완료 · AMM 저장 필요"
                    ))
                } else {
                    self.error = errors.join(" / ");
                    super::Status::Error(format!(
                        "현재 곡 반영 완료 · AMM 저장 필요 · {}",
                        self.error
                    ))
                };
            }
            Ok(Outcome::Prepared(approval)) => {
                if !self.visible || !self.connected() {
                    return;
                }
                self.approval = Some(approval);
                self.page = Page::Listen;
            }
            Ok(Outcome::Installed(lego)) => {
                self.use_lego(lego);
                app.status = "Lego 설치와 연결을 마쳤습니다.".into();
            }
            Ok(Outcome::Detected(env)) => {
                let before = self.env.lego.as_ref().map(|l| l.root.clone());
                self.checked = true;
                #[cfg(feature = "ace-flash")]
                {
                    self.last_probe = Some(Instant::now());
                    if self.env.bank != env.bank || self.env.names != env.names {
                        self.song.assignments.clear();
                    }
                    if self.env.cli != env.cli {
                        self.flash_consent = InstallConsent::default();
                    }
                }
                self.env = *env;
                if let Some(root) = &self.lego_root {
                    self.env.lego = local::Lego::at(root.clone());
                }
                if !self.lego_checked || before != self.env.lego.as_ref().map(|l| l.root.clone()) {
                    self.lego_checked = true;
                    self.lego_connected = self.env.lego.is_some();
                    if self.lego_connected && !self.env.running {
                        self.select_lego();
                    }
                }
            }
            Ok(Outcome::Suggested(plan)) => {
                self.before_auto = Some(std::mem::take(&mut self.selection));
                self.preview_plan(plan, app);
            }
            Ok(Outcome::Ready(album)) => {
                self.approval = None;
                self.before_auto = None;
                self.folder = Some(album.dir.clone());
                self.position = album.cue;
                self.repeat = repeat::Repeat::full(album.common_length());
                self.region_edit = false;
                self.selection = album
                    .manual
                    .as_ref()
                    .map_or_else(|| album.automatic(), |m| m.selection.clone());
                self.auto_beats = self.selection.analysis.as_ref().map_or(8, |r| r.beats);
                self.index = if album.manual.is_some() {
                    MANUAL
                } else if !album.decisions.is_empty() {
                    1
                } else {
                    0
                };
                self.clear_audition();
                if !album.decisions.is_empty() {
                    match Audition::start(&album) {
                        Ok(job) => self.preparing = Some(job),
                        Err(e) => self.audition_error = e.to_string(),
                    }
                }
                self.album = Some(album);
                self.page = Page::Listen;
            }
            Ok(Outcome::Mixed(mix, sample, resume)) => {
                if let Some(album) = &mut self.album {
                    album.tracks.truncate(MANUAL);
                    album.tracks.push(sample);
                    if mix.selection != self.selection {
                        self.before_auto = None;
                    }
                    self.selection.clone_from(&mix.selection);
                    self.auto_beats = self.selection.analysis.as_ref().map_or(8, |r| r.beats);
                    self.region_edit = false;
                    if !album.saved.iter().any(|(dir, _)| *dir == mix.dir) {
                        if let Err(e) = self.outputs.mix(&album.dir, &mix.dir) {
                            self.error = format!("임시 조합 확인 실패 · {e}");
                        }
                        album.saved.push((mix.dir.clone(), mix.selection.clone()));
                    }
                    album.manual = Some(mix);
                    self.monitor = Monitor::Recording;
                    self.alternation = None;
                    self.index = MANUAL;
                    if resume && self.visible && self.page == Page::Listen {
                        self.play(app);
                    }
                }
            }
            Err(e) => self.error = format!("{} · {e:#}", crate::i18n::tr(&self.message)),
        }
    }

    #[cfg(feature = "ace-flash")]
    fn launch(&mut self, retry: bool) {
        let song = self.song.clone();
        let env = self.env.clone();
        if !retry {
            self.folder = None;
        }
        let folder = self.folder.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.start("생성 준비 중", move || {
            Ok(Outcome::Ready(song.make(&env, tx, folder)?))
        });
    }

    fn show_error(&self, ui: &mut Ui) {
        #[cfg(feature = "ace-flash")]
        {
            let detail = self.error.to_ascii_lowercase();
            if detail.contains("acemusic") || detail.contains("ace music") {
                ui.hyperlink_to(&self.error, "https://acemusic.ai");
                return;
            }
        }
        ui.colored_label(ui.visuals().error_fg_color, &self.error);
    }

    fn lego_install(&mut self, ui: &mut Ui, dialog: &rfd::FileDialog) {
        use install::Device;
        if install::wheel().is_err() {
            ui.label(crate::i18n::paragraph(
                ui,
                "이 플랫폼에서는 공식 설치 안내를 따라 설치한 뒤 Lego 폴더를 지정하세요.",
            ));
            return;
        }
        let selected = self.install_device.get_or_insert_with(Device::default);
        ui.label(crate::i18n::paragraph(
            ui,
            "전용 Python과 PyTorch, ACE-Step 코드, Base·VAE·Qwen 모델 약 6.3GB를 설치합니다.",
        ));
        ui.horizontal_wrapped(|ui| {
            ui.label(crate::i18n::tr("연산 장치"));
            egui::ComboBox::from_id_salt("lego-device")
                .selected_text(selected.label())
                .show_ui(ui, |ui| {
                    for device in [Device::Nvidia, Device::Amd, Device::Apple, Device::Cpu] {
                        if device.supported()
                            && ui
                                .selectable_value(selected, device, device.label())
                                .changed()
                        {
                            self.lego_consent.download = false;
                        }
                    }
                });
            ui.weak(crate::i18n::paragraph(
                ui,
                match *selected {
                    Device::Cpu => "CPU 작곡은 오래 걸릴 수 있습니다.",
                    Device::Nvidia => "CUDA 호환 그래픽 드라이버가 필요합니다.",
                    Device::Amd => "ROCm 7.1 호환 GPU와 장치 권한이 필요합니다.",
                    Device::Apple => "MPS를 지원하는 macOS가 필요합니다.",
                },
            ));
        });
        ui.label(crate::i18n::paragraph(
            ui,
            match *selected {
                Device::Amd | Device::Nvidia => {
                    "설치 중 임시 파일을 포함해 여유 공간 35GB 이상을 권장합니다."
                }
                _ => "설치 중 임시 파일을 포함해 여유 공간 15GB 이상을 권장합니다.",
            },
        ));
        let root = self.install_dir.get_or_insert_with(install::default_root);
        ui.horizontal_wrapped(|ui| {
            if ui.button(crate::i18n::tr("설치 위치 변경…")).clicked()
                && let Some(parent) = dialog.clone().pick_folder()
            {
                *root = parent.join("ace-step-1.5");
                self.lego_consent.download = false;
            }
            ui.label(root.display().to_string());
        });
        ui.horizontal_wrapped(|ui| {
            ui.hyperlink_to(
                "ACE-Step 1.5 · LICENSE",
                "https://github.com/ACE-Music/ACE-Step-1.5/blob/main/LICENSE",
            );
            ui.hyperlink_to("Base", "https://huggingface.co/ACE-Music/acestep-v15-base");
            ui.hyperlink_to("VAE · Qwen", "https://huggingface.co/ACE-Music/Ace-Step1.5");
        });
        ui.checkbox(
            &mut self.lego_consent.terms,
            checkbox_text(ui, "Lego 코드와 모델의 이용 조건에 동의합니다."),
        );
        self.lego_consent.request(
            ui,
            "공식 배포처에서 실행 환경과 모델을 내려받아 설치하는 데 동의합니다.",
        );
        let label = if install::complete(root) {
            "Lego 설치 및 자동 연결"
        } else {
            "Lego 설치 이어서 진행"
        };
        if self.lego_consent.install_button(ui, true, label) {
            let root = root.clone();
            let device = *selected;
            let (tx, rx) = std::sync::mpsc::channel();
            self.install_progress = Some(rx);
            self.start("Lego 설치 준비 중", move || {
                Ok(Outcome::Installed(install::install(root, device, tx)?))
            });
        }
    }

    fn setup(&mut self, ui: &mut Ui, dialog: &rfd::FileDialog) {
        #[cfg(feature = "ace-flash")]
        ui.strong("ACE-Step 1.5 Base · Lego");
        #[cfg(not(feature = "ace-flash"))]
        ui.strong(crate::i18n::tr("ACE-Step 1.5 Base 설치 상태"));
        if let Some(lego) = &self.env.lego {
            ui.label(format!(
                "{} · {}",
                crate::i18n::tr("설치 위치"),
                lego.root.display()
            ));
            if ui
                .checkbox(&mut self.lego_connected, crate::i18n::tr("로컬 Lego 연결"))
                .changed()
                && self.lego_connected
            {
                self.select_lego();
            }
        } else {
            ui.label(crate::i18n::paragraph(
                ui,
                "설치된 Lego를 찾지 못했습니다. 새로 설치하거나 기존 폴더를 지정하세요.",
            ));
        }
        ui.horizontal_wrapped(|ui| {
            ui.hyperlink_to(
                crate::i18n::tr("공식 설치 안내"),
                "https://github.com/ACE-Music/ACE-Step-1.5",
            );
            ui.hyperlink_to(
                crate::i18n::tr("Base 모델"),
                "https://huggingface.co/ACE-Music/acestep-v15-base",
            );
            if ui.button(crate::i18n::tr("다시 찾기")).clicked() {
                self.lego_checked = false;
                self.detect(None, self.env.bank.clone());
            }
            if ui.button(crate::i18n::tr("Lego 폴더 지정…")).clicked()
                && let Some(root) = dialog.clone().pick_folder()
            {
                if let Some(lego) = local::Lego::at(root) {
                    self.use_lego(lego);
                } else {
                    self.error =
                        "선택한 폴더에서 ACE-Step 코드, Python 환경과 모델 파일을 확인하세요."
                            .into();
                }
            }
        });
        if self.env.lego.is_none() {
            self.lego_install(ui, dialog);
        } else {
            ui.collapsing(crate::i18n::tr("별도 환경에 Lego 설치"), |ui| {
                self.lego_install(ui, dialog)
            });
        }
        #[cfg(feature = "ace-flash")]
        self.setup_flash(ui, dialog);
    }

    #[cfg(feature = "ace-flash")]
    fn setup_flash(&mut self, ui: &mut Ui, dialog: &rfd::FileDialog) {
        ui.separator();
        ui.strong("Flash");
        ui.label(format!(
            "{} · {}  /  {}",
            std::env::consts::OS,
            std::env::consts::ARCH,
            self.env.hardware
        ));
        ui.label(crate::i18n::paragraph(
            ui,
            match (std::env::consts::OS, std::env::consts::ARCH) {
                ("macos", "aarch64") => "Apple Silicon용 CLI와 권장 런타임을 사용하세요.",
                ("windows", _) => {
                    "Windows용 CLI와 GPU 드라이버를 설치하고 AMD는 공식 지원 범위를 확인하세요."
                }
                ("linux", _) => "NVIDIA는 CUDA, AMD는 ROCm 드라이버와 장치 접근 권한을 확인하세요.",
                _ => "설치 전 공식 문서에서 이 플랫폼의 지원 여부를 확인하세요.",
            },
        ));
        ui.horizontal_wrapped(|ui| {
            ui.hyperlink_to(
                crate::i18n::tr("공식 CLI 받기"),
                "https://github.com/ACE-Music/ACE-Music-V1-Flash/releases",
            );
            ui.hyperlink_to(
                crate::i18n::tr("플랫폼별 설치 안내"),
                "https://github.com/ACE-Music/ACE-Music-V1-Flash/blob/v0.3.0/docs/INSTALL.md",
            );
            ui.hyperlink_to(
                crate::i18n::tr("모델 이용 조건"),
                "https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE",
            );
        });
        ui.checkbox(
            &mut self.flash_consent.terms,
            checkbox_text(
                ui,
                "Flash 이용약관과 제5조 제한 사항 및 부록 A 허용 사용 정책에 동의합니다",
            ),
        );
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if ui.button(crate::i18n::tr("실행 파일 지정…")).clicked()
                && let Some(path) = dialog.clone().pick_file()
            {
                self.detect(Some(path), self.env.bank.clone());
            }
        });
        if let Some(cli) = &self.env.cli {
            ui.horizontal_wrapped(|ui| {
                let label = format!("{} · {}", self.env.version, cli.display());
                ui.hyperlink_to(label, "https://acemusic.ai");
            });
            if let Some(path) = &self.env.radeon {
                ui.hyperlink_to(
                    format!(
                        "{} · {}",
                        crate::i18n::tr("Radeon 시작 도구"),
                        path.display()
                    ),
                    "https://acemusic.ai",
                );
            }
            if !self.env.supported {
                ui.label(crate::i18n::paragraph(
                    ui,
                    "자동 설치를 지원하지 않는 환경입니다. 공식 안내를 확인하세요.",
                ));
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(crate::i18n::tr(if self.env.running {
                    "로컬 서비스 연결됨"
                } else {
                    "로컬 서비스 대기 중"
                }));
                if ui
                    .add_enabled(
                        self.flash_consent.terms && !self.env.running,
                        egui::Button::new(crate::i18n::tr("서비스 시작 / 연결")),
                    )
                    .clicked()
                {
                    let env = self.env.clone();
                    self.start("모델 시작 중", move || {
                        env.connect()?;
                        Ok(Outcome::Detected(Box::new(Environment::detect(
                            env.cli, env.bank,
                        )?)))
                    });
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        self.flash_consent.terms,
                        egui::Button::new(crate::i18n::tr("모델 파일 확인 (온라인)")),
                    )
                    .clicked()
                {
                    let mut env = self.env.clone();
                    self.start("모델 저장소와 대조 중", move || {
                        env.inspect_models()?;
                        Ok(Outcome::Detected(Box::new(env)))
                    });
                }
                ui.label(&self.env.model_info);
            });
            self.flash_consent.request(
                ui,
                "모델 이용 조건을 확인했으며 런타임과 모델 다운로드에 동의합니다",
            );
            if self.flash_consent.install_button(
                ui,
                self.env.supported && !self.env.running,
                "이 기기에 Flash 설치",
            ) {
                let env = self.env.clone();
                self.start("공식 CLI로 Flash 설치 중", move || {
                    env.setup()?;
                    let mut ready = Environment::detect(env.cli, env.bank)?;
                    ready.model_info = "Flash 설치 완료".into();
                    Ok(Outcome::Detected(Box::new(ready)))
                });
            }
        } else {
            ui.label(crate::i18n::paragraph(
                ui,
                "공식 CLI를 설치한 뒤 다시 찾거나 실행 파일을 지정하세요.",
            ));
        }
        ui.separator();
        if self.env.missing.is_empty() {
            ui.label(crate::i18n::paragraph(
                ui,
                "편곡 도구 준비됨 · Python, NumPy, FFmpeg, abc2midi",
            ));
        } else {
            ui.label(format!(
                "{} · {}",
                crate::i18n::tr("편곡에 필요"),
                self.env.missing.join(", ")
            ));
        }
    }

    #[cfg(feature = "ace-flash")]
    fn instruments(&mut self, ui: &mut Ui, dialog: &rfd::FileDialog) {
        ui.horizontal_wrapped(|ui| {
            if ui.button(crate::i18n::tr("AMI 선택…")).clicked()
                && let Some(path) = dialog
                    .clone()
                    .add_filter("아미고 악기", &["ami"])
                    .pick_file()
            {
                self.detect(self.env.cli.clone(), Some(path));
            }
            if let Some(path) = &self.env.bank {
                ui.label(format!(
                    "{} · {}개",
                    path.file_name().unwrap_or_default().to_string_lossy(),
                    self.env.names.len()
                ))
                .on_hover_text(path.display().to_string());
            } else {
                ui.label(crate::i18n::paragraph(
                    ui,
                    "5단계 비교에 사용할 악기 모음을 선택하세요.",
                ));
            }
        });
        let Some(bank) = &self.env.bank else { return };
        let filename = bank.file_name().unwrap_or_default().to_string_lossy();
        let heading = format!("파트별 AMI 지정 · {}개 고정", self.song.assignments.len());
        egui::CollapsingHeader::new(heading).id_salt("ace-pins").show(ui, |ui| {
            ui.label(crate::i18n::paragraph(ui, "지정한 이름을 프롬프트에 추가하고 AMI 전용 편곡에 고정합니다. 5단계에서는 원곡 샘플과 다시 비교합니다."));
            let roles=if self.song.quartet {local::JAZZ}else{local::FOLK};
            egui::Grid::new("ace-parts").show(ui, |ui| {
                for (role,label) in roles.into_iter().zip(["선율","보조 선율","반주","베이스","리듬"]) {
                    ui.label(label);
                    let mut choice=self.song.assignments.get(role).map(|v|v.1);
                    egui::ComboBox::from_id_salt(role).width(220.).truncate()
                        .selected_text(choice.map_or("자동 선택",|i|self.env.names[i].as_str()))
                        .show_ui(ui,|ui|{
                            ui.selectable_value(&mut choice,None,crate::i18n::tr("자동 선택"));
                            for (i,name) in self.env.names.iter().enumerate() {
                                ui.selectable_value(&mut choice,Some(i),name);
                            }
                        });
                    if let Some(i)=choice {
                        self.song.assignments.insert(role.into(),(filename.to_string(),i,self.env.names[i].clone()));
                    } else {self.song.assignments.remove(role);}
                    ui.end_row();
                }
            });
        });
    }

    #[cfg(feature = "ace-flash")]
    fn generate(&mut self, ui: &mut Ui, dialog: &rfd::FileDialog) {
        ui.label(crate::i18n::paragraph(
            ui,
            "확정하면 현재 곡의 제목을 유지하고 끝에 새 채널로 이어붙입니다.",
        ));
        ui.add(egui::TextEdit::multiline(&mut self.song.prompt).desired_rows(3).desired_width(f32::INFINITY)
            .hint_text(crate::i18n::tr("분위기, 악기, 빠르기 등을 입력하세요. 예) 숲길을 걷는 경쾌한 플루트 선율, 96 BPM")));
        ui.horizontal_wrapped(|ui| {
            let old = self.song.quartet;
            ui.selectable_value(
                &mut self.song.quartet,
                false,
                crate::i18n::tr("목관과 어쿠스틱 기타"),
            );
            ui.selectable_value(
                &mut self.song.quartet,
                true,
                crate::i18n::tr("피아노 재즈 4중주"),
            );
            if old != self.song.quartet {
                self.song.assignments.clear();
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(crate::i18n::tr("4/4 기악곡 요청"));
            ui.add(
                egui::DragValue::new(&mut self.song.duration)
                    .range(30..=180)
                    .suffix(crate::i18n::tr("초")),
            );
            ui.label(crate::i18n::tr("시드"));
            ui.add(egui::DragValue::new(&mut self.song.seed));
        });
        ui.separator();
        self.instruments(ui, dialog);
        ui.horizontal_wrapped(|ui| {
            if ui.button(crate::i18n::tr("작업 폴더…")).clicked()
                && let Some(path) = dialog.clone().pick_folder()
            {
                self.song.output = path;
            }
            ui.label(self.song.output.display().to_string());
        });
        ui.separator();
        let ready = self.flash_consent.terms
            && self.env.running
            && self.env.missing.is_empty()
            && !self.env.names.is_empty();
        if !ready {
            ui.label(crate::i18n::paragraph(
                ui,
                "설치 및 연결에서 Flash 약관 동의와 연결 상태를 확인하고 AMI를 선택하세요.",
            ));
        }
        ui.label(crate::i18n::paragraph(
            ui,
            "원곡과 편곡본은 임시 파일입니다. 최종 확정 후 삭제됩니다.",
        ));
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    ready && !self.song.prompt.trim().is_empty(),
                    egui::Button::new(crate::i18n::tr("곡 생성 및 자동 편곡")),
                )
                .clicked()
            {
                self.launch(false);
            }
            if self.folder.as_ref().is_some_and(|dir| {
                dir.join("original.abc").is_file() && !dir.join("stage5").exists()
            }) && ui
                .add_enabled(
                    ready,
                    egui::Button::new(crate::i18n::tr("이전 원곡 편곡 재시도")),
                )
                .clicked()
            {
                self.launch(true);
            }
        });
    }

    fn clear_audition(&mut self) {
        self.preparing = None;
        self.audition = None;
        self.monitor = Monitor::Recording;
        self.alternation = None;
        self.audition_error.clear();
    }

    fn stop(&mut self, app: &Studio) {
        if let Some((_, id)) = self.voice.take() {
            let _ = app.audio.tx.send(Sound::Off(id));
        }
    }

    fn play(&mut self, app: &mut Studio) {
        self.stop(app);
        let Some(album) = &self.album else { return };
        let layers = match (&self.audition, self.monitor) {
            (Some(bank), monitor) if monitor != Monitor::Recording => {
                match bank.layers(monitor, &self.selection, self.alternation.as_mut()) {
                    Ok(layers) => layers,
                    Err(e) => {
                        self.error = e.to_string();
                        self.alternation = None;
                        return;
                    }
                }
            }
            _ => vec![audition::Layer::plain(&album.tracks[self.index])],
        };
        if !app.audio.output_available() || !app.idle() {
            self.error = "편집기 재생을 멈추고 오디오 출력 장치를 확인하세요.".into();
            return;
        }
        let mut p = Project::empty();
        let id = app.next_preview_id();
        if self.position >= layers[0].sample.frames() as f32 / layers[0].sample.rate as f32 {
            self.position = 0.;
        }
        self.position = self.repeat.position(self.position);
        // A single Section starts all layers together. A single Off releases
        // the whole comparison without interrupting the musician's keyboard.
        let batch = layers
            .into_iter()
            .map(|layer| {
                let sample = layer.sample;
                let patch = p.add_sample("ACE", sample.clone(), 60, Family::Keys);
                let note = self
                    .repeat
                    .preview(&p.patches[patch], sample, patch, id, self.position);
                match layer.next {
                    None if !layer.cues.is_empty() => Sound::Sequence(Box::new(note), layer.cues),
                    Some(pcm) => Sound::Alternate(Box::new(note), pcm),
                    None => Sound::On(Box::new(note)),
                }
            })
            .collect();
        if app.audio.tx.send(Sound::Section(batch)).is_ok() {
            self.voice = Some((Instant::now(), id));
            self.error.clear();
        }
    }

    // Preview picks independently of the saved take.
    fn mix_controls(&mut self, ui: &mut Ui, app: &mut Studio) -> bool {
        let Some(album) = &self.album else {
            return false;
        };
        if album.decisions.is_empty() {
            return false;
        }
        ui.separator();
        let ready = self.audition.is_some();
        let mut listen = None;
        let mut toggle = None;
        let target = self.alternation.as_ref().map(|a| a.target);
        ui.horizontal_wrapped(|ui| {
            ui.strong(crate::i18n::tr("파트별 직접 선택"));
            if ready {
                if ui
                    .add(
                        egui::Button::new(crate::i18n::tr("선택 합주"))
                            .selected(self.monitor == Monitor::Ensemble),
                    )
                    .clicked()
                {
                    listen = Some(Monitor::Ensemble);
                }
                if ui
                    .add(
                        egui::Button::new(crate::i18n::tr("전체 교대"))
                            .selected(target == Some(Target::All)),
                    )
                    .on_hover_text(crate::i18n::tr(
                        "모든 파트를 함께 Flash와 Lego로 번갈아 듣습니다.",
                    ))
                    .clicked()
                {
                    toggle = Some(Target::All);
                    listen = Some(Monitor::Ensemble);
                }
                ui.weak(if self.repeat.enabled && self.region_edit {
                    "모델 선택은 이 구간에만 적용"
                } else if self.selection.analysis.is_some() {
                    "모델 선택 시 현재 평가 구간만 변경"
                } else if target.is_some() {
                    "모델을 선택하면 교대 종료"
                } else {
                    "반복마다 Flash ↔ Lego"
                });
            } else if let Some(job) = &self.preparing {
                ui.spinner();
                ui.weak(format!(
                    "독주와 합주 준비 중 · {}%",
                    job.progress.percent().unwrap_or(0)
                ));
            }
        });
        if !self.audition_error.is_empty() {
            ui.colored_label(ui.visuals().error_fg_color, &self.audition_error);
        }
        let region_edit = self.region_edit && self.repeat.enabled;
        let part_monitor = |i| {
            if matches!(self.monitor, Monitor::Solo(_)) {
                Monitor::Solo(i)
            } else {
                Monitor::Ensemble
            }
        };
        let mut remove = None;
        // Auto mode follows the cursor until the user pins a custom range.
        let bounds = if region_edit {
            Some((self.repeat.start, self.repeat.end))
        } else {
            self.selection.analysis.as_ref().map(|r| {
                let w = &r.windows[r.index_at(self.position)];
                (w.start, w.end)
            })
        };
        for (i, d) in album.decisions.iter().enumerate() {
            let pick = match bounds {
                Some((start, end)) => self.selection.in_range(i, start, end),
                None => Some(self.selection.picks[i]),
            };
            ui.push_id(i, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let solo = self.monitor == Monitor::Solo(i);
                    if ui
                        .add_enabled(
                            ready,
                            egui::Button::new(crate::i18n::tr("독주")).selected(solo),
                        )
                        .on_hover_text(format!("{}만 듣기", d.name))
                        .clicked()
                    {
                        listen = Some(if solo {
                            Monitor::Ensemble
                        } else {
                            Monitor::Solo(i)
                        });
                    }
                    ui.label(format!("{} · {}", i + 1, d.name));
                    let local = self.selection.analysis.as_ref().and_then(|report| {
                        let (start, end) = bounds?;
                        let w = &report.windows[report.index_at(start)];
                        (w.start <= start && end <= w.end).then_some(w.parts[i])
                    });
                    let scores =
                        local.map_or([d.flash.total as f32, d.lego.total as f32], |g| g.scores);
                    for (model, score) in [(Model::Flash, scores[0]), (Model::Lego, scores[1])] {
                        let marker = if local.map_or(d.selected, |g| g.selected) == model {
                            " · 자동"
                        } else {
                            ""
                        };
                        if ui
                            .add_enabled(
                                self.preparing.is_none(),
                                egui::Button::selectable(
                                    pick == Some(model),
                                    if self.selection.analysis.is_some()
                                        && region_edit
                                        && local.is_none()
                                    {
                                        format!("{model:?}")
                                    } else {
                                        format!("{model:?} {score:.1}{marker}")
                                    },
                                ),
                            )
                            .clicked()
                        {
                            if let Some((start, end)) = bounds {
                                self.selection.assign(Region {
                                    part: i,
                                    start,
                                    end,
                                    model,
                                });
                                if !region_edit {
                                    self.region_edit = true;
                                    self.repeat = repeat::Repeat {
                                        enabled: true,
                                        start,
                                        end,
                                    };
                                    self.position = start;
                                }
                            } else {
                                self.selection.picks[i] = model;
                            }
                            self.alternation = None;
                            if !ready {
                                continue;
                            }
                            listen = Some(part_monitor(i));
                        }
                    }
                    let alternate = egui::Button::new(crate::i18n::tr("교대"))
                        .selected(target == Some(Target::Part(i)));
                    if ui
                        .add_enabled(ready, alternate)
                        .on_hover_text(crate::i18n::tr(
                            "이 파트만 교대하고 다른 파트는 선택을 유지합니다.",
                        ))
                        .clicked()
                    {
                        toggle = Some(Target::Part(i));
                        listen = Some(part_monitor(i));
                    }
                });
                if self.selection.regions.iter().any(|r| r.part == i) {
                    ui.horizontal_wrapped(|ui| {
                        ui.weak(format!("기본 {:?}", self.selection.picks[i]));
                        for (j, r) in self
                            .selection
                            .regions
                            .iter()
                            .enumerate()
                            .filter(|(_, r)| r.part == i)
                        {
                            let label = format!("{:.2}–{:.2}초 {:?}", r.start, r.end, r.model);
                            let width = ui
                                .painter()
                                .layout_no_wrap(
                                    label.clone(),
                                    egui::TextStyle::Button.resolve(ui.style()),
                                    ui.visuals().text_color(),
                                )
                                .size()
                                .x
                                + 4. * ui.spacing().button_padding.x
                                + ui.spacing().interact_size.y
                                + 2.;
                            // Measure the pair before placing it so the remove button
                            // and its time range always wrap together.
                            ui.allocate_ui_with_layout(
                                egui::vec2(width, ui.spacing().interact_size.y),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 2.;
                                    let active = region_edit
                                        && self.repeat.start == r.start
                                        && self.repeat.end == r.end;
                                    if ui
                                        .add_enabled(
                                            ready,
                                            egui::Button::new(label).selected(active),
                                        )
                                        .on_hover_text(crate::i18n::tr("이 구간을 반복하며 편집"))
                                        .clicked()
                                    {
                                        self.repeat = repeat::Repeat {
                                            enabled: true,
                                            start: r.start,
                                            end: r.end,
                                        };
                                        self.region_edit = true;
                                        self.position = r.start;
                                        self.alternation = None;
                                        listen = Some(part_monitor(i));
                                    }
                                    if ui
                                        .add_enabled(ready, egui::Button::new("×").small())
                                        .on_hover_text(crate::i18n::tr("이 구간을 기본값으로 복원"))
                                        .clicked()
                                    {
                                        remove = Some(j);
                                    }
                                },
                            );
                        }
                    });
                }
            });
        }
        if let Some(j) = remove {
            self.selection.regions.remove(j);
            if let Some(r) = &mut self.selection.analysis {
                r.edited = true;
            }
            self.alternation = None;
            listen = Some(if self.monitor == Monitor::Recording {
                Monitor::Ensemble
            } else {
                self.monitor
            });
        }
        let rendered = album
            .manual
            .as_ref()
            .is_some_and(|m| m.selection == self.selection);
        if !self.selection.regions.is_empty() {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        ready || rendered,
                        egui::Button::new(crate::i18n::tr("처음부터 합주 듣기")),
                    )
                    .clicked()
                {
                    self.repeat.enabled = false;
                    self.region_edit = false;
                    self.alternation = None;
                    self.position = 0.;
                    listen = Some(if rendered {
                        Monitor::Recording
                    } else {
                        Monitor::Ensemble
                    });
                }
                ui.weak(crate::i18n::paragraph(
                    ui,
                    "구간을 누르면 반복 · ×로 지정 해제",
                ));
            });
        }
        if let Some(monitor) = listen {
            if let Some(request) = toggle {
                if target == Some(request) {
                    self.alternation = None;
                } else {
                    self.repeat.enabled = true;
                    self.position = self.repeat.start;
                    self.alternation = Some(Alternation::new(request));
                }
            } else if let Monitor::Solo(i) = monitor
                && let Some(a) = &mut self.alternation
            {
                a.target = Target::Part(i);
            }
            self.monitor = monitor;
            self.index = if rendered { MANUAL } else { 1 };
            self.play(app);
            return true;
        }
        let mut recall = None;
        if !album.saved.is_empty() && matches!(album.comparison, local::Comparison::Part(None)) {
            ui.horizontal_wrapped(|ui| {
                ui.label(crate::i18n::tr("저장한 조합"));
                let names: Vec<_> = album
                    .saved
                    .iter()
                    .map(|(_, plan)| plan.saved_label())
                    .collect();
                let mut counts = std::collections::HashMap::new();
                for name in &names {
                    *counts.entry(name).or_insert(0) += 1;
                }
                for ((dir, _), name) in album.saved.iter().zip(&names) {
                    let name = if counts[name] > 1 {
                        format!(
                            "{name} · {}",
                            dir.file_name().unwrap_or_default().to_string_lossy()
                        )
                    } else {
                        name.clone()
                    };
                    let selected = album.manual.as_ref().is_some_and(|m| m.dir == *dir) && rendered;
                    if ui
                        .push_id(dir, |ui| {
                            ui.add(
                                egui::Button::new(name)
                                    .selected(selected)
                                    .wrap_mode(egui::TextWrapMode::Extend),
                            )
                            .on_hover_text(dir.display().to_string())
                        })
                        .inner
                        .clicked()
                    {
                        recall = Some(dir.clone());
                    }
                }
            });
        }
        if let Some(path) = recall {
            let count = album.decisions.len();
            let resume = self.voice.is_some();
            self.stop(app);
            self.start("저장한 조합 읽는 중", move || {
                let (mix, audio) = Manual::read(path, count)?;
                Ok(Outcome::Mixed(mix, audio, resume))
            });
            return true;
        }
        let automatic = self.selection.regions.is_empty()
            && self
                .selection
                .picks
                .iter()
                .copied()
                .eq(album.decisions.iter().map(|d| d.selected));
        let mut reset = false;
        let mut make = false;
        ui.horizontal_wrapped(|ui| {
            reset = ui
                .button(crate::i18n::tr("파트 자동 선택으로 복원"))
                .clicked();
            make = ui
                .add_enabled(
                    !automatic,
                    egui::Button::new(if rendered {
                        self.selection.listen_label()
                    } else {
                        "조합 생성·저장"
                    }),
                )
                .clicked();
            if !automatic && !rendered {
                ui.weak(crate::i18n::paragraph(
                    ui,
                    "비교용 임시 조합은 확정 후 삭제됩니다.",
                ));
            }
        });
        if reset || (make && rendered) {
            self.monitor = Monitor::Recording;
            self.alternation = None;
            self.index = if reset { 1 } else { MANUAL };
            if reset {
                self.selection = album.automatic();
            }
            if self.voice.is_some() || make {
                self.play(app);
            }
            return true;
        }
        if make {
            self.save_mix(app);
            return true;
        }
        false
    }

    fn save_mix(&mut self, app: &Studio) {
        let Some(album) = &self.album else { return };
        let dir = album.dir.clone();
        let draft = match &album.comparison {
            local::Comparison::Part(d) => d.clone(),
            _ => None,
        };
        let selection = self.selection.clone();
        let resume = self.voice.is_some();
        self.stop(app);
        self.start(
            "선택한 파트로 AMM과 비교 음원 만드는 중",
            move || {
                let (mix, sample) = Manual::make(dir, selection, draft)?;
                Ok(Outcome::Mixed(mix, sample, resume))
            },
        );
    }

    fn listen(&mut self, ui: &mut Ui, app: &mut Studio) {
        let (recent, browse) = ui
            .horizontal_wrapped(|ui| {
                let recent = ui
                    .button("최근 비교 결과 열기")
                    .on_hover_text(self.song.output.display().to_string())
                    .clicked();
                let browse = ui.button(crate::i18n::tr("기존 비교 폴더 열기…")).clicked();
                (recent, browse)
            })
            .inner;
        if recent {
            self.stop(app);
            let root = self.song.output.clone();
            self.start("최근 결과 읽는 중", move || {
                Ok(Outcome::Ready(Album::latest(&root)?))
            });
            return;
        }
        if browse && let Some(dir) = app.file_dialog.clone().pick_folder() {
            self.stop(app);
            self.start("비교 파일 읽는 중", move || {
                Ok(Outcome::Ready(Album::read(dir)?))
            });
            return;
        }
        let Some(album) = &self.album else {
            ui.label(crate::i18n::paragraph(
                ui,
                "새 곡을 생성하거나 이전 결과 폴더를 선택하세요.",
            ));
            return;
        };
        // The audition renders every part on the automatic mix's timeline.
        let sample = &album.tracks[if self.monitor == Monitor::Recording {
            self.index
        } else {
            1
        }];

        if let Some((since, id)) = self.voice {
            ui.ctx().request_repaint_after(Duration::from_millis(40));
            if let Ok(cursors) = app.audio.cursors.try_lock() {
                if let Some(cursor) = cursors.iter().find(|c| c.voice == id) {
                    self.position = cursor.frame as f32 / sample.rate as f32;
                    if let Some(a) = &mut self.alternation {
                        a.follow(cursor.sample_identity);
                    }
                } else if since.elapsed() > Duration::from_millis(350) {
                    self.voice = None;
                    self.position = 0.;
                }
            }
        }
        let is_part = matches!(album.comparison, local::Comparison::Part(_));
        let solo = if album.mode == part::Mode::Add {
            "새 채널만"
        } else {
            "새 음표만"
        };
        let part_labels = ["기존 곡", album.mode.label(), solo, "Lego 원음"];
        let labels: &[&str] = if !album.decisions.is_empty() {
            &[
                "기존 곡",
                "자동 선택",
                "자동 · 새 음표",
                "Flash",
                "Lego",
                album
                    .manual
                    .as_ref()
                    .map_or("직접 조합", |m| m.selection.tab()),
            ][..album.tracks.len()]
        } else if is_part {
            &part_labels[..album.tracks.len()]
        } else {
            &["원곡", "3단계 · 원곡 샘플", "5단계 · 혼합", "AMI 전용"]
        };
        if album.cue > 0. && ui.button(crate::i18n::tr("변경 구간으로")).clicked() {
            self.repeat.enabled = false;
            self.alternation = None;
            self.position = album.cue;
            if self.voice.is_some() {
                self.play(app);
            }
            return;
        }
        let old = self.index;
        let prior = self.monitor;
        ui.horizontal_wrapped(|ui| {
            for (i, name) in labels.iter().enumerate() {
                if ui
                    .selectable_label(self.monitor == Monitor::Recording && self.index == i, *name)
                    .clicked()
                {
                    self.index = i;
                    self.monitor = Monitor::Recording;
                    self.alternation = None;
                }
            }
        });
        let switched = old != self.index || prior != self.monitor;
        let manual = album.manual.as_ref().filter(|_| self.index == MANUAL);
        let dir = manual.map_or(&album.dir, |m| &m.dir).clone();
        let selected = &album.tracks[self.index];
        let length = selected.frames() as f32 / selected.rate as f32;
        if switched && self.position >= length {
            self.position = 0.;
        }
        ui.spacing_mut().slider_width = (ui.available_width() - 85.).max(80.);
        // Keep the sample cursor independent of the slider's decimal rounding.
        // Otherwise every repaint can look like a seek and restart the voice.
        let (scale, decimals) = if self.repeat.enabled {
            (100., 2)
        } else {
            (10., 1)
        };
        let mut displayed = (self.position * scale).round() / scale;
        let seek = ui.add(
            egui::Slider::new(&mut displayed, self.repeat.seek_range(length))
                .clamping(egui::SliderClamping::Edits)
                .suffix(crate::i18n::tr("초"))
                .fixed_decimals(decimals),
        );
        if seek.changed() {
            self.position = displayed;
        }
        let changed = self.repeat.controls(
            ui,
            album.common_length(),
            self.position,
            (!album.decisions.is_empty()).then_some(&mut self.region_edit),
        );
        self.position = self.repeat.position(self.position);
        if !self.repeat.enabled {
            self.alternation = None;
        }
        let playing = if let Some(a) = &self.alternation {
            let part = match a.target {
                Target::All => "전체",
                Target::Part(i) => &album.decisions[i].name,
            };
            let mode = if matches!(self.monitor, Monitor::Solo(_)) {
                "독주"
            } else {
                "합주"
            };
            Some(format!("{part} · {:?} {mode} · 교대", a.model))
        } else {
            match self.monitor {
                Monitor::Solo(i) => {
                    let model = self
                        .selection
                        .regions
                        .iter()
                        .find(|r| r.part == i && (r.start..r.end).contains(&self.position))
                        .map_or(self.selection.picks[i], |r| r.model);
                    Some(format!("{} · {model:?} 독주", album.decisions[i].name))
                }
                Monitor::Ensemble => Some("선택 합주".into()),
                Monitor::Recording => None,
            }
        };
        if self.voice.is_some() && (switched || seek.changed() || changed) {
            self.play(app);
        }
        ui.horizontal_wrapped(|ui| {
            if self.voice.is_some() {
                if ui.button(crate::i18n::tr("일시 정지")).clicked() {
                    self.stop(app);
                }
            } else if ui.button(crate::i18n::tr("비교 재생")).clicked() {
                self.play(app);
            }
            if self.repeat.enabled {
                if ui.button(crate::i18n::tr("구간 처음으로")).clicked() {
                    self.position = self.repeat.start;
                    if self.voice.is_some() {
                        self.play(app);
                    }
                }
            } else if ui.button(crate::i18n::tr("처음으로")).clicked() {
                self.stop(app);
                self.position = 0.;
            }
            ui.label(format!("/ {length:.1}초"));
            if let Some(name) = playing {
                ui.strong(name);
            }
        });
        if self.suggest_controls(ui, app) || self.mix_controls(ui, app) {
            return;
        }
        self.review(ui, app);
        if self.task.is_none()
            && is_part
            && ui
                .button("시안 닫기")
                .on_hover_text(crate::i18n::tr(
                    "확정하지 않고 비교를 닫습니다. 파일은 남습니다.",
                ))
                .clicked()
        {
            self.stop(app);
            self.clear_audition();
            self.album = None;
            self.page = Page::Part;
            return;
        }
        ui.label(dir.display().to_string());
        if ui.button(crate::i18n::tr("결과 폴더 열기")).clicked()
            && let Ok(url) = url::Url::from_directory_path(&dir)
            && let Err(e) = webbrowser::open(url.as_str())
        {
            self.error = e.to_string();
        }
    }
}

impl Studio {
    pub(super) fn open_ace_folder(&mut self, path: &std::path::Path) -> bool {
        if !local::FILES.iter().all(|name| path.join(name).is_file())
            && !Album::part_files(path)
            && !(path.join("selection.json").is_file() && path.join("mix.amm").is_file())
        {
            return false;
        }
        if self.ace.approval.is_some()
            || self.ace.task.is_some()
            || self
                .ace
                .album
                .as_ref()
                .is_some_and(|a| matches!(a.comparison, local::Comparison::Part(Some(_))))
        {
            self.status = "진행 중인 작곡이나 시안 검토를 마친 뒤 비교 폴더를 열어 주세요.".into();
            return true;
        }
        let mut panel = std::mem::take(&mut self.ace);
        panel.stop(self);
        panel.visible = true;
        panel.page = Page::Listen;
        let dir = path.to_owned();
        panel.start("비교 파일 읽는 중", move || {
            Ok(Outcome::Ready(Album::read(dir)?))
        });
        self.ace = panel;
        true
    }

    pub(super) fn ace_update(&mut self, ui: &Ui) {
        let mut panel = std::mem::take(&mut self.ace);
        panel.poll(ui.ctx(), self);
        panel.refresh_connection(ui.ctx(), self);
        if !panel.visible {
            self.ace = panel;
            return;
        }
        let size = ui.ctx().content_rect().size();
        let close = crate::dialogs::modal(ui.ctx(), "ace-music", |ui| {
            ui.set_width((size.x - 46.).clamp(180., 560.));
            ui.horizontal_wrapped(|ui| {
                home(ui);
                ui.separator();
                let previous = panel.page;
                if panel.approval.is_none() {
                    if panel.connected() {
                        #[cfg(feature = "ace-flash")]
                        if panel.env.running {
                            ui.selectable_value(
                                &mut panel.page,
                                Page::Generate,
                                crate::i18n::tr("새 곡"),
                            );
                        } else if panel.page == Page::Generate {
                            panel.page = Page::Part;
                        }
                        ui.selectable_value(
                            &mut panel.page,
                            Page::Part,
                            crate::i18n::tr("채널 작곡"),
                        );
                        ui.selectable_value(
                            &mut panel.page,
                            Page::Listen,
                            crate::i18n::tr("비교 듣기"),
                        );
                    } else {
                        panel.page = Page::Setup;
                    }
                    ui.selectable_value(
                        &mut panel.page,
                        Page::Setup,
                        crate::i18n::tr("설치 및 연결"),
                    );
                    if previous != panel.page {
                        panel.stop(self);
                    }
                }
                if ui.button(crate::i18n::tr("닫기")).clicked() {
                    panel.visible = false;
                }
            });
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt(("ace-body", panel.page as u8, panel.approval.is_some()))
                .max_height((size.y - 110.).max(80.))
                .min_scrolled_height((size.y - 110.).clamp(
                    80.,
                    if panel.page == Page::Listen {
                        730.
                    } else {
                        510.
                    },
                ))
                .show(ui, |ui| {
                    if panel.task.is_some() {
                        ui.horizontal_wrapped(|ui| {
                            ui.spinner();
                            ui.label(crate::i18n::paragraph(ui, &panel.message));
                        });
                        ui.label(crate::i18n::paragraph(
                            ui,
                            "이 창을 닫아도 앱이 실행되는 동안 계속 진행됩니다.",
                        ));
                        if panel.install_progress.is_none()
                            && let Some(dir) = &panel.folder
                        {
                            ui.label(dir.display().to_string());
                        }
                    } else if panel.approval.is_some() {
                        panel.confirm(ui, self);
                    } else {
                        match panel.page {
                            Page::Setup => panel.setup(ui, &self.file_dialog),
                            #[cfg(feature = "ace-flash")]
                            Page::Generate => panel.generate(ui, &self.file_dialog),
                            Page::Part => panel.compose(ui, self),
                            Page::Listen => panel.listen(ui, self),
                        }
                        if !panel.error.is_empty() {
                            panel.show_error(ui);
                            if let Some(dir) = &panel.folder {
                                ui.label(dir.display().to_string());
                            }
                        }
                    }
                });
        });
        if close || !panel.visible {
            panel.stop(self);
            panel.approval = None;
            panel.lego_consent.download = false;
            #[cfg(feature = "ace-flash")]
            {
                panel.flash_consent.download = false;
                panel.last_probe = None;
            }
            panel.visible = false;
        }
        self.ace = panel;
    }
}

#[cfg(test)]
mod consent_tests {
    use super::*;

    #[test]
    fn terms_and_download_are_separate_for_each_installation() {
        let mut consent = InstallConsent::default();
        assert!(!consent.allowed());
        consent.terms = true;
        assert!(!consent.allowed());
        consent.download = true;
        assert!(consent.allowed());
        consent.terms = false;
        assert!(!consent.allowed());
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(Default::default(), |ui| consent.request(ui, "Download"));
        output.textures_delta.clear();
        assert!(!consent.download);
    }

    #[test]
    fn setup_fits_localized_consent_controls_without_starting_installation() {
        let ctx = egui::Context::default();
        ctx.set_fonts(crate::fonts::definitions());
        let mut panel = Panel {
            install_dir: Some("Lego".into()),
            ..Default::default()
        };
        #[cfg(feature = "ace-flash")]
        {
            panel.env.cli = Some("acemusic".into());
            panel.env.supported = true;
        }
        let dialog = rfd::FileDialog::new();
        crate::i18n::check_layouts(&ctx, &[(360., 2400.), (560., 2400.)], |ui| {
            let width = ui.available_width();
            panel.setup(ui, &dialog);
            assert!(
                ui.min_rect().width() <= width + 2.,
                "{}: {} / {}",
                crate::i18n::tr("언어"),
                ui.min_rect().width(),
                width
            );
            assert!(panel.task.is_none());
        });
    }

    #[cfg(feature = "ace-flash")]
    #[test]
    fn running_flash_and_lego_consent_do_not_authorize_flash() {
        let mut panel = Panel::default();
        panel.env.running = true;
        panel.lego_consent.terms = true;
        panel.lego_consent.download = true;
        assert!(!panel.flash_consent.allowed());
        assert_eq!(panel.mcp_status()["models"][1]["ready"], false);
        panel.flash_consent.terms = true;
        assert_eq!(panel.mcp_status()["models"][1]["ready"], true);
        assert!(!panel.flash_consent.allowed());
    }
}
