//! 믹서의 선택 상태만 화면에 둔다. 실제 경로와 자동화는 AMM 및 편집 이력과 공유한다.
use crate::formula_input::Number;
use crate::{
    app::Studio,
    project::{Action, Control, MixParameter as Param},
    ui_theme::Palette,
};
use amm_runtime::{
    fx::{self, Chain, Group, Insert, Stage},
    spatial::Easing,
};
use eframe::egui::{self, ComboBox, Ui, pos2, vec2};

#[derive(Default, Clone, Copy, PartialEq, Debug, Hash)]
enum Target {
    #[default]
    Track,
    Group(usize),
    Return(usize),
    Master,
}
pub struct State {
    pub(crate) report: Option<crate::analysis::Report>,
    pub(crate) target_lufs: f64,
    pub(crate) ceiling: f64,
    pub(crate) spectrum: Option<amm_runtime::monitor::Spectrum<2048>>,
    target: Target,
    param: Param,
    curve: Easing,
    selected: Option<usize>,
    cc: u8,
}
impl Default for State {
    fn default() -> Self {
        Self {
            target: Target::Track,
            report: None,
            target_lufs: -14.,
            ceiling: -1.,
            spectrum: None,
            param: Param::Volume,
            curve: Easing::Linear,
            selected: None,
            cc: 1,
        }
    }
}
fn meter(ui: &mut Ui, levels: [f32; 2]) {
    let p = Palette::of(ui);
    let (r, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 9.), egui::Sense::hover());
    let db = |v: f32| 20. * v.max(1e-6).log10();
    let x = |v: f32| r.left() + r.width() * ((db(v) + 60.) / 66.).clamp(0., 1.);
    ui.painter().rect_filled(r, 3., p.background);
    for (v, c) in [(levels[0], p.selected), (levels[1], p.accent)] {
        let mut a = r;
        a.max.x = x(v);
        ui.painter().rect_filled(a, 2., c);
    }
    ui.painter().vline(x(1.), r.y_range(), (1., p.warning));
    ui.painter().vline(
        x(levels[0]),
        r.y_range(),
        (2., if levels[0] >= 1. { p.error } else { p.accent }),
    );
    response.on_hover_text(format!(
        "피크 {:.1} dBFS  ·  RMS {:.1} dBFS",
        db(levels[0]),
        db(levels[1])
    ));
}
impl Studio {
    pub fn console_ui(&mut self, ui: &mut Ui) {
        let n = self.p.tracks.len();
        let setup = &self.p.song_info.console;
        if matches!(self.console.target,Target::Group(i) if i>=setup.groups.len()) {
            self.console.target = Target::Track
        }
        let mut add_group = false;
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(
                &mut self.console.target,
                Target::Master,
                crate::i18n::tr("마스터"),
            );
            for (i, label) in ["리턴 A", "리턴 B", "리턴 C", "리턴 D · IR"]
                .into_iter()
                .enumerate()
            {
                ui.selectable_value(
                    &mut self.console.target,
                    Target::Return(i),
                    crate::i18n::tr(label),
                );
            }
            for (i, g) in setup.groups.iter().enumerate() {
                if ui
                    .selectable_label(self.console.target == Target::Group(i), &g.name)
                    .clicked()
                {
                    self.console.target = Target::Group(i);
                }
            }
            if ui
                .add_enabled(
                    setup.groups.len() < 64,
                    egui::Button::new(crate::i18n::tr("＋ 그룹")),
                )
                .clicked()
            {
                add_group = true;
            }
        });
        if add_group {
            let id = setup.groups.len();
            self.p.song_info.console.groups.push(Group {
                graph: Default::default(),
                name: format!("그룹 {}", id + 1),
                level: 1.,
                inserts: vec![],
                curves: vec![],
            });
            self.console.target = Target::Group(id);
            self.refresh_console();
        }
        let mut levels = false;
        let mut selected = None;
        egui::ScrollArea::horizontal()
            .id_salt("strips")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (i, track) in self.p.tracks.iter_mut().enumerate() {
                        let pal = Palette::of(ui);
                        let active = self.console.target == Target::Track && self.track == i;
                        let fill = if active { pal.selected } else { pal.control };
                        ui.push_id(i, |ui| {
                            egui::Frame::new()
                                .inner_margin(9)
                                .corner_radius(6)
                                .fill(fill)
                                .show(ui, |ui| {
                                    ui.vertical(|ui| {
                                        ui.set_width(151.);
                                        if ui
                                            .add_sized(
                                                [151., 24.],
                                                egui::Button::new(format!(
                                                    "{:02}  {}",
                                                    i + 1,
                                                    track.name
                                                ))
                                                .truncate()
                                                .frame(false),
                                            )
                                            .on_hover_text(&track.name)
                                            .clicked()
                                        {
                                            selected = Some(i);
                                        }
                                        meter(ui, self.audio.meters.read(i));
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().slider_width = 87.;
                                            let volume=crate::volume_slider::show(ui,&mut track.volume);
                                            self.shortcuts.learn_menu(&volume,crate::app::shortcuts::midi::Action::Volume,i+1);
                                            levels |= volume.changed();
                                            levels |= ui
                                                .add(
                                                    Number::new(&mut track.volume)
                                                        .range(0..=200)
                                                        .suffix("%"),
                                                )
                                                .changed();
                                        });
                                        ui.horizontal(|ui| {
                                            let p=crate::project::MixParameter::Pan;
                                            let mut pan=self.tr.live_value(i,p);
                                            ui.spacing_mut().slider_width=87.;
                                            let response=ui.add(egui::Slider::new(&mut pan,0.0..=100.).show_value(false).text(crate::i18n::tr("패닝")));
                                            self.shortcuts.learn_menu(&response,crate::app::shortcuts::midi::Action::Pan,i+1);
                                            if response.changed(){self.tr.controller(i,p,pan,&self.audio.tx);}
                                            response.on_hover_text(format!("패닝 {pan:.1}% · 가운데 50% · 녹음 중에는 곡 제어로 기록"));
                                        });
                                        ui.horizontal_wrapped(|ui| {
                                            use crate::app::shortcuts::midi::Action as Midi;
                                            let mute=ui.toggle_value(&mut track.mute,crate::i18n::tr("음소거"));
                                            let solo=ui.toggle_value(&mut track.solo,crate::i18n::tr("솔로"));
                                            self.shortcuts.learn_menu(&mute,Midi::Mute,i+1);
                                            self.shortcuts.learn_menu(&solo,Midi::Solo,i+1);
                                            levels |= mute.changed() || solo.changed();
                                            if ui.button("FX").clicked() {
                                                self.effects_target = Some(i + 1);
                                            }
                                        });
                                    });
                                })
                        });
                    }
                });
            });
        if let Some(i) = selected {
            self.select_track(i);
            self.console.target = Target::Track;
            self.console.selected = None;
        }
        if levels {
            self.history.mark("믹서 음량", None);
            self.dirty = true;
            self.audio.sync_channels(&self.p);
        }
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt(("selected-mix", self.console.target, self.track))
            .auto_shrink([false, false])
            .show(ui, |ui| self.route_editor(ui, n));
        if self.tr.playing {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(32));
        }
    }
    fn route_editor(&mut self, ui: &mut Ui, n: usize) {
        ui.set_min_width(ui.available_width());
        let mut setup = self.p.song_info.console.clone();
        let id = self.track;
        let mut route = setup.tracks.get(id).cloned().unwrap_or_default();
        let mut remove = None;
        match self.console.target {
            Target::Track => {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(format!("{:02}  {}", id + 1, self.p.tracks[id].name));
                    ui.label(crate::i18n::tr("출력"));
                    let group_label = route
                        .group
                        .and_then(|i| setup.groups.get(i))
                        .map_or(crate::i18n::tr("마스터"), |g| &g.name);
                    ComboBox::from_id_salt("group")
                        .width(114.)
                        .truncate()
                        .selected_text(group_label)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut route.group, None, crate::i18n::tr("마스터"));
                            for (i, g) in setup.groups.iter().enumerate() {
                                ui.selectable_value(&mut route.group, Some(i), &g.name);
                            }
                        });
                    ui.label(crate::i18n::tr("센드"));
                    for (i, level) in std::iter::once(&mut route.send)
                        .chain(&mut route.sends)
                        .enumerate()
                    {
                        let mut pct = *level * 100.;
                        if ui
                            .add(
                                Number::new(&mut pct)
                                    .derived(format!("{} * 100", *level), 0.00002)
                                    .range(0.0..=100.)
                                    .prefix(["A ", "B ", "C ", "D "][i])
                                    .suffix("%"),
                            )
                            .on_hover_text(crate::i18n::tr(
                                "빈 리턴의 첫 전송에는 리버브가 추가됩니다.",
                            ))
                            .changed()
                        {
                            *level = pct / 100.;
                            let list = if i == 0 {
                                &mut setup.aux
                            } else {
                                &mut setup.extra[i - 1]
                            };
                            if pct > 0. && list.is_empty() && !(i == 3 && setup.impulse.is_some()) {
                                list.push(Insert::Room {
                                    decay: 1.8,
                                    wet: 1.,
                                });
                            }
                        }
                    }
                    ui.label(crate::i18n::tr("사이드체인"))
                        .on_hover_text(crate::i18n::tr("컴프레서에 사용할 검출 신호"));
                    let key_label = route
                        .sidechain
                        .and_then(|k| self.p.tracks.get(k))
                        .map_or(crate::i18n::tr("자체 신호"), |t| t.name.as_str());
                    ComboBox::from_id_salt("detector")
                        .width(135.)
                        .truncate()
                        .selected_text(key_label)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut route.sidechain,
                                None,
                                crate::i18n::tr("자체 신호"),
                            );
                            for (k, t) in self.p.tracks.iter().enumerate() {
                                if k != id {
                                    ui.selectable_value(
                                        &mut route.sidechain,
                                        Some(k),
                                        format!("{:02} {}", k + 1, t.name),
                                    );
                                }
                            }
                        });
                });
                self.automation(ui, None);
                inserts(
                    ui,
                    self.audio.rate,
                    &mut route.inserts,
                    &mut route.graph,
                    Some((&mut route.curves, self.tr.beat)),
                );
                if route != setup.tracks.get(id).cloned().unwrap_or_default() {
                    if setup.tracks.len() <= id {
                        setup.tracks.resize(id + 1, Default::default());
                    }
                    setup.tracks[id] = route;
                    while setup.tracks.last() == Some(&fx::Route::default()) {
                        setup.tracks.pop();
                    }
                }
            }
            Target::Group(i) => {
                let group = &mut setup.groups[i];
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut group.name)
                            .char_limit(64)
                            .desired_width(170.),
                    );
                    ui.add(
                        Number::slider(&mut group.level, 0.0..=2.)
                            .text(crate::i18n::tr("그룹 음량")),
                    );
                    if ui
                        .button("그룹 해제")
                        .on_hover_text(crate::i18n::tr("소속 채널을 마스터에 직접 연결합니다"))
                        .clicked()
                    {
                        remove = Some(i);
                    }
                });
                meter(ui, self.audio.meters.read(n + i));
                ui.weak(format!(
                    "{}개 채널의 합산 신호",
                    setup.tracks.iter().filter(|r| r.group == Some(i)).count()
                ));
                inserts(
                    ui,
                    self.audio.rate,
                    &mut group.inserts,
                    &mut group.graph,
                    Some((&mut group.curves, self.tr.beat)),
                );
            }
            Target::Return(k) => {
                if k == 3 {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(crate::i18n::tr("컨볼루션 IR"));
                        ComboBox::from_id_salt("ir")
                            .width(195.)
                            .truncate()
                            .selected_text(
                                setup
                                    .impulse
                                    .and_then(|i| self.p.patches.get(i))
                                    .map_or("사용 안 함", |p| p.name.as_str()),
                            )
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut setup.impulse,
                                    None,
                                    crate::i18n::tr("사용 안 함"),
                                );
                                for (i, p) in self.p.patches.iter().enumerate() {
                                    ui.selectable_value(&mut setup.impulse, Some(i), &p.name);
                                }
                            });
                        ui.weak(crate::i18n::paragraph(
                            ui,
                            "음원 시작부터 최대 2초 · 효과음 지연 256프레임",
                        ));
                    });
                }
                ui.weak(crate::i18n::paragraph(
                    ui,
                    "채널별 전송 신호를 합산합니다. 효과와 IR이 모두 없으면 꺼집니다.",
                ));
                meter(ui, self.audio.meters.read(n + setup.groups.len() + k));
                inserts(
                    ui,
                    self.audio.rate,
                    if k == 0 {
                        &mut setup.aux
                    } else {
                        &mut setup.extra[k - 1]
                    },
                    &mut setup.return_graphs[k],
                    Some((&mut setup.return_curves[k], self.tr.beat)),
                );
            }
            Target::Master => {
                meter(ui, self.audio.meters.read(n + 68));
                crate::analysis::show(self, ui, &mut setup);
                if ui.button(crate::i18n::tr("마스터 기본 체인…")).clicked() {
                    self.effects_target = Some(0);
                }
                inserts(
                    ui,
                    self.audio.rate,
                    &mut setup.master,
                    &mut setup.master_graph,
                    Some((&mut setup.master_curves, self.tr.beat)),
                );
            }
        }
        if let Some(i) = remove {
            setup.remove_group(i);
            self.console.target = Target::Track;
        }
        if setup != self.p.song_info.console {
            if setup.valid(n) {
                self.p.song_info.console = setup;
                self.refresh_console();
            } else {
                self.status =
                    crate::app::Status::Error("추가 효과의 지연 버퍼 한도를 초과합니다".into());
            }
        }
    }
    fn refresh_console(&mut self) {
        self.history.mark("믹서 경로와 효과", None);
        self.dirty = true;
        if let Some(layout) = self.audio.layout {
            let rack =
                fx::Rack::monitored(&self.p, self.audio.rate, layout, self.audio.monitoring());
            let _ = self
                .audio
                .tx
                .send(crate::audio::Sound::UpdateEffects(Box::new(rack)));
        }
    }
    pub(crate) fn automation(&mut self, ui: &mut Ui, range: Option<(f64, f64, f64)>) {
        let s = &mut self.console;
        let before = s.curve;
        ui.horizontal_wrapped(|ui| {
            ui.strong(crate::i18n::tr("자동화"));
            ComboBox::from_id_salt("lane")
                .width(108.)
                .selected_text(crate::i18n::tr(s.param.label()))
                .show_ui(ui, |ui| {
                    for p in [
                        Param::Volume,
                        Param::Pan,
                        Param::NoteVolume,
                        Param::Expression,
                        Param::Bend,
                        Param::Dynamics,
                        Param::Wheel,
                        Param::Brightness,
                        Param::Pressure,
                        Param::MidiCc(s.cc),
                    ] {
                        if ui
                            .selectable_value(&mut s.param, p, crate::i18n::tr(p.label()))
                            .changed()
                        {
                            s.selected = None;
                        }
                    }
                });
            if let Param::MidiCc(_) = s.param
                && ui.add(Number::new(&mut s.cc).range(0..=119)).changed()
            {
                s.param = Param::MidiCc(s.cc);
                s.selected = None;
            }
            if s.param.continuous() {
                crate::command_ui::curve_picker(ui, &mut s.curve);
            }
        });
        let track = self.track;
        let max = s.param.max_percent();
        // 믹서 전체 곡과 편곡의 확대 구간이 동일한 제어점과 보간 계산을 사용한다.
        let (start, span, snap) = range.unwrap_or_else(|| (0., self.p.playback_end().max(4.), 0.));
        let (rect, res) = ui.allocate_exact_size(
            vec2(ui.available_width(), 112.),
            egui::Sense::click_and_drag(),
        );
        let pal = Palette::of(ui);
        let paint = ui.painter_at(rect);
        paint.rect_filled(rect, 5., pal.background);
        let r = rect.shrink2(vec2(10., 9.));
        let point = |beat: f64, v: f32| {
            pos2(
                r.left() + r.width() * ((beat - start) / span) as f32,
                r.bottom() - r.height() * v / max,
            )
        };
        for i in 0..=8 {
            paint.vline(
                r.left() + i as f32 * r.width() / 8.,
                r.y_range(),
                (1., pal.line),
            );
        }
        for i in 0..=4 {
            paint.hline(
                r.x_range(),
                r.bottom() - r.height() * i as f32 / 4.,
                (1., pal.line),
            );
        }
        let curve = fx::Curve::new(&self.p, track, s.param);
        if let Some(pos) = res.hover_pos() {
            let (b, v) = key_at(pos, r, start, span, snap, max);
            let pt = point(b, v);
            paint.vline(pt.x, r.y_range(), (1., pal.muted));
            paint.circle_stroke(pt, 4., (1., pal.accent));
            res.clone()
                .on_hover_text(format!("{b:.3} {} · {v:.1}%", crate::i18n::tr("박")));
        }
        let path = (0..=384)
            .map(|j| {
                let b = start + j as f64 / 384. * span;
                point(b, curve.value(b))
            })
            .collect();
        paint.add(egui::Shape::line(path, (1.8, pal.accent)));
        paint.vline(point(self.tr.beat, 0.).x, r.y_range(), (1., pal.warning));
        let mut closest = None;
        let mut distance = 10.;
        let mut valid = false;
        for (i, c) in self.p.controls.iter().enumerate() {
            if let Action::Mix {
                tracks,
                parameter,
                percent,
                ..
            } = &c.action
                && *parameter == s.param
                && tracks.contains(&track)
            {
                if c.beat < start || c.beat > start + span {
                    continue;
                }
                let p = point(c.beat, *percent);
                let active = s.selected == Some(i);
                valid |= active;
                paint.circle_filled(
                    p,
                    if active { 5. } else { 3.5 },
                    if active { pal.warning } else { pal.accent },
                );
                if let Some(pos) = res.interact_pointer_pos() {
                    let d = pos.distance(p);
                    if d < distance {
                        distance = d;
                        closest = Some(i);
                    }
                }
            }
        }
        if !valid {
            s.selected = None;
        }
        let mut changed = false;
        if !self.tr.playing {
            let key = |p| key_at(p, r, start, span, snap, max);
            if res.drag_started() {
                s.selected = ui.input(|i| i.pointer.press_origin()).and_then(|origin| {
                    self.p
                        .controls
                        .iter()
                        .enumerate()
                        .find_map(|(i, c)| match &c.action {
                            Action::Mix {
                                parameter,
                                percent,
                                tracks,
                                ..
                            } if *parameter == s.param
                                && tracks.contains(&track)
                                && (start..=start + span).contains(&c.beat)
                                && point(c.beat, *percent).distance(origin) < 10. =>
                            {
                                Some(i)
                            }
                            _ => None,
                        })
                });
            }
            if res.clicked()
                && let Some(p) = res.interact_pointer_pos()
            {
                s.selected = closest;
                if let Some(i) = closest
                    && let Action::Mix { easing, .. } = self.p.controls[i].action
                {
                    s.curve = easing;
                } else {
                    let (beat, percent) = key(p);
                    self.p.controls.push(Control {
                        beat,
                        action: Action::Mix {
                            tracks: vec![track],
                            parameter: s.param,
                            percent,
                            easing: if s.param.continuous() {
                                s.curve
                            } else {
                                Easing::Jump
                            },
                        },
                    });
                    s.selected = Some(self.p.controls.len() - 1);
                    changed = true;
                }
            }
        }
        if let Some(i) = s.selected {
            let c = &mut self.p.controls[i];
            let mut delete = false;
            ui.add_enabled_ui(!self.tr.playing, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if let Action::Mix {
                        tracks,
                        percent,
                        easing,
                        ..
                    } = &mut c.action
                    {
                        if res.drag_started() {
                            s.curve = *easing;
                        }
                        if (res.dragged() || res.drag_stopped())
                            && !self.tr.playing
                            && let Some(p) = res.interact_pointer_pos()
                        {
                            (c.beat, *percent) = key_at(p, r, start, span, snap, max);
                            changed = true;
                        }
                        changed |= ui
                            .add(
                                Number::new(&mut c.beat)
                                    .range(0.0..=1e7)
                                    .speed(0.01)
                                    .suffix(crate::i18n::tr(" 박")),
                            )
                            .changed();
                        changed |= ui
                            .add(Number::new(percent).range(0.0..=max).speed(0.2).suffix("%"))
                            .changed();
                        if s.param.continuous()
                            && before != s.curve
                            && *easing != s.curve
                            && !self.tr.playing
                            && !res.dragged()
                        {
                            *easing = s.curve;
                            changed = true;
                        }
                        if tracks.len() > 1 {
                            ui.colored_label(pal.warning, format!("{}개 채널 공유", tracks.len()));
                        }
                        delete = ui.button(crate::i18n::tr("점 삭제")).clicked();
                        if ui.button(crate::i18n::tr("선택 해제")).clicked() {
                            s.selected = None;
                        }
                    }
                })
            });
            if delete {
                self.p.controls.remove(i);
                s.selected = None;
                changed = true;
            }
        } else {
            ui.weak(crate::i18n::paragraph(
                ui,
                "빈 곳 클릭으로 점 추가  ·  점을 끌어 박과 값 변경  ·  선택한 변화 방식으로 도착",
            ));
        }
        if changed || res.drag_stopped() {
            if !res.dragged() {
                let mut tagged = self.p.controls.drain(..).enumerate().collect::<Vec<_>>();
                tagged.sort_by(|a, b| a.1.beat.total_cmp(&b.1.beat));
                s.selected = tagged.iter().position(|(i, _)| Some(*i) == s.selected);
                self.p.controls.extend(tagged.into_iter().map(|(_, c)| c));
            }
            self.history.mark("곡선 자동화", None);
            self.dirty = true;
        }
    }
}
fn key_at(p: egui::Pos2, r: egui::Rect, start: f64, span: f64, snap: f64, max: f32) -> (f64, f32) {
    (
        {
            let offset = ((p.x - r.left()) / r.width()).clamp(0., 1.) as f64 * span;
            start
                + if snap > 0. {
                    ((offset / snap).round() * snap).min(span)
                } else {
                    offset
                }
        },
        ((r.bottom() - p.y) / r.height()).clamp(0., 1.) * max,
    )
}
#[test]
fn automation_snap_is_relative_to_visible_range() {
    let r = egui::Rect::from_min_size(pos2(10., 20.), vec2(100., 100.));
    assert_eq!(
        key_at(pos2(43., 45.), r, 8.125, 4., 0.25, 200.),
        (9.375, 150.)
    );
    assert_eq!(
        key_at(pos2(130., 0.), r, 8.125, 4., 0.25, 200.),
        (12.125, 200.)
    );
    assert_eq!(
        key_at(pos2(-1., 130.), r, 8.125, 4., 0.25, 200.),
        (8.125, 0.)
    );
}
pub(crate) fn label(s: Insert) -> &'static str {
    use Insert::*;
    crate::i18n::tr(match s {
        Peak { .. } => "파라메트릭 EQ",
        LowPass(_) => "로우패스",
        HighPass(_) => "하이패스",
        Compressor(_) => "컴프레서",
        Multiband(_) => "멀티밴드 컴프레서",
        Gain(_) => "게인",
        Delay(_) => "딜레이",
        Room { .. } => "리버브",
        Chorus(_) => "코러스",
        Flanger(_) => "플랜저",
        Width(_) => "스테레오 폭",
        Saturation(_) => "새추레이션",
        Gate(_) => "노이즈 게이트",
        Limit(_) => "피크 제한",
        Crush(_) => "비트크러셔",
    })
}
fn inserts(
    ui: &mut Ui,
    rate: u32,
    list: &mut Vec<Insert>,
    graph: &mut fx::Graph,
    mut automation: Option<(&mut Vec<Vec<fx::InsertPoint>>, f64)>,
) {
    use Insert::*;
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.strong(crate::i18n::tr("추가 효과"));
        ui.weak(format!("{} / 32", list.len()));
        if let Some((curves, _)) = automation.as_mut() {
            crate::presets::effects(ui, list, curves, graph);
        }
        ui.add_enabled_ui(list.len() < 32, |ui| {
            ui.menu_button(crate::i18n::tr("＋ 효과 추가"), |ui| {
                let c = Chain {
                    compressor: true,
                    delay: true,
                    ..Default::default()
                };
                for item in [
                    Peak {
                        hz: 1000.,
                        q: 1.,
                        db: 0.,
                    },
                    HighPass(80.),
                    LowPass(8000.),
                    Compressor(c.compression()),
                    Multiband(Default::default()),
                    Gain(0.),
                    Delay(c.echo()),
                    Room {
                        decay: 1.8,
                        wet: 0.24,
                    },
                    Chorus(0.35),
                    Flanger(0.4),
                    Width(1.2),
                    Saturation(1.5),
                    Gate(-50.),
                    Limit(-1.),
                    Crush(8),
                ] {
                    if ui.button(label(item)).clicked() {
                        graph.append(list.len(), &Default::default(), 1);
                        list.push(item);
                        ui.close();
                    }
                }
            })
        });
        if graph.empty() {
            ui.weak(crate::i18n::paragraph(
                ui,
                "기본 체인 다음에 위에서 아래로 적용",
            ));
        }
    });
    crate::console_graph::routes(ui, list, graph);
    let mut change = None;
    let count = list.len();
    for (i, s) in list.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.group(|ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.strong(format!("{:02}  {}", i + 1, label(*s)));
                    if ui.add_enabled(i > 0, egui::Button::new("↑")).clicked() {
                        change = Some((i, Some(i - 1)));
                    }
                    if ui
                        .add_enabled(i + 1 < count, egui::Button::new("↓"))
                        .clicked()
                    {
                        change = Some((i, Some(i + 1)));
                    }
                    if ui.button(crate::i18n::tr("제거")).clicked() {
                        change = Some((i, None));
                    }
                });
                params(ui, s, rate);
                if let Some((lanes, beat)) = automation.as_mut() {
                    egui::CollapsingHeader::new(format!(
                        "{} · {}",
                        crate::i18n::tr("자동화"),
                        lanes.get(i).map_or(0, Vec::len)
                    ))
                    .id_salt("insert-curve")
                    .show(ui, |ui| {
                        let mut lane = lanes.get(i).cloned().unwrap_or_default();
                        let next = lane.partition_point(|pt| pt.beat < *beat);
                        let exists = lane[next.saturating_sub(1)..(next + 1).min(lane.len())]
                            .iter()
                            .any(|pt| (pt.beat - *beat).abs() < 1e-8);
                        if ui
                            .add_enabled(
                                !exists,
                                egui::Button::new(format!("＋ 현재 {:.3}박에 추가", *beat)),
                            )
                            .clicked()
                        {
                            lane.insert(
                                next,
                                fx::InsertPoint {
                                    beat: *beat,
                                    value: *s,
                                    curve: Easing::Linear,
                                },
                            );
                        }
                        let mut remove = None;
                        for k in 0..lane.len() {
                            let lo = if k > 0 { lane[k - 1].beat + 1e-8 } else { 0. };
                            let hi = lane.get(k + 1).map_or(f64::INFINITY, |pt| pt.beat - 1e-8);
                            ui.push_id(k, |ui| {
                                let pt = &mut lane[k];
                                ui.horizontal_wrapped(|ui| {
                                    ui.add(
                                        Number::new(&mut pt.beat)
                                            .range(lo..=hi)
                                            .speed(0.01)
                                            .suffix(crate::i18n::tr(" 박")),
                                    );
                                    if ui.button(crate::i18n::tr("삭제")).clicked() {
                                        remove = Some(k);
                                    }
                                    crate::command_ui::curve_picker(ui, &mut pt.curve);
                                });
                                params(ui, &mut pt.value, rate);
                            });
                        }
                        if let Some(k) = remove {
                            lane.remove(k);
                        }
                        if !lane.is_empty() || i < lanes.len() {
                            if i >= lanes.len() {
                                lanes.resize(i + 1, vec![]);
                            }
                            lanes[i] = lane;
                        }
                    });
                }
            })
        });
    }
    if let Some((i, j)) = change {
        if let Some(j) = j {
            list.swap(i, j);
        } else {
            graph.remove(i);
            list.remove(i);
        }
    }
    if let Some((lanes, _)) = automation {
        if let Some((i, j)) = change {
            lanes.resize(count, vec![]);
            if let Some(j) = j {
                lanes.swap(i, j);
            } else {
                lanes.remove(i);
            }
        }
        while lanes.last().is_some_and(Vec::is_empty) {
            lanes.pop();
        }
    }
}

fn params(ui: &mut Ui, s: &mut Insert, rate: u32) {
    crate::console_graph::eq(ui, s, if rate < 8000 { 48000. } else { rate as f32 });
    use Insert::*;
    ui.horizontal_wrapped(|ui| {
        let mut dial = |name: &str, v: &mut f32, lo: f32, hi: f32, step: f64, unit: &str| {
            ui.label(crate::i18n::tr(name));
            ui.add(Number::new(v).range(lo..=hi).speed(step).suffix(unit));
        };
        match s {
            Peak { hz, q, db } => {
                dial("주파수", hz, 20., 20000., 3., " Hz");
                dial("Q", q, 0.1, 12., 0.02, "");
                dial("게인", db, -24., 24., 0.1, " dB");
            }
            LowPass(hz) | HighPass(hz) => dial("주파수", hz, 20., 20000., 3., " Hz"),
            Gain(db) => dial("게인", db, -60., 24., 0.1, " dB"),
            Multiband(split) => {
                dial(
                    "저역",
                    &mut split.low,
                    20.,
                    18000f32.min(split.high - 1.),
                    2.,
                    " Hz",
                );
                dial("고역", &mut split.high, split.low + 1., 20000., 4., " Hz");
            }
            Room { decay, wet } => {
                dial("잔향 시간", decay, 0.1, 6., 0.01, " s");
                dial("효과음 비율", wet, 0., 1., 0.005, "");
            }
            Chorus(v) | Flanger(v) => dial("효과음 비율", v, 0., 1., 0.005, ""),
            Width(v) => dial("폭", v, 0., 2., 0.01, ""),
            Saturation(v) => dial("드라이브", v, 1., 12., 0.02, ""),
            Gate(v) | Limit(v) => dial("임계값", v, -80., 0., 0.1, " dB"),
            Crush(v) => {
                ui.add(Number::new(v).range(2..=16).suffix(" bit"));
            }
            _ => {}
        }
    });
    let mut c = Chain::default();
    match s {
        Multiband(split) => {
            for (i, v) in split.bands.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    ui.collapsing(crate::i18n::tr(["저역", "중역", "고역"][i]), |ui| {
                        ui.checkbox(&mut v.enabled, crate::i18n::tr("컴프레서"));
                        c.set_compression(*v);
                        crate::mix_ui::stage_controls(ui, &mut c, Stage::Compressor);
                        *v = c.compression();
                    })
                });
            }
        }
        Compressor(v) => {
            c.set_compression(*v);
            crate::mix_ui::stage_controls(ui, &mut c, Stage::Compressor);
            *v = c.compression();
        }
        Delay(v) => {
            c.set_echo(*v);
            crate::mix_ui::stage_controls(ui, &mut c, Stage::Delay);
            *v = c.echo();
        }
        _ => {}
    }
}

#[cfg(test)]
#[test]
#[ignore = "opens local audio and input devices"]
fn production_panels_in_all_languages() {
    use amm_runtime::synth::{Engine, Synth};
    let ctx = egui::Context::default();
    let mut app = Studio::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    let id = Synth::new(Engine::Analog).add(&mut app.p, "Synth");
    let sizes = &[(350., 260.), (850., 640.)];
    for engine in [Engine::Analog, Engine::Fm, Engine::Wavetable] {
        app.p.patches[id].synth = Some(Synth::new(engine));
        crate::i18n::check_layouts(&ctx, sizes, |ui| crate::synth_ui::panel(&mut app, ui, id));
    }
    app.console.target = Target::Master;
    app.p.song_info.console.master = vec![
        Insert::Peak {
            hz: 800.,
            q: 1.,
            db: -3.,
        },
        Insert::Multiband(Default::default()),
        Insert::Gain(0.),
    ];
    crate::i18n::check_layouts(&ctx, &[(680., 500.), (1180., 790.)], |ui| {
        app.route_editor(ui, 4)
    });
}
