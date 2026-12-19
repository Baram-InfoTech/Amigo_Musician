//! Controls for choosing a section, configuring voices and reviewing one draft.
use super::super::{Outcome, Page, Panel, Studio};
use super::{Engine, Environment, FAMILIES, Form, Instrument, Mode, Voice};
use crate::project::Family;
use eframe::egui::{self, Ui};
use std::sync::mpsc;

fn instrument_picker(ui: &mut Ui, form: &mut Voice, app: &Studio, env: &Environment) {
    ui.horizontal_wrapped(|ui| {
        ui.label(crate::i18n::tr("채널 이름"));
        ui.add(
            egui::TextEdit::singleline(&mut form.name)
                .hint_text(crate::i18n::tr("기본값은 악기 이름"))
                .char_limit(80),
        );
    });
    let selected = match &form.instrument {
        Some(Instrument::Current(i)) => app.p.patches.get(*i).map(|p| p.name.as_str()),
        Some(Instrument::Bank(_, name)) => Some(name.as_str()),
        None => None,
    }
    .unwrap_or("악기 선택")
    .to_owned();
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut form.filter)
                .desired_width(125.)
                .hint_text(crate::i18n::tr("악기 검색")),
        );
        let filter = form.filter.to_lowercase();
        egui::ComboBox::from_id_salt("part-instrument")
            .width(250.)
            .truncate()
            .selected_text(selected)
            .show_ui(ui, |ui| {
                for (i, p) in app.p.patches.iter().enumerate() {
                    if !p.auxiliary
                        && p.family != Family::Drums
                        && p.name.to_lowercase().contains(&filter)
                    {
                        ui.selectable_value(
                            &mut form.instrument,
                            Some(Instrument::Current(i)),
                            format!("현재 곡 · {}", p.name),
                        );
                    }
                }
                for (i, name) in env.names.iter().enumerate() {
                    if name.to_lowercase().contains(&filter) {
                        ui.selectable_value(
                            &mut form.instrument,
                            Some(Instrument::Bank(i, name.clone())),
                            format!("AMI · {name}"),
                        );
                    }
                }
            });
    });
}

fn default_group(env: &Environment) -> Vec<Voice> {
    [
        (
            "Cello",
            0,
            51,
            "Warm low register. Slow sustained chord tones with rests, single notes only.",
        ),
        (
            "Clarinet",
            1,
            67,
            "Mellow tone. Short answering phrases with generous rests. Single notes only.",
        ),
    ]
    .into_iter()
    .map(|(name, family, register, direction)| Voice {
        family,
        register,
        direction: direction.into(),
        #[cfg(feature = "ace-flash")]
        sparse: family != 0,
        instrument: env
            .names
            .iter()
            .enumerate()
            .find(|(_, n)| n.split(" [").next() == Some(name))
            .map(|(i, n)| Instrument::Bank(i, n.clone())),
        volume: 70,
        adjust_octave: true,
        ..Voice::default()
    })
    .collect()
}

fn scope_picker(ui: &mut Ui, form: &mut Form, app: &Studio, env: &Environment) {
    if form.mode == Mode::Complete {
        if form.group.is_empty() {
            form.group = default_group(env);
        }
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut form.limited, false, crate::i18n::tr("전체 곡"));
            ui.selectable_value(&mut form.limited, true, crate::i18n::tr("선택 구간"));
            ui.weak(crate::i18n::paragraph(ui, "기존 채널은 빈 곳만 채웁니다."));
        });
    }
    if form.mode == Mode::Rewrite || (form.mode == Mode::Complete && form.limited) {
        let selected = app.selected_note_span();
        let end = app.p.end();
        let start = if app.tr.beat < end { app.tr.beat } else { 0. };
        if form.range.is_none() {
            form.range = Some(selected.unwrap_or([start, (start + 16.).min(end)]));
            form.rewrite.target = Some(app.track);
        }
        ui.horizontal_wrapped(|ui| {
            let range = form.range.as_mut().unwrap();
            for (label, value) in ["시작", "끝"].into_iter().zip(range.iter_mut()) {
                ui.label(label);
                ui.add(
                    crate::formula_input::Number::new(value)
                        .speed(0.05)
                        .range(0.0..=end)
                        .max_decimals(6)
                        .suffix(crate::i18n::tr(" 박")),
                );
            }
            if ui
                .add_enabled(
                    selected.is_some(),
                    egui::Button::new(crate::i18n::tr("선택 음표에서 가져오기")),
                )
                .clicked()
            {
                *range = selected.unwrap();
                form.rewrite.target = Some(app.track);
            }
        });
        if form.mode == Mode::Rewrite {
            ui.weak(crate::i18n::paragraph(
                ui,
                "구간 안에 온전히 들어간 음표만 교체합니다. 경계에 걸친 음은 유지합니다.",
            ));
        }
    }
}

fn group_tabs(ui: &mut Ui, form: &mut Form, app: &Studio) {
    if form.mode == Mode::Complete {
        ui.horizontal_wrapped(|ui| {
            for (i, v) in form.group.iter().enumerate() {
                let name = if let Some(id) = v.target {
                    app.p.tracks.get(id).map(|t| t.name.as_str())
                } else {
                    match &v.instrument {
                        Some(Instrument::Current(id)) => {
                            app.p.patches.get(*id).map(|p| p.name.as_str())
                        }
                        Some(Instrument::Bank(_, n)) => Some(n.as_str()),
                        None => None,
                    }
                };
                ui.selectable_value(
                    &mut form.focus,
                    i,
                    format!("{} · {}", i + 1, name.unwrap_or("악기 미지정")),
                );
            }
            if ui.button(crate::i18n::tr("파트 추가")).clicked() {
                form.focus = form.group.len();
                form.group.push(Voice::default());
            }
            if form.group.len() > 2 && ui.button(crate::i18n::tr("이 파트 빼기")).clicked() {
                form.group.remove(form.focus);
                form.focus = form.focus.min(form.group.len() - 1);
            }
        });
    }
}

impl Panel {
    pub(crate) fn select_lego(&mut self) {
        self.form.engine = Engine::Lego;
        self.form.auto = false;
    }

    pub(crate) fn new_document(&mut self) {
        self.document += 1;
        self.form = Form::default();
        if self.lego_connected && !self.env.running {
            self.select_lego();
        }
    }

    pub(crate) fn open_part(&mut self) {
        self.open(false);
        self.page = Page::Part;
        self.form.range = None;
    }

    pub(crate) fn compose(&mut self, ui: &mut Ui, app: &Studio) {
        ui.strong(format!(
            "{} · {}채널 · {:.1} BPM",
            app.p.title,
            app.p.tracks.len(),
            app.p.bpm
        ));
        let form = &mut self.form;
        ui.horizontal_wrapped(|ui| {
            for mode in [Mode::Add, Mode::Rewrite, Mode::Complete] {
                ui.selectable_value(&mut form.mode, mode, mode.label());
            }
        });
        #[cfg(feature = "ace-flash")]
        {
            if form.mode != Mode::Complete {
                form.auto = false;
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .selectable_label(!form.auto && form.engine == Engine::Flash, "Flash · 악보")
                    .clicked()
                {
                    form.engine = Engine::Flash;
                    form.auto = false;
                }
                if ui
                    .selectable_label(!form.auto && form.engine == Engine::Lego, "Lego · 연주")
                    .clicked()
                {
                    form.engine = Engine::Lego;
                    form.auto = false;
                }
                if form.mode == Mode::Complete
                    && ui
                        .selectable_label(form.auto, crate::i18n::tr("파트별 자동 선택"))
                        .clicked()
                {
                    form.auto = true;
                }
            });
            if form.auto {
                ui.weak(crate::i18n::paragraph(
                    ui,
                    "화음, 음의 겹침, 선율 진행, 음역과 쉼표를 비교해 파트마다 한 후보를 고릅니다.",
                ));
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(
                        &mut form.reuse,
                        false,
                        crate::i18n::tr("두 모델로 새로 작곡"),
                    );
                    ui.selectable_value(&mut form.reuse, true, crate::i18n::tr("저장한 결과 조합"));
                });
            } else {
                ui.weak(if form.engine == Engine::Lego {
                    "현재 연주를 듣고 단선율로 채보합니다."
                } else {
                    "현재 악보의 화음과 템포로 작곡합니다."
                });
            }
        }
        #[cfg(not(feature = "ace-flash"))]
        ui.weak(crate::i18n::paragraph(
            ui,
            "현재 연주를 듣고 단선율로 채보합니다.",
        ));
        let saved = form.auto && form.reuse;
        if saved {
            #[cfg(feature = "ace-flash")]
            {
                ui.label(crate::i18n::paragraph(ui, "같은 원곡에서 완성한 두 폴더를 고르세요. 미지정 시 저장 위치에서 모델별 최신 결과를 찾습니다."));
                for (name, path) in ["Flash", "Lego"].into_iter().zip(&mut form.folders) {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(format!("{name} 폴더…")).clicked()
                            && let Some(dir) = app.file_dialog.clone().pick_folder()
                        {
                            *path = Some(dir);
                        }
                        if let Some(dir) = path {
                            ui.label(dir.display().to_string());
                            if ui.button(crate::i18n::tr("최신 사용")).clicked() {
                                *path = None;
                            }
                        } else {
                            ui.weak(crate::i18n::tr("최신 결과"));
                        }
                    });
                }
            }
        } else {
            scope_picker(ui, form, app, &self.env);
            ui.add(
                egui::TextEdit::multiline(&mut form.prompt)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY)
                    .hint_text(crate::i18n::tr(
                        "작곡 요청 · 예) 기타에 답하는 서정적인 선율",
                    ))
                    .char_limit(1000),
            );
            group_tabs(ui, form, app);
            if form.mode != Mode::Rewrite {
                ui.horizontal_wrapped(|ui| {
                    if ui.button(crate::i18n::tr("AMI 선택…")).clicked()
                        && let Some(path) = app
                            .file_dialog
                            .clone()
                            .add_filter("아미고 악기", &["ami"])
                            .pick_file()
                    {
                        for voice in
                            std::iter::once(&mut self.form.single).chain(&mut self.form.group)
                        {
                            if matches!(voice.instrument, Some(Instrument::Bank(..))) {
                                voice.instrument = None;
                            }
                        }
                        self.detect(self.env.cli.clone(), Some(path));
                    }
                    if let Some(path) = &self.env.bank {
                        ui.label(path.file_name().unwrap_or_default().to_string_lossy());
                    }
                });
            }
            let form = &mut self.form;
            if form.mode == Mode::Complete && form.group.is_empty() {
                return;
            }
            let voice = match form.mode {
                Mode::Add => &mut form.single,
                Mode::Rewrite => &mut form.rewrite,
                Mode::Complete => &mut form.group[form.focus],
            };
            ui.push_id((form.mode as u8, form.focus), |ui| {
                if form.mode != Mode::Add {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(crate::i18n::tr("대상 채널"));
                        let name = voice.target.map_or_else(
                            || "새 채널".into(),
                            |id| {
                                app.p.tracks.get(id).map_or("다시 선택".into(), |t| {
                                    format!("{:02} · {}", id + 1, t.name)
                                })
                            },
                        );
                        egui::ComboBox::from_id_salt("target")
                            .selected_text(name)
                            .width(235.)
                            .truncate()
                            .show_ui(ui, |ui| {
                                if form.mode == Mode::Complete {
                                    ui.selectable_value(
                                        &mut voice.target,
                                        None,
                                        crate::i18n::tr("새 채널"),
                                    );
                                }
                                for (i, t) in app.p.tracks.iter().enumerate() {
                                    if app.p.patches[t.patch].family != Family::Drums {
                                        ui.selectable_value(
                                            &mut voice.target,
                                            Some(i),
                                            format!("{:02} · {}", i + 1, t.name),
                                        );
                                    }
                                }
                            });
                    });
                }
                if form.mode == Mode::Complete {
                    ui.add(
                        egui::TextEdit::singleline(&mut voice.direction)
                            .desired_width(f32::INFINITY)
                            .hint_text(crate::i18n::tr("이 파트의 연주법"))
                            .char_limit(500),
                    );
                }
                if voice.target.is_none() {
                    instrument_picker(ui, voice, app, &self.env);
                }
                if form.engine == Engine::Lego || form.auto {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(crate::i18n::tr("생성할 악기군"));
                        egui::ComboBox::from_id_salt("lego-family").show_index(
                            ui,
                            &mut voice.family,
                            FAMILIES.len(),
                            |i| FAMILIES[i].1,
                        );
                        ui.checkbox(&mut voice.adjust_octave, crate::i18n::tr("옥타브 조정"));
                        if voice.adjust_octave && !form.auto {
                            ui.label(crate::i18n::tr("중심 음"));
                            ui.add(egui::DragValue::new(&mut voice.register).range(24..=108));
                            ui.label(crate::project::note_name(voice.register));
                        }
                    });
                }
                #[cfg(feature = "ace-flash")]
                if form.engine == Engine::Flash || form.auto {
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(
                            &mut voice.sparse,
                            true,
                            crate::i18n::tr("두 박씩 응답"),
                        );
                        ui.selectable_value(&mut voice.sparse, false, crate::i18n::tr("전체 선율"));
                        ui.label(crate::i18n::tr("중심 음"));
                        ui.add(egui::DragValue::new(&mut voice.register).range(24..=108));
                        ui.label(crate::project::note_name(voice.register));
                    });
                }
            });
            ui.horizontal_wrapped(|ui| {
                if voice.target.is_none() {
                    ui.label(crate::i18n::tr("채널 볼륨"));
                    ui.add(
                        egui::DragValue::new(&mut voice.volume)
                            .range(1..=200)
                            .suffix("%"),
                    );
                }
                ui.label(crate::i18n::tr("시드"));
                ui.add(egui::DragValue::new(&mut self.song.seed));
            });
        }
        let form = &mut self.form;
        ui.horizontal_wrapped(|ui| {
            if ui.button(crate::i18n::tr("작업 폴더…")).clicked()
                && let Some(path) = app.file_dialog.clone().pick_folder()
            {
                self.song.output = path;
            }
            ui.label(self.song.output.display().to_string());
        });
        ui.weak(crate::i18n::paragraph(
            ui,
            "이번 작업에서 만든 중간 파일은 최종 확정 후 삭제됩니다.",
        ));
        let need_lego = !saved && (form.engine == Engine::Lego || form.auto);
        #[cfg(feature = "ace-flash")]
        let need_flash = !saved && (form.engine == Engine::Flash || form.auto);
        let lego_ok = !need_lego || (self.lego_connected && self.env.lego.is_some());
        #[cfg(feature = "ace-flash")]
        let flash_ok = !need_flash
            || (self.flash_consent.terms && self.env.running && self.env.missing.is_empty());
        if !lego_ok {
            ui.label(crate::i18n::paragraph(
                ui,
                "설치 및 연결에서 ACE-Step 1.5 Base · Lego를 확인하세요.",
            ));
        }
        #[cfg(feature = "ace-flash")]
        if !flash_ok {
            ui.label(crate::i18n::paragraph(
                ui,
                "설치 및 연결에서 Flash 약관 동의, 연결 상태와 편곡 도구를 확인하세요.",
            ));
        }
        let ready = lego_ok;
        #[cfg(feature = "ace-flash")]
        let ready = ready && flash_ok;
        let valid_range = form
            .span()
            .is_none_or(|[a, b]| a >= 0. && a < b && b <= app.p.end());
        let valid_voices = form
            .voices()
            .iter()
            .all(|v| v.target.is_some() || v.instrument.is_some());
        let enabled = ready
            && app.can_import()
            && !app.tr.record
            && !app.history.has_pending_edits()
            && (saved || (valid_range && valid_voices && !form.prompt.trim().is_empty()));
        if !saved && !valid_range {
            ui.label(crate::i18n::tr("시작과 끝 박을 확인하세요."));
        }
        if !saved && !valid_voices {
            ui.label(crate::i18n::paragraph(ui, "모든 파트의 악기를 지정하세요."));
        }
        let action = match form.mode {
            Mode::Add => "새 채널 작곡 및 비교",
            Mode::Rewrite => "선택 구간 재작곡 및 비교",
            Mode::Complete if saved => "저장한 두 결과로 자동 선택 및 비교",
            Mode::Complete if form.auto => "두 모델로 작곡 후 자동 선택",
            Mode::Complete => "여러 채널 자동 완성 및 비교",
        };
        if ui.add_enabled(enabled, egui::Button::new(action)).clicked() {
            let base = app.p.clone();
            let revision = (self.document, app.history.node_id());
            let env = self.env.clone();
            let output = self.song.output.clone();
            let seed = self.song.seed;
            let form = form.clone();
            let (tx, rx) = mpsc::channel();
            self.rx = Some(rx);
            self.folder = None;
            self.start("악보 준비 중", move || {
                Ok(Outcome::Ready(
                    form.generate(base, revision, env, output, seed, tx)?,
                ))
            });
        }
    }
}

// MCP는 기존 폼의 입력만 준비한다. 사용자만 생성 버튼과 비교 후 최종 확정을 누를 수 있다.
use crate::app::ai::{
    edits,
    wire::{Composition, CompositionTarget, Generator},
};
use crate::project::Project;
use anyhow::{Context, Result, ensure};

impl Panel {
    // 상태 조회와 실행 직전 검사에서 같은 기준으로 모델을 판별한다.
    fn engine(&self, g: Generator) -> Result<Engine> {
        match g {
            Generator::Lego => {
                ensure!(
                    self.env.lego.is_some(),
                    "Lego 실행 환경을 찾지 못했습니다. AI 메뉴에서 설치 상태를 확인하세요."
                );
                ensure!(
                    self.lego_connected,
                    "Lego가 연결되지 않았습니다. AI 메뉴에서 로컬 Lego를 연결하세요."
                );
                Ok(Engine::Lego)
            }
            Generator::Flash => {
                #[cfg(feature = "ace-flash")]
                {
                    ensure!(
                        self.flash_consent.terms,
                        "Flash 이용약관 동의가 필요합니다. 설치 및 연결에서 약관을 확인하세요."
                    );
                    ensure!(
                        self.env.missing.is_empty(),
                        "Flash 실행 환경 또는 편곡 도구가 준비되지 않았습니다. 설치 및 연결에서 누락 항목을 확인하세요."
                    );
                    ensure!(
                        self.env.running,
                        "Flash 서비스가 연결되지 않았습니다. 설치 및 연결에서 서비스를 시작하세요."
                    );
                    Ok(Engine::Flash)
                }
                #[cfg(not(feature = "ace-flash"))]
                anyhow::bail!("이 빌드에는 Flash가 없습니다. ace-flash 빌드를 사용하세요.")
            }
        }
    }

    fn song_ready(&self) -> Result<()> {
        self.engine(Generator::Flash)?;
        ensure!(
            !self.env.names.is_empty(),
            "새 곡에 사용할 악기가 없습니다. 설치 및 연결에서 AMI를 선택하세요."
        );
        Ok(())
    }

    pub(crate) fn mcp_status(&self) -> serde_json::Value {
        use serde_json::json;
        let mut models = Vec::new();
        let mut reasons = Vec::new();
        for id in [Generator::Lego, Generator::Flash] {
            let failure = self.engine(id).err().map(|e| e.to_string());
            let mut modes = Vec::new();
            if let Some(reason) = &failure {
                reasons.push(reason.clone());
            } else {
                modes.extend(["add", "rewrite"]);
            }
            let mut model =
                json!({"id":id,"provider":"ace","ready":failure.is_none(),"reason":failure});
            if matches!(id, Generator::Flash) {
                match self.song_ready() {
                    Ok(()) => modes.push("song"),
                    Err(e) => model["song_reason"] = json!(e.to_string()),
                }
            }
            model["modes"] = json!(modes);
            models.push(model);
        }
        let busy = self.task.is_some() || self.approval.is_some();
        let reason = if busy {
            Some("AI 작업 또는 승인 대기가 끝난 뒤 다시 요청하세요.".to_owned())
        } else if self.visible {
            Some("열려 있는 AI 설정 또는 비교 창을 닫은 뒤 다시 요청하세요.".to_owned())
        } else if reasons.len() == models.len() {
            Some(reasons.join(" "))
        } else {
            None
        };
        json!({"enabled":true,"models":models,"reason":reason,"busy":busy,"dialog_open":self.visible,
            "comparison_available":self.album.is_some(), "error":!self.error.is_empty()})
    }

    pub(crate) fn stage_composition(&mut self, p: &Project, r: Composition) -> Result<()> {
        ensure!(
            !self.visible && self.task.is_none() && self.approval.is_none(),
            "ACE Music is busy"
        );
        ensure!(
            !r.prompt.trim().is_empty()
                && r.prompt.chars().count() <= 1000
                && !r.prompt.contains('\0'),
            "Invalid prompt"
        );
        match r.target {
            CompositionTarget::Song {
                seconds,
                jazz_quartet,
            } => {
                ensure!((30..=180).contains(&seconds), "Expected 30..180 seconds");
                self.song_ready()?;
                #[cfg(feature = "ace-flash")]
                {
                    if self.song.quartet != jazz_quartet {
                        self.song.assignments.clear();
                    }
                    self.song.prompt = r.prompt;
                    self.song.quartet = jazz_quartet;
                    self.song.duration = seconds;
                    self.page = Page::Generate;
                }
                #[cfg(not(feature = "ace-flash"))]
                let _ = jazz_quartet;
            }
            target => {
                ensure!(
                    p.end() > 0. && !p.mute_all_channels,
                    "Expected an audible source song"
                );
                let mut form = Form {
                    prompt: r.prompt,
                    ..Form::default()
                };
                let (patch, engine) = match target {
                    CompositionTarget::Add { engine, instrument } => {
                        let i = instrument
                            .strip_prefix('I')
                            .and_then(|n| n.parse::<usize>().ok())
                            .and_then(|i| i.checked_sub(1))
                            .filter(|i| {
                                instrument == format!("I{}", i + 1)
                                    && *i < p.patches.len()
                                    && !p.patches[*i].auxiliary
                            })
                            .context("Invalid instrument ID")?;
                        form.single.instrument = Some(Instrument::Current(i));
                        (i, engine)
                    }
                    CompositionTarget::Rewrite {
                        engine,
                        track,
                        start,
                        end,
                    } => {
                        edits::range(start, end)?;
                        ensure!(end <= p.end(), "Range extends beyond the song");
                        let i = edits::track(p, &track)?;
                        form.mode = Mode::Rewrite;
                        form.range = Some([start, end]);
                        form.rewrite.target = Some(i);
                        (p.tracks[i].patch, engine)
                    }
                    CompositionTarget::Song { .. } => unreachable!(),
                };
                let family = match p.patches[patch].family {
                    Family::Drums => anyhow::bail!("Select a melodic instrument"),
                    Family::Keys => 3,
                    Family::Strings => 0,
                    Family::Wind => 1,
                };
                form.engine = self.engine(engine)?;
                form.single.family = family;
                form.rewrite.family = family;
                self.form = form;
                self.page = Page::Part;
            }
        }
        if let Some(seed) = r.seed {
            self.song.seed = seed;
        }
        self.visible = true;
        Ok(())
    }
}

#[cfg(test)]
mod mcp_tests {
    use super::*;
    #[test]
    fn staging_waits_for_local_consent() -> Result<()> {
        let mut panel = Panel::default();
        let mut p = Project::studio();
        p.tracks[0].notes.push(crate::project::Note {
            at: 0.,
            len: 4.,
            key: 60,
            strength: 0.8,
            articulation: None,
            patch: None,
            pitch_curve: None,
        });
        panel.env.lego = Some(crate::app::ace::local::Lego {
            root: Default::default(),
            python: Default::default(),
        });
        panel.lego_connected = true;
        let status = panel.mcp_status();
        assert!(status["reason"].is_null());
        assert_eq!(
            status["models"][0]["modes"],
            serde_json::json!(["add", "rewrite"])
        );
        assert!(status["models"][1]["song_reason"].is_string());
        let request = |end| Composition {
            revision: String::new(),
            prompt: "soft".into(),
            seed: Some(7),
            target: CompositionTarget::Rewrite {
                engine: Generator::Lego,
                track: "T1".into(),
                start: 0.,
                end,
            },
        };
        assert!(panel.stage_composition(&p, request(5.)).is_err());
        panel.stage_composition(&p, request(4.))?;
        assert!(panel.visible && panel.task.is_none() && panel.page == Page::Part);
        assert_eq!(panel.form.rewrite.target, Some(0));
        assert_eq!(panel.form.range, Some([0., 4.]));
        assert!(panel.stage_composition(&p, request(2.)).is_err());
        assert_eq!(panel.song.seed, 7);
        Ok(())
    }

    #[test]
    fn rejects_invalid_or_unavailable_requests_without_running_a_model() {
        let mut panel = Panel::default();
        let p = Project::studio();
        let status = panel.mcp_status();
        assert!(status["reason"].as_str().unwrap().contains("Lego"));
        assert!(
            status["models"][1]["reason"]
                .as_str()
                .unwrap()
                .contains("Flash")
        );
        for prompt in [" ", "melody"] {
            let r = Composition {
                revision: String::new(),
                prompt: prompt.into(),
                seed: Some(51),
                target: CompositionTarget::Song {
                    seconds: 60,
                    jazz_quartet: false,
                },
            };
            assert!(panel.stage_composition(&p, r).is_err());
            assert!(!panel.visible && panel.task.is_none());
            assert_ne!(panel.song.seed, 51);
        }
        assert!(serde_json::from_value::<Composition>(serde_json::json!({"revision":"x","prompt":"ok","target":{"mode":"add","instrument":"I1","engine":"lego","output":"/etc"}})).is_err());
    }
}
