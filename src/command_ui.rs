//! 곡 시작 설정과 타임라인에서 같은 명령 편집기를 사용한다. 확인 전에는 원본을 수정하지 않는다.
use crate::formula_input::Number;
use crate::{
    app::Studio,
    project::{Action, Control, MixParameter, Project},
    ui_components::list_row,
};
use amm_runtime::fx::{Chain, Stage};
use amm_runtime::spatial::{Easing, LISTENER, Position};
use eframe::egui::{self, Button, Ui};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CommandScope {
    Startup,
    Timeline,
}

impl CommandScope {
    fn len(self, project: &Project) -> usize {
        match self {
            Self::Startup => project.song_info.initial_controls.len(),
            Self::Timeline => project.controls.len(),
        }
    }

    fn entry(self, project: &Project, id: usize) -> (f64, &Action) {
        match self {
            Self::Startup => (0., &project.song_info.initial_controls[id]),
            Self::Timeline => (project.controls[id].beat, &project.controls[id].action),
        }
    }

    fn save(
        self,
        project: &mut Project,
        id: Option<usize>,
        control: Control,
        startup_row: Option<usize>,
    ) -> usize {
        match (self, id) {
            (Self::Startup, id) => {
                let commands = &mut project.song_info.initial_controls;
                if let Some(i) = id {
                    commands.remove(i);
                }
                let target = startup_row
                    .or(id)
                    .unwrap_or(commands.len())
                    .min(commands.len());
                commands.insert(target, control.action);
                return target;
            }
            (Self::Timeline, Some(i)) => project.controls[i] = control,
            (Self::Timeline, None) => project.controls.push(control),
        }
        id.unwrap_or_else(|| self.len(project) - 1)
    }

    fn remove(self, project: &mut Project, id: usize) {
        match self {
            Self::Startup => {
                project.song_info.initial_controls.remove(id);
            }
            Self::Timeline => {
                project.controls.remove(id);
            }
        }
    }

    /// 다른 박의 행에는 그 박으로 삽입한다. 같은 박의 실행 순서는 배열 순서로 결정된다.
    fn reorder(
        self,
        project: &mut Project,
        source: usize,
        target: usize,
        after: bool,
    ) -> Option<usize> {
        if source == target || source.max(target) >= self.len(project) {
            return None;
        }
        let dest = target + usize::from(after) - usize::from(source < target);
        match self {
            Self::Startup => {
                if dest == source {
                    return None;
                }
                let actions = &mut project.song_info.initial_controls;
                let action = actions.remove(source);
                actions.insert(dest, action);
            }
            Self::Timeline => {
                let beat = project.controls[target].beat;
                if dest == source && project.controls[source].beat == beat {
                    return None;
                }
                let mut control = project.controls.remove(source);
                control.beat = beat;
                project.controls.insert(dest, control);
            }
        }
        Some(dest)
    }

    fn focus(self, track: usize) -> egui::Id {
        egui::Id::new(("edited-command", self, track))
    }
}

const PARAMETERS: &[MixParameter] = &[
    MixParameter::Volume,
    MixParameter::NoteVolume,
    MixParameter::Pan,
    MixParameter::Dynamics,
    MixParameter::Expression,
    MixParameter::Pedal,
    MixParameter::Technique,
    MixParameter::Wheel,
    MixParameter::Brightness,
    MixParameter::Bend,
    MixParameter::Pressure,
    MixParameter::MidiCc(1),
    MixParameter::KeyPressure(60),
];

fn mix_action(track: usize, parameter: MixParameter) -> Action {
    Action::Mix {
        easing: amm_runtime::spatial::Easing::Jump,
        tracks: vec![track],
        parameter,
        percent: parameter.initial(),
    }
}

pub(crate) fn position_action(track: usize, xyz: Option<[f32; 3]>) -> Action {
    Action::Position {
        tracks: vec![track],
        position: Position::from_xyz(xyz.unwrap_or(LISTENER)),
        easing: Easing::Linear,
    }
}

fn kind(action: &Action) -> &'static str {
    crate::i18n::tr(match action {
        Action::Tempo(_) => "템포",
        Action::Jump { .. } => "반복 / 점프",
        Action::Ensemble { .. } => "채널 앙상블",
        Action::Position { .. } => "채널 위치",
        Action::Equalizer { .. } => "채널 EQ",
        Action::Compressor { .. } => "채널 컴프레서",
        Action::Delay { .. } => "채널 딜레이",
        Action::Mix { parameter, .. } => parameter.label(),
    })
}

fn channel_numbers(tracks: &[usize]) -> String {
    let mut channels = tracks
        .iter()
        .take(4)
        .map(|id| format!("{:02}", id + 1))
        .collect::<Vec<_>>()
        .join(", ");
    if tracks.len() > 4 {
        channels.push_str(&format!(" 외 {}개", tracks.len() - 4));
    }
    channels
}

fn value(action: &Action) -> String {
    match action {
        Action::Tempo(bpm) => format!("{bpm} BPM"),
        Action::Jump { target, times } => format!("{target}박으로 · {times}회"),
        Action::Equalizer { tracks, eq, easing } => {
            let [low, mid, high] = eq.db;
            let setting = if eq.enabled {
                format!("{low:+.1} / {mid:+.1} / {high:+.1} dB")
            } else {
                "끔".into()
            };
            format!(
                "CH {} · {setting} · {}",
                channel_numbers(tracks),
                easing.label()
            )
        }
        Action::Compressor {
            tracks,
            compressor: c,
            easing,
        } => {
            let setting = if c.enabled {
                format!("{:.1} dB · {:.1}:1", c.threshold_db, c.ratio)
            } else {
                "끔".into()
            };
            format!(
                "CH {} · {setting} · {}",
                channel_numbers(tracks),
                easing.label()
            )
        }
        Action::Delay {
            tracks,
            delay: d,
            easing,
        } => {
            let setting = if d.enabled {
                format!("{} ms · {:.0}%", d.delay_ms, d.wet * 100.)
            } else {
                "끔".into()
            };
            format!(
                "CH {} · {setting} · {}",
                channel_numbers(tracks),
                easing.label()
            )
        }
        Action::Ensemble {
            tracks,
            settings,
            easing,
        } => format!(
            "CH {} · {}명 · {} · {}",
            channel_numbers(tracks),
            settings.players,
            crate::ensemble_ui::label(settings.sum),
            easing.label()
        ),
        Action::Position {
            tracks,
            position,
            easing,
        } => format!(
            "CH {} · {:.1}° / {:.2} / {:+.2} · {}",
            channel_numbers(tracks),
            position.azimuth,
            position.distance,
            position.height,
            easing.label(),
        ),
        Action::Mix {
            tracks,
            parameter,
            percent,
            easing,
        } => {
            let channels = channel_numbers(tracks);
            let amount = match parameter {
                MixParameter::MidiCc(cc) => format!("CC {cc} · {percent}%"),
                MixParameter::KeyPressure(key) => {
                    format!("{} · {percent}%", crate::project::note_name(*key))
                }
                MixParameter::Technique => format!("{percent}"),
                _ => format!("{percent}%"),
            };
            format!("CH {channels} · {amount} · {}", easing.label())
        }
    }
}

pub(crate) fn command_label(control: &Control) -> String {
    format!(
        "{}박 · {} · {}",
        control.beat,
        kind(&control.action),
        value(&control.action)
    )
}

fn kind_choices(track: usize, bpm: f64, xyz: Option<[f32; 3]>) -> impl Iterator<Item = Action> {
    let chain = Chain {
        compressor: true,
        delay: true,
        ..Default::default()
    };
    [
        Action::Tempo(bpm),
        Action::Jump {
            target: 0.,
            times: 1,
        },
        position_action(track, xyz),
        Action::Ensemble {
            tracks: vec![track],
            settings: Default::default(),
            easing: Easing::Linear,
        },
        Action::Equalizer {
            tracks: vec![track],
            eq: amm_runtime::fx::Equalizer {
                enabled: true,
                db: [0.; 3],
            },
            easing: Easing::Jump,
        },
        Action::Compressor {
            tracks: vec![track],
            compressor: chain.compression(),
            easing: Easing::Jump,
        },
        Action::Delay {
            tracks: vec![track],
            delay: chain.echo(),
            easing: Easing::Jump,
        },
    ]
    .into_iter()
    .chain(PARAMETERS.iter().map(move |&p| mix_action(track, p)))
}

pub struct CommandEditor {
    scope: CommandScope,
    choices: Vec<usize>,
    startup_order: Option<usize>,
    draft: Option<(Option<usize>, Control)>,
}

impl CommandEditor {
    pub fn new(scope: CommandScope, beat: f64, action: Action) -> Self {
        Self {
            scope,
            choices: vec![],
            startup_order: None,
            draft: Some((None, Control { beat, action })),
        }
    }

    fn edit(scope: CommandScope, project: &Project, i: usize) -> Self {
        let (beat, action) = scope.entry(project, i);
        Self {
            scope,
            choices: vec![],
            startup_order: None,
            draft: Some((
                Some(i),
                Control {
                    beat,
                    action: action.clone(),
                },
            )),
        }
    }

    pub fn pick(ids: Vec<usize>, project: &Project) -> Self {
        if let [id] = ids.as_slice() {
            return Self::edit(CommandScope::Timeline, project, *id);
        }
        Self {
            scope: CommandScope::Timeline,
            choices: ids,
            startup_order: None,
            draft: None,
        }
    }
}

// 곡의 재생 시계와 독립적으로, 시작과 도착 지점에 잠시 머물렀다가 반복한다.
fn preview_amount(curve: Easing, elapsed: f64) -> f32 {
    let t = (elapsed.rem_euclid(2.0) - 0.12) / 1.4;
    if t <= 0. {
        0.
    } else if t >= 1. {
        1.
    } else {
        curve.amount(t as f32)
    }
}

fn preview_width(remaining: f32, scale: f32) -> Option<f32> {
    (remaining * scale >= 8.).then(|| remaining.min(112.))
}

fn curve_preview(ui: &mut Ui, curve: Easing, restart: bool) {
    // 줄바꿈 전의 실제 빈칸만 사용한다. 숨긴 경우에는 애니메이션 갱신도 멈춘다.
    let scale = ui.ctx().pixels_per_point();
    let Some(width) = preview_width(ui.available_size_before_wrap().x, scale) else {
        return;
    };
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(width, ui.spacing().interact_size.y),
        egui::Sense::hover(),
    );
    let now = ui.input(|i| i.time);
    let id = response.id.with("curve-start");
    let opening = ui.memory(|m| !m.areas().visible_last_frame(&ui.layer_id()));
    let start = ui.data_mut(|data| {
        if !restart
            && !opening
            && let Some(start) = data.get_temp::<f64>(id)
        {
            return start;
        }
        data.insert_temp(id, now);
        now
    });

    // 목표 눈금 오른쪽에 반동이 들어갈 공간을 남겨 실제 변화량을 자르지 않는다.
    let extent = match curve {
        Easing::Elastic => 1.6,
        Easing::Spring => 1.3,
        Easing::Back => 1.13,
        _ => 1.,
    };
    let rail = rect.shrink2(egui::vec2((width * 0.15).min(4.), 0.));
    let left = rail.left();
    let y = rail.center().y;
    let span = rail.width() / extent;
    let x = left + span * preview_amount(curve, now - start);
    let colors = crate::ui_theme::Palette::of(ui);
    let draw = ui.painter();
    draw.hline(rail.x_range(), y, (1., colors.line));
    draw.hline(left..=left + span, y, (1., colors.muted));
    draw.hline(left..=x, y, (2., colors.accent));
    let ticks = if width * scale < 32. { 1 } else { 4 };
    for i in 0..=ticks {
        let tick = left + span * i as f32 / ticks as f32;
        let h = if i == 0 || i == ticks { 4. } else { 2. };
        draw.vline(tick, y - h..=y + h, (1., colors.muted));
    }
    draw.vline(
        x,
        y - 7.0..=y + 7.0,
        (3f32.min(width * 0.25), colors.accent),
    );
    response.on_hover_text(crate::i18n::tr(
        "변화 미리보기 · 양쪽 긴 눈금은 이전 값과 목표 값입니다.",
    ));
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(16));
}

pub(crate) fn curve_picker(ui: &mut Ui, easing: &mut Easing) {
    ui.horizontal_wrapped(|ui| {
        let label = ui.label(crate::i18n::tr("변화 방식"));
        let dialog = ui.layer_id();
        let mut restart = false;
        egui::ComboBox::from_id_salt("easing")
            .width(110.)
            .height(165.)
            .selected_text(easing.label())
            .show_ui(ui, |ui| {
                // 명령 종류를 바꿔도 다시 열린 목록이 모달 뒤에 가려지지 않게 한다.
                if dialog.order == ui.layer_id().order {
                    ui.ctx().set_sublayer(dialog, ui.layer_id());
                }
                for curve in Easing::ALL {
                    restart |= ui.selectable_value(easing, curve, curve.label()).clicked();
                }
            })
            .response
            .labelled_by(label.id)
            .on_hover_text(crate::i18n::tr(
                "이전 설정에서 이 박까지 변화합니다. Jump는 이 박에서 즉시 전환합니다.",
            ));
        curve_preview(ui, *easing, restart);
    });
}

fn fields(ui: &mut Ui, scope: CommandScope, control: &mut Control) {
    ui.horizontal_wrapped(|ui| {
        ui.label(crate::i18n::tr("위치"));
        if scope == CommandScope::Timeline {
            ui.add(
                Number::new(&mut control.beat)
                    .range(0.0..=f64::MAX)
                    .speed(0.025)
                    .max_decimals(6)
                    .suffix(crate::i18n::tr(" 박")),
            );
        } else {
            ui.label(crate::i18n::tr("0박 · 곡 시작"));
        }
    });
    if let Action::Ensemble {
        settings, easing, ..
    } = &mut control.action
    {
        crate::ensemble_ui::settings(ui, settings);
        if scope == CommandScope::Timeline {
            curve_picker(ui, easing);
        } else {
            *easing = Easing::Jump;
        }
        return;
    }
    if control.action.is_effect() {
        let mut chain = Chain::default();
        let easing = match &mut control.action {
            Action::Equalizer { eq, easing, .. } => {
                ui.checkbox(&mut eq.enabled, crate::i18n::tr("EQ 사용"));
                ui.horizontal_wrapped(|ui| crate::mix_ui::bands(ui, eq));
                easing
            }
            Action::Compressor {
                compressor, easing, ..
            } => {
                ui.checkbox(&mut compressor.enabled, crate::i18n::tr("컴프레서 사용"));
                chain.set_compression(*compressor);
                crate::mix_ui::stage_controls(ui, &mut chain, Stage::Compressor);
                *compressor = chain.compression();
                easing
            }
            Action::Delay { delay, easing, .. } => {
                ui.checkbox(&mut delay.enabled, crate::i18n::tr("딜레이 사용"));
                chain.set_echo(*delay);
                crate::mix_ui::stage_controls(ui, &mut chain, Stage::Delay);
                *delay = chain.echo();
                easing
            }
            _ => unreachable!(),
        };
        if scope == CommandScope::Timeline {
            curve_picker(ui, easing);
        }
        return;
    }
    ui.horizontal_wrapped(|ui| match &mut control.action {
        Action::Tempo(bpm) => {
            ui.label(crate::i18n::tr("템포"));
            ui.add(Number::new(bpm).range(10.0..=999.).suffix(" BPM"));
        }
        Action::Jump { target, times } => {
            ui.label(crate::i18n::tr("이동할 위치"));
            ui.add(
                Number::new(target)
                    .range(0.0..=f64::MAX)
                    .speed(0.025)
                    .max_decimals(6)
                    .suffix(crate::i18n::tr(" 박")),
            );
            ui.label(crate::i18n::tr("횟수"));
            ui.add(Number::new(times).suffix(crate::i18n::tr(" 회")));
        }
        Action::Mix {
            parameter, percent, ..
        } => {
            match parameter {
                MixParameter::MidiCc(cc) => {
                    ui.label(crate::i18n::tr("CC 번호"));
                    ui.add(Number::new(cc).range(0..=127));
                }
                MixParameter::KeyPressure(key) => {
                    ui.label(crate::i18n::tr("음 번호"));
                    ui.add(Number::new(key).range(0..=127));
                }
                _ => {}
            }
            ui.label(crate::i18n::tr("입력값"));
            let suffix = if *parameter == MixParameter::Technique {
                ""
            } else {
                "%"
            };
            ui.add(
                Number::new(percent)
                    .range(0.0..=parameter.max_percent())
                    .speed(0.25)
                    .suffix(suffix),
            );
        }
        Action::Ensemble { .. }
        | Action::Equalizer { .. }
        | Action::Compressor { .. }
        | Action::Delay { .. } => unreachable!(),
        Action::Position { position, .. } => {
            for (name, value, range, speed, suffix) in [
                (
                    crate::i18n::tr("방위각"),
                    &mut position.azimuth,
                    -180. ..=180.,
                    1.,
                    "°",
                ),
                (
                    crate::i18n::tr("거리"),
                    &mut position.distance,
                    0. ..=Position::MAX_DISTANCE,
                    0.01,
                    "",
                ),
                (
                    crate::i18n::tr("높이"),
                    &mut position.height,
                    -1. ..=1.,
                    0.01,
                    "",
                ),
            ] {
                let label = ui.label(name);
                ui.add(
                    Number::new(value)
                        .range(range)
                        .speed(speed)
                        .max_decimals(3)
                        .suffix(suffix),
                )
                .labelled_by(label.id);
            }
        }
    });
    if let Action::Mix {
        parameter, easing, ..
    } = &mut control.action
    {
        if scope == CommandScope::Timeline && parameter.continuous() {
            curve_picker(ui, easing);
        } else {
            *easing = Easing::Jump;
        }
    }
    if let Action::Position { easing, .. } = &mut control.action {
        curve_picker(ui, easing);
    }
}

#[derive(Clone, Copy)]
struct CommandDrag {
    sheet: egui::Id,
    index: usize,
}

fn cells(ui: &mut Ui, drag: Option<CommandDrag>, position: Option<&str>, kind: &str, value: &str) {
    let available = ui.available_width();
    ui.horizontal_top(|ui| {
        let (rect, handle) = ui.allocate_exact_size(
            egui::vec2(18., ui.spacing().interact_size.y),
            if drag.is_some() {
                egui::Sense::drag()
            } else {
                egui::Sense::hover()
            },
        );
        if let Some(payload) = drag {
            handle.dnd_set_drag_payload(payload);
            handle.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::DragValue,
                    true,
                    format!("명령 {} 순서 이동", payload.index + 1),
                )
            });
            let color = ui.style().interact(&handle).fg_stroke.color;
            for y in [-4., 0., 4.] {
                for x in [-2., 2.] {
                    ui.painter()
                        .circle_filled(rect.center() + egui::vec2(x, y), 1.2, color);
                }
            }
            handle.on_hover_text(if position.is_some() {
                "끌어서 순서를 바꿉니다. 다른 박에 놓으면 그 박으로 이동합니다."
            } else {
                "끌어서 시작 명령의 실행 순서를 바꿉니다."
            });
        }
        let columns = position
            .map(|label| (label, (available * 0.20).clamp(38., 80.)))
            .into_iter()
            .chain([(kind, (available * 0.29).clamp(54., 115.))]);
        for (label, width) in columns {
            ui.allocate_ui_with_layout(
                egui::vec2(width, 0.),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(width);
                    ui.add(egui::Label::new(label).selectable(false).wrap());
                },
            );
        }
        ui.add(egui::Label::new(value).selectable(false).wrap());
    });
}

impl Studio {
    pub(crate) fn timeline_command_menu(&mut self, ui: &mut Ui, channel: Option<usize>, beat: f64) {
        let track = channel.unwrap_or(self.track);
        if channel.is_none() {
            ui.label(format!("00  곡 제어 · {beat:.3}박"));
        }
        for action in kind_choices(track, self.p.bpm, self.p.tracks[track].position) {
            let targeted = action.targets().is_some();
            if !targeted && channel.is_some() {
                continue;
            }
            if matches!(action, Action::Position { .. }) {
                ui.label(format!(
                    "CH {:02} · {}",
                    track + 1,
                    self.p.tracks[track].name
                ));
            }
            if ui.button(format!("＋ {}", kind(&action))).clicked() {
                self.command_editor =
                    Some(CommandEditor::new(CommandScope::Timeline, beat, action));
                if targeted {
                    self.select_track(track);
                }
                ui.close();
            }
        }
    }

    pub fn command_table(&mut self, ui: &mut Ui, scope: CommandScope) {
        let track = self.track;
        let beat = if scope == CommandScope::Startup {
            0.
        } else {
            self.tr.beat
        };
        let editable = self.idle();
        let xyz = self.p.tracks[track].position;
        ui.add_enabled_ui(editable, |ui| {
            ui.horizontal_wrapped(|ui| {
                for action in kind_choices(track, self.p.bpm, xyz).take(8) {
                    if ui.button(format!("＋ {}", kind(&action))).clicked() {
                        self.command_editor = Some(CommandEditor::new(scope, beat, action));
                    }
                }
                ui.menu_button(crate::i18n::tr("＋ 다른 명령"), |ui| {
                    for action in kind_choices(track, self.p.bpm, xyz).skip(8) {
                        if ui.button(kind(&action)).clicked() {
                            self.command_editor = Some(CommandEditor::new(scope, beat, action));
                            ui.close();
                        }
                    }
                });
            })
        });
        let mut ids: Vec<_> = (0..scope.len(&self.p))
            .filter(|&id| {
                scope == CommandScope::Startup
                    || scope
                        .entry(&self.p, id)
                        .1
                        .targets()
                        .is_none_or(|tracks| tracks.contains(&track))
            })
            .collect();
        if scope == CommandScope::Timeline {
            ids.sort_by(|&a, &b| self.p.controls[a].beat.total_cmp(&self.p.controls[b].beat));
        }
        let page_id = ui.id().with(("command-table", scope, track));
        const ROWS: usize = 16;
        let last = ids.len().saturating_sub(1) / ROWS;
        let mut page = ui
            .data(|d| d.get_temp::<usize>(page_id))
            .unwrap_or(0)
            .min(last);
        let focus = ui.data_mut(|d| d.remove_temp::<usize>(scope.focus(track)));
        if let Some(focus) = focus
            && let Some(row) = ids.iter().position(|id| *id == focus)
        {
            page = row / ROWS;
        }
        let dragging = egui::DragAndDrop::payload::<CommandDrag>(ui.ctx())
            .filter(|drag| editable && drag.sheet == page_id);
        let table_start = ui.next_widget_position();
        if last > 0 {
            ui.horizontal_wrapped(|ui| {
                let prev = ui.add_enabled(page > 0, Button::new("◀"));
                ui.label(format!("{} / {}", page + 1, last + 1));
                let next = ui.add_enabled(page < last, Button::new("▶"));
                let turn = if page > 0 && prev.contains_pointer() {
                    -1
                } else if page < last && next.contains_pointer() {
                    1
                } else {
                    0
                };
                let timer = page_id.with("drag-page");
                if dragging.is_some() && turn != 0 {
                    let now = ui.input(|i| i.time);
                    let (direction, since) = ui
                        .data(|d| d.get_temp::<(i32, f64)>(timer))
                        .unwrap_or((0, now));
                    let since = if direction != turn { now } else { since };
                    let advance = now - since >= 0.55;
                    if advance {
                        page = page.saturating_add_signed(turn as isize);
                    }
                    ui.data_mut(|d| {
                        d.insert_temp(timer, (turn, if advance { now } else { since }))
                    });
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(80));
                } else {
                    ui.data_mut(|d| d.remove::<(i32, f64)>(timer));
                    if prev.clicked() {
                        page -= 1;
                    }
                    if next.clicked() {
                        page += 1;
                    }
                }
                if scope == CommandScope::Timeline
                    && ui.button(crate::i18n::tr("현재 위치")).clicked()
                {
                    page = ids
                        .partition_point(|&id| self.p.controls[id].beat < beat)
                        .min(ids.len() - 1)
                        / ROWS;
                }
            });
        }
        ui.data_mut(|d| d.insert_temp(page_id, page));
        egui::Frame::NONE
            .inner_margin(egui::Margin::symmetric(6, 2))
            .show(ui, |ui| {
                cells(
                    ui,
                    None,
                    (scope == CommandScope::Timeline).then_some(crate::i18n::tr("위치")),
                    crate::i18n::tr("종류"),
                    crate::i18n::tr("입력값"),
                )
            });
        ui.separator();
        let mut drop_at = None;
        for &id in ids.iter().skip(page * ROWS).take(ROWS) {
            let (at, action) = scope.entry(&self.p, id);
            let position = (scope == CommandScope::Timeline).then(|| format!("{at}박"));
            let summary = value(action);
            let row = ui
                .push_id(id, |ui| {
                    let moving = dragging.as_ref().is_some_and(|drag| drag.index == id);
                    list_row(ui, moving, editable, |ui| {
                        cells(
                            ui,
                            editable.then_some(CommandDrag {
                                sheet: page_id,
                                index: id,
                            }),
                            position.as_deref(),
                            kind(action),
                            &summary,
                        )
                    })
                })
                .inner;
            if focus == Some(id) {
                row.scroll_to_me(None);
            }
            row.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Button,
                    editable,
                    format!(
                        "{}{} · {summary}",
                        position
                            .as_ref()
                            .map(|s| format!("{s} · "))
                            .unwrap_or_default(),
                        kind(action)
                    ),
                )
            });
            if let Some(drag) = dragging.as_ref()
                && drag.index != id
                && ui.rect_contains_pointer(row.rect)
                && let Some(point) = ui.input(|i| i.pointer.interact_pos())
            {
                let after = point.y >= row.rect.center().y;
                let y = if after {
                    row.rect.bottom()
                } else {
                    row.rect.top()
                };
                ui.painter().hline(
                    row.rect.x_range(),
                    y,
                    (2., ui.visuals().selection.stroke.color),
                );
                if ui.input(|i| i.pointer.primary_released()) {
                    drop_at = Some((drag.index, id, after));
                    egui::DragAndDrop::take_payload::<CommandDrag>(ui.ctx());
                }
            }
            if editable
                && dragging.is_none()
                && row.clicked()
                && row
                    .interact_pointer_pos()
                    .is_none_or(|point| point.x > row.rect.left() + 24.)
            {
                self.command_editor = Some(CommandEditor::edit(scope, &self.p, id));
            }
        }
        // 긴 시트에서는 손잡이를 잡은 채 보이는 영역의 가장자리로 스크롤한다.
        if dragging.is_some()
            && ui.input(|i| i.pointer.primary_down())
            && let Some(pointer) = ui.input(|i| i.pointer.interact_pos())
        {
            let sheet = egui::Rect::from_min_max(
                table_start,
                egui::pos2(ui.max_rect().right(), ui.cursor().top()),
            );
            let visible = sheet.intersect(ui.clip_rect());
            if visible.contains(pointer) {
                let edge = 20.;
                let target = if sheet.top() < visible.top() && pointer.y < visible.top() + edge {
                    Some((visible.top() - 4.).max(sheet.top()))
                } else if sheet.bottom() > visible.bottom() && pointer.y > visible.bottom() - edge {
                    Some((visible.bottom() + 4.).min(sheet.bottom()))
                } else {
                    None
                };
                if let Some(y) = target {
                    // 가사처럼 뒤이어 그리는 다른 스크롤 영역이 입력을 소비하지 않도록 목표 좌표를 지정한다.
                    ui.scroll_to_rect_animation(
                        egui::Rect::from_center_size(egui::pos2(pointer.x, y), egui::Vec2::ZERO),
                        None,
                        egui::style::ScrollAnimation::none(),
                    );
                    ui.ctx().request_repaint();
                }
            }
        }
        if let Some((source, target, after)) = drop_at
            && let Some(moved) = scope.reorder(&mut self.p, source, target, after)
        {
            ui.data_mut(|d| d.insert_temp(scope.focus(track), moved));
            self.song_timing_changed();
            if scope == CommandScope::Timeline {
                self.clear_note_selection();
            }
            self.history.mark("곡 제어 순서 변경", None);
            self.dirty = true;
        }
    }

    pub fn command_dialog(&mut self, ui: &Ui) {
        let Some(editor) = &mut self.command_editor else {
            return;
        };
        let scope = editor.scope;
        let mut close = false;
        let mut changed = false;
        let dismiss = crate::dialogs::modal(ui.ctx(), "conductor-command-editor", |ui| {
            ui.set_min_width(245.);
            if let Some((id, draft)) = &mut editor.draft {
                if draft.action.is_effect()
                    || matches!(
                        draft.action,
                        Action::Position { .. } | Action::Ensemble { .. }
                    )
                {
                    ui.set_width(382.);
                }
                ui.heading(if id.is_some() {
                    "곡 제어 명령 편집"
                } else {
                    "곡 제어 명령 추가"
                });
                let dialog = ui.layer_id();
                egui::ComboBox::from_label(crate::i18n::tr("종류"))
                    .selected_text(kind(&draft.action))
                    .show_ui(ui, |ui| {
                        if dialog.order == ui.layer_id().order {
                            ui.ctx().set_sublayer(dialog, ui.layer_id());
                        }
                        for mut choice in
                            kind_choices(self.track, self.p.bpm, self.p.tracks[self.track].position)
                        {
                            let same = kind(&choice) == kind(&draft.action);
                            if ui.selectable_label(same, kind(&choice)).clicked() && !same {
                                if let (Some(old), Some(tracks)) =
                                    (draft.action.targets(), choice.targets_mut())
                                {
                                    *tracks = old.to_vec();
                                }
                                draft.action = choice;
                            }
                        }
                    });
                let field_scope = (scope, *id, kind(&draft.action));
                if matches!(draft.action, Action::Ensemble { .. }) {
                    let height = (ui.ctx().content_rect().height() - 260.).max(100.);
                    egui::ScrollArea::vertical()
                        .id_salt("ensemble-fields")
                        .max_height(height)
                        .show(ui, |ui| {
                            ui.push_id(field_scope, |ui| fields(ui, scope, draft))
                        });
                } else {
                    ui.push_id(field_scope, |ui| fields(ui, scope, draft));
                }
                if scope == CommandScope::Startup {
                    let last = self.p.song_info.initial_controls.len() + usize::from(id.is_none());
                    let order = editor
                        .startup_order
                        .get_or_insert_with(|| id.map_or(last, |i| i + 1));
                    ui.horizontal(|ui| {
                        ui.label(crate::i18n::tr("실행 순서"));
                        ui.add(Number::new(order).range(1..=last));
                        ui.label(format!("/ {last}"));
                    });
                }
                let compact_targets = matches!(draft.action, Action::Ensemble { .. });
                if let Some(tracks) = draft.action.targets_mut() {
                    ui.label(format!("대상 채널 · {}개 선택", tracks.len()));
                    egui::ScrollArea::vertical()
                        .id_salt("mix-targets")
                        .max_height(if compact_targets { 75. } else { 150. })
                        .show(ui, |ui| {
                            for (i, channel) in self.p.tracks.iter().enumerate() {
                                let mut selected = tracks.contains(&i);
                                if ui
                                    .checkbox(
                                        &mut selected,
                                        format!("{:02} · {}", i + 1, channel.name),
                                    )
                                    .changed()
                                {
                                    if selected {
                                        tracks.push(i);
                                        tracks.sort_unstable();
                                    } else {
                                        tracks.retain(|&t| t != i);
                                    }
                                }
                            }
                        });
                }
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            draft.action.valid(self.p.tracks.len()),
                            Button::new(crate::i18n::tr("적용")),
                        )
                        .clicked()
                    {
                        let index = scope.save(
                            &mut self.p,
                            *id,
                            draft.clone(),
                            editor.startup_order.map(|n| n - 1),
                        );
                        ui.data_mut(|d| d.insert_temp(scope.focus(self.track), index));
                        changed = true;
                        close = true;
                    }
                    if ui.button(crate::i18n::tr("취소")).clicked() {
                        close = true;
                    }
                    if let Some(index) = *id
                        && ui.button(crate::i18n::tr("삭제")).clicked()
                    {
                        scope.remove(&mut self.p, index);
                        changed = true;
                        close = true;
                    }
                });
                if editor.choices.len() > 1
                    && ui.small_button(crate::i18n::tr("명령 목록으로")).clicked()
                {
                    editor.draft = None;
                }
            } else {
                ui.heading(format!("명령 선택 · {}개", editor.choices.len()));
                egui::ScrollArea::vertical()
                    .max_height(260.)
                    .show(ui, |ui| {
                        for &i in &editor.choices {
                            let c = &self.p.controls[i];
                            if ui.button(command_label(c)).clicked() {
                                editor.draft = Some((Some(i), c.clone()));
                            }
                        }
                    });
                if ui.button(crate::i18n::tr("닫기")).clicked() {
                    close = true;
                }
            }
        });
        if changed {
            if scope == CommandScope::Timeline {
                self.clear_note_selection();
            }
            self.song_timing_changed();
            self.history.mark("곡 제어 명령 편집", None);
            self.dirty = true;
        }
        if close || dismiss {
            self.command_editor = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_never_wraps_or_takes_more_than_the_remaining_pixels() {
        assert_eq!(preview_width(7.99, 1.), None);
        assert_eq!(preview_width(8., 1.), Some(8.));
        assert_eq!(preview_width(4., 2.), Some(4.));
        assert_eq!(preview_width(43., 1.), Some(43.));
        assert_eq!(preview_width(900., 1.), Some(112.));
    }

    #[test]
    fn preview_uses_playback_curves_and_holds_both_endpoints() {
        for curve in Easing::ALL {
            assert_eq!(preview_amount(curve, 0.1), 0.);
            assert_eq!(preview_amount(curve, 1.6), 1.);
            assert_eq!(preview_amount(curve, 2.), 0.);
            for i in 1..100 {
                let t = i as f64 / 100.;
                assert_eq!(
                    preview_amount(curve, 0.12 + 1.4 * t),
                    curve.amount(t as f32)
                );
            }
        }
        assert_eq!(preview_amount(Easing::Jump, 1.51), 0.);
        assert!(preview_amount(Easing::Elastic, 0.29) > 1.);
    }

    #[test]
    fn dragging_preserves_unmoved_commands_and_resolves_time_ties_in_sheet_order() {
        let mut p = Project::studio();
        p.song_info.initial_controls =
            vec![Action::Tempo(80.), Action::Tempo(90.), Action::Tempo(100.)];
        assert_eq!(CommandScope::Startup.reorder(&mut p, 0, 2, true), Some(2));
        assert_eq!(CommandScope::Startup.reorder(&mut p, 2, 0, false), Some(0));
        assert_eq!(p.song_info.initial_controls[0], Action::Tempo(80.));
        assert_eq!(CommandScope::Startup.reorder(&mut p, 0, 1, false), None);
        p.controls = vec![
            Control {
                beat: 4.,
                action: Action::Tempo(90.),
            },
            Control {
                beat: 1.,
                action: mix_action(1, MixParameter::Pan),
            },
            Control {
                beat: 4.,
                action: Action::Tempo(70.),
            },
            Control {
                beat: 8.,
                action: Action::Tempo(120.),
            },
        ];
        assert_eq!(CommandScope::Timeline.reorder(&mut p, 3, 0, true), Some(1));
        assert_eq!(
            p.controls
                .iter()
                .filter(|c| c.beat == 4.)
                .map(|c| c.action.clone())
                .collect::<Vec<_>>(),
            [Action::Tempo(90.), Action::Tempo(120.), Action::Tempo(70.)]
        );
        assert_eq!(p.controls[2].beat, 1.);
        assert_eq!(CommandScope::Timeline.reorder(&mut p, 2, 1, true), Some(2));
        assert_eq!(p.controls[2].beat, 4.);
    }

    #[test]
    fn startup_and_timeline_drafts_commit_only_to_their_own_rows() {
        let mut p = Project::studio();
        p.song_info.initial_controls = vec![Action::Tempo(64.), Action::Tempo(80.)];
        p.controls = vec![Control {
            beat: 5.,
            action: Action::Jump {
                target: 2.,
                times: 3,
            },
        }];
        let pending = CommandEditor::new(CommandScope::Timeline, 7., Action::Tempo(92.));
        assert_eq!(p.controls.len(), 1);
        let (id, control) = pending.draft.unwrap();
        assert_eq!(pending.scope.save(&mut p, id, control, None), 1);
        let mut edited = CommandEditor::edit(CommandScope::Startup, &p, 1);
        let (id, control) = edited.draft.as_mut().unwrap();
        assert_eq!(control.beat, 0.);
        control.action = mix_action(0, MixParameter::MidiCc(18));
        assert_eq!(p.song_info.initial_controls[1], Action::Tempo(80.));
        edited.scope.save(&mut p, *id, control.clone(), Some(0));
        assert!(matches!(
            p.song_info.initial_controls.as_slice(),
            [
                Action::Mix {
                    parameter: MixParameter::MidiCc(18),
                    ..
                },
                Action::Tempo(64.)
            ]
        ));
        let picker = CommandEditor::pick(vec![0, 1], &p);
        assert!(picker.draft.is_none());
        CommandScope::Timeline.remove(&mut p, 0);
        assert_eq!(p.controls[0].beat, 7.);
        CommandScope::Startup.remove(&mut p, 0);
        assert_eq!(p.song_info.initial_controls.len(), 1);
    }
}
