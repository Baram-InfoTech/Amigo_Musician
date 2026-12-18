//! 수식 입력이 가능한 egui 숫자 위젯. 앱의 프로젝트·이력·오디오 코드에 의존하지 않는다.
//! 일반 드래그와 슬라이더는 egui에 맡기고 키보드로 입력하는 동안에만 식을 편집한다.
pub mod expression;

use eframe::egui::{self, emath::Numeric, *};
use std::{ops::RangeInclusive, panic::Location};

type Formatter = fn(f64, RangeInclusive<usize>) -> String;
type Parser = fn(&str) -> Option<f64>;

/// 수식은 현재 작업용이다. 문서를 바꿀 때 이전 문서의 같은 위치에 있던 식도 지운다.
pub fn clear(ctx: &Context) {
    ctx.data_mut(|data| data.remove_by_type::<Memory>());
}

#[derive(Default, Clone)]
struct Memory {
    // 범위를 넘긴 원문과 실제로 적용된 값은 서로 다를 수 있다.
    applied: f64,
    formula: Option<String>,
    // 등호로 확정한 경우 자동 생성식도 다음 외부 변경 전까지는 감춘다.
    literal: bool,
    draft: Option<String>,
    editing: bool,
    dirty: bool,
}

pub struct Number<'a, T> {
    value: &'a mut T,
    range: RangeInclusive<T>,
    prefix: &'a str,
    suffix: &'a str,
    label: &'a str,
    speed: Option<f64>,
    decimals: Option<usize>,
    fixed: bool,
    slider: bool,
    log: bool,
    integral: bool,
    clamp_existing: bool,
    formatter: Option<Formatter>,
    parser: Option<Parser>,
    source: Option<String>,
    quantum: f64,
    salt: Id,
}

impl<'a, T: Numeric> Number<'a, T> {
    #[track_caller]
    pub fn new(value: &'a mut T) -> Self {
        Self {
            value,
            range: T::MIN..=T::MAX,
            prefix: "",
            suffix: "",
            label: "",
            speed: None,
            decimals: None,
            fixed: false,
            slider: false,
            log: false,
            integral: T::INTEGRAL,
            clamp_existing: true,
            formatter: None,
            parser: None,
            source: None,
            quantum: 0.,
            salt: Id::new(Location::caller()),
        }
    }

    #[track_caller]
    pub fn slider(value: &'a mut T, range: RangeInclusive<T>) -> Self {
        Self {
            slider: true,
            range,
            ..Self::new(value)
        }
    }

    pub fn range(mut self, range: RangeInclusive<T>) -> Self {
        self.range = range;
        self
    }
    pub fn suffix(mut self, s: &'a str) -> Self {
        self.suffix = s;
        self
    }
    pub fn prefix(mut self, s: &'a str) -> Self {
        self.prefix = s;
        self
    }
    pub fn text(mut self, s: &'a str) -> Self {
        self.label = s;
        self
    }
    pub fn speed(mut self, v: impl Into<f64>) -> Self {
        self.speed = Some(v.into());
        self
    }
    pub fn fixed_decimals(mut self, n: usize) -> Self {
        self.fixed = true;
        self.max_decimals(n)
    }
    pub fn max_decimals(mut self, n: usize) -> Self {
        self.decimals = Some(n);
        self
    }
    pub fn integer(mut self) -> Self {
        self.integral = true;
        self
    }
    pub fn logarithmic(mut self, enabled: bool) -> Self {
        self.log = enabled;
        self
    }
    pub fn clamp_existing_to_range(mut self, enabled: bool) -> Self {
        self.clamp_existing = enabled;
        self
    }
    pub fn custom_formatter(mut self, f: Formatter) -> Self {
        self.formatter = Some(f);
        self
    }
    pub fn custom_parser(mut self, f: Parser) -> Self {
        self.parser = Some(f);
        self
    }
    pub fn id_salt(mut self, salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        self.salt = self.salt.with(salt);
        self
    }

    /// 자동으로 계산한 값도 근거가 일치할 때만 식으로 보여 준다.
    /// 예를 들어 프레임을 ms로 표시하면 실제 저장 단위는 한 프레임이다.
    pub fn derived(mut self, expression: String, quantum: f64) -> Self {
        self.source = Some(expression);
        self.quantum = quantum.abs();
        self
    }

    fn parse(&self, s: &str) -> Result<f64, expression::Error> {
        expression::evaluate(s).or_else(|e| {
            self.parser
                .and_then(|f| f(s))
                .filter(|n| n.is_finite())
                .ok_or(e)
        })
    }
    fn bounded(&self, n: f64) -> T {
        let a = self.range.start().to_f64();
        let b = self.range.end().to_f64();
        let n = if self.integral { n.round() } else { n };
        T::from_f64(n.clamp(a.min(b), a.max(b)))
    }
    fn matches(&self, n: f64) -> bool {
        let actual = self.value.to_f64();
        actual == n || (self.quantum > 0. && (actual - n).abs() <= self.quantum * 0.500001)
    }
    fn initial(&self, literal: bool) -> String {
        if !literal
            && let Some(source) = &self.source
            && self.parse(source).is_ok_and(|v| self.matches(v))
        {
            return source.clone();
        }
        let n = self.value.to_f64();
        if !literal && let Some(fmt) = self.formatter {
            return fmt(n, 0..=self.decimals.unwrap_or(9));
        }
        if std::any::TypeId::of::<T>() == std::any::TypeId::of::<f32>() {
            (n as f32).to_string()
        } else {
            n.to_string()
        }
    }

    fn drag(&mut self, ui: &mut Ui, invalid: bool) -> Response {
        let mut w = egui::DragValue::new(self.value)
            .range(self.range.clone())
            .clamp_existing_to_range(self.clamp_existing)
            .prefix(self.prefix)
            .suffix(self.suffix);
        if invalid {
            w = w.suffix("\u{2003} ");
        }
        if let Some(speed) = self.speed {
            w = w.speed(speed);
        }
        if let Some(n) = self.decimals {
            w = if self.fixed {
                w.fixed_decimals(n)
            } else {
                w.max_decimals(n)
            };
        }
        if let Some(f) = self.formatter {
            w = w.custom_formatter(f);
        }
        ui.add(w)
    }

    fn field(&mut self, ui: &mut Ui) -> Response {
        let id = ui.next_auto_id();
        let slot = id.with((ui.id(), self.salt, self.label, self.prefix, self.suffix));
        let focus = ui.is_enabled()
            && ui.memory_mut(|m| {
                m.interested_in_focus(id, ui.layer_id());
                m.has_focus(id)
            });
        let saved = ui.data_mut(|d| d.remove_temp::<Memory>(slot));
        if !focus && saved.is_none() {
            return self.drag(ui, false);
        }
        let mut memory = saved
            .filter(|s| self.matches(s.applied))
            .unwrap_or_else(|| Memory {
                applied: self.value.to_f64(),
                ..Default::default()
            });
        let old = *self.value;
        // egui가 포커스 해제에 사용한 Escape도 원본 이벤트에는 남는다.
        let cancel = ui.input(|i| {
            i.raw.events.iter().any(|ev| {
                matches!(
                    ev,
                    Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    }
                )
            })
        });
        if cancel && focus {
            ui.memory_mut(|m| m.surrender_focus(id));
        }
        let mut field = if focus {
            if !memory.editing {
                let input = memory.draft.get_or_insert_with(|| {
                    memory
                        .formula
                        .clone()
                        .unwrap_or_else(|| self.initial(memory.literal))
                });
                // 처음 클릭 시 egui가 선택한 표시값보다 원문이 길 수 있다.
                let mut state = egui::text_edit::TextEditState::default();
                state.cursor.set_char_range(Some(text::CCursorRange::two(
                    text::CCursor::default(),
                    text::CCursor::new(input.chars().count()),
                )));
                state.store(ui.ctx(), id);
                memory.editing = true;
            }
            let input = memory.draft.as_mut().unwrap();
            // 한 줄 편집기가 붙여넣은 줄바꿈을 공백으로 바꾸면 // 뒤의 다음 줄도 주석이 된다.
            ui.input_mut(|i| {
                for event in &mut i.events {
                    if let Event::Paste(text) = event
                        && text.contains(['\r', '\n'])
                    {
                        *event = Event::Text(text.replace("\r\n", "\n").replace('\r', "\n"));
                    }
                }
            });
            let font = ui.style().drag_value_text_style.resolve(ui.style());
            let mut paint = |ui: &Ui, buf: &dyn TextBuffer, _: f32| {
                let job = styled(
                    ui,
                    buf.as_str(),
                    font.clone(),
                    self.parse(buf.as_str()).err(),
                );
                ui.fonts_mut(|f| f.layout_job(job))
            };
            // 입력 중에도 버튼 폭을 유지하고 긴 수식은 별도로 보여 준다.
            let width = ui
                .ctx()
                .read_response(id)
                .map_or(ui.spacing().interact_size.x, |r| r.rect.width());
            let mut margin = Margin::from(ui.spacing().button_padding);
            if self.parse(input).is_err() {
                margin.right = 18;
            }
            let mut r = ui.add(
                TextEdit::singleline(input)
                    .id(id)
                    .margin(margin)
                    .desired_width((width - margin.sum().x).max(10.))
                    .min_size(ui.spacing().interact_size)
                    .layouter(&mut paint),
            );
            memory.dirty |= r.changed();
            // 작성 중에는 파라미터 변경과 편집 이력을 발생시키지 않는다.
            r.flags.remove(egui::response::Flags::CHANGED);
            r
        } else {
            self.drag(ui, memory.draft.is_some() && !memory.editing)
        };
        if field.changed() {
            // 드래그나 범위 변경이 적용되면 이전 수식이 새 값을 덮어쓰지 않게 한다.
            return field;
        }
        if memory.editing && (!focus || !field.has_focus()) {
            memory.editing = false;
            let draft = memory.draft.take().unwrap();
            if memory.dirty && !cancel {
                match self.parse(&draft) {
                    Ok(v) => {
                        *self.value = self.bounded(v);
                        memory.applied = self.value.to_f64();
                        memory.literal = expression::value_only(&draft);
                        memory.formula = (!memory.literal).then_some(draft);
                        if *self.value != old {
                            field.mark_changed();
                        }
                    }
                    Err(_) => memory.draft = Some(draft),
                }
            }
            memory.dirty = memory.draft.is_some();
            ui.ctx().request_repaint();
        }
        if let Some(input) = &memory.draft {
            let result = self.parse(input);
            if result.is_err() {
                error_icon(ui, &field);
            }
            if memory.editing || field.hovered() {
                Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), id, field.rect).show(|ui| {
                    ui.set_max_width(360.);
                    ui.label(styled(
                        ui,
                        input,
                        FontId::monospace(14.),
                        result.clone().err(),
                    ));
                    match result {
                        Ok(n) => {
                            let applied = self.bounded(n).to_f64();
                            let text = if self.integral && applied != n.round()
                                || !self.integral && (applied - n).abs() > 1e-6 * n.abs().max(1.)
                            {
                                format!("범위 적용 → {applied}{}", self.suffix)
                            } else {
                                format!(
                                    "→ {}{}",
                                    ui.style().number_formatter.format(applied, 0..=9),
                                    self.suffix
                                )
                            };
                            if expression::value_only(input) {
                                ui.strong(format!("{text} · 값만 적용"));
                            } else {
                                ui.strong(text);
                            }
                        }
                        Err(e) => {
                            ui.colored_label(
                                ERROR,
                                format!(
                                    "{}번째 글자 · {}",
                                    input[..e.span.start].chars().count() + 1,
                                    e.message
                                ),
                            );
                        }
                    }
                });
            }
        }
        if memory.literal || memory.formula.is_some() || memory.draft.is_some() {
            ui.data_mut(|d| d.insert_temp(slot, memory));
        }
        field
    }
}

const ERROR: Color32 = Color32::from_rgb(238, 63, 68);

/// 일반 문자열과 수식을 함께 받는 편집기에서도 같은 표시를 사용한다.
pub fn error_icon(ui: &Ui, field: &Response) {
    let center = field.rect.right_center() - vec2(9., 0.);
    let stroke = Stroke::new(1.7, ERROR);
    ui.painter().circle_stroke(center, 5., stroke);
    let d = vec2(3.5, 3.5);
    ui.painter().line_segment([center - d, center + d], stroke);
}

pub fn styled(ui: &Ui, s: &str, font: FontId, error: Option<expression::Error>) -> text::LayoutJob {
    let mut job = text::LayoutJob::default();
    let format = TextFormat {
        font_id: font,
        color: ui.visuals().text_color(),
        ..Default::default()
    };
    // 붙여넣은 여러 줄은 한 줄에 그리되 오류 위치와 커서의 문자 인덱스는 유지한다.
    let mut append = |part: &str, format| {
        if part.contains('\n') {
            job.append(&part.replace('\n', "↵"), 0., format);
        } else {
            job.append(part, 0., format);
        }
    };
    if let Some(e) = error {
        let mut span = e.span;
        if span.is_empty() {
            // 식의 끝에서 피연산자가 빠지면 직전 연산자를 표시한다.
            span.start = s
                .trim_end()
                .char_indices()
                .next_back()
                .map_or(0, |(i, _)| i);
        }
        append(&s[..span.start], format.clone());
        append(
            &s[span.clone()],
            TextFormat {
                underline: Stroke::new(2., ERROR),
                ..format.clone()
            },
        );
        append(&s[span.end..], format);
    } else {
        append(s, format);
    }
    job
}

impl<T: Numeric> Widget for Number<'_, T> {
    fn ui(mut self, ui: &mut Ui) -> Response {
        if !self.slider {
            return self.field(ui);
        }
        ui.horizontal(|ui| {
            let mut slider = egui::Slider::new(self.value, self.range.clone())
                .show_value(false)
                .logarithmic(self.log);
            if !self.clamp_existing {
                slider = slider.clamping(SliderClamping::Edits);
            }
            if self.integral {
                slider = slider.integer();
            }
            if let Some(n) = self.decimals {
                slider = slider.max_decimals(n);
            }
            let mut track = ui.add(slider);
            let span = (self.range.end().to_f64() - self.range.start().to_f64()).abs();
            self.speed = Some((span / track.rect.width().max(1.) as f64).max(1e-12));
            let mut field = self.field(ui);
            if !self.label.is_empty() {
                let label = ui.label(self.label);
                track = track.labelled_by(label.id);
                field = field.labelled_by(label.id);
            }
            if field.has_focus() || field.lost_focus() {
                field | track
            } else {
                track | field
            }
        })
        .inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Form {
        ctx: Context,
        value: u8,
        field: usize,
    }

    impl Form {
        fn run(&mut self, focus: bool, events: Vec<Event>) -> (bool, Memory) {
            let mut state = None;
            let mut output = self.ctx.run_ui(
                RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    let w = Number::new(&mut self.value)
                        .range(0..=127)
                        .id_salt(self.field);
                    let id = ui.next_auto_id();
                    let slot = id.with((ui.id(), w.salt, w.label, w.prefix, w.suffix));
                    ui.memory_mut(|m| {
                        if focus {
                            m.request_focus(id)
                        } else {
                            m.surrender_focus(id)
                        }
                    });
                    let changed = ui.add(w).changed();
                    state = Some((
                        changed,
                        ui.data(|d| d.get_temp::<Memory>(slot)).unwrap_or_default(),
                    ));
                },
            );
            output.textures_delta.clear();
            state.unwrap()
        }
        fn edit(&mut self, input: &str) {
            self.run(true, vec![]);
            let (changed, m) = self.run(true, vec![Event::Text(input.into())]);
            assert!(!changed);
            assert_eq!(m.draft.as_deref(), Some(input));
        }
        fn blur(&mut self) -> bool {
            self.run(false, vec![]).0
        }
        fn read(&mut self) -> String {
            self.run(true, vec![]).1.draft.unwrap()
        }
    }

    #[test]
    fn clamp_preserves_source_while_equals_keeps_only_the_result() {
        let mut form = Form::default();
        let expr = "(0x10 * 10) /* 범위 초과 */";
        form.edit(expr);
        assert_eq!(form.value, 0);
        assert!(form.blur());
        assert_eq!(form.value, 127);
        assert_eq!(form.read(), expr);
        assert!(!form.blur());
        // 계산 결과가 현재 값과 같아도 원문 제거 요청은 반영한다.
        form.edit(&format!("{expr}="));
        assert!(!form.blur());
        assert_eq!(form.read(), "127");
        assert!(!form.blur());
        for (input, expected) in [("=2*3", 6), ("0b11 * 0o10=", 24), ("=1,000 / 2", 127)] {
            form.edit(input);
            assert!(form.blur());
            assert_eq!(form.value, expected);
            assert_eq!(form.read(), expected.to_string());
            assert!(!form.blur());
        }
    }

    #[test]
    fn invalid_draft_never_publishes_and_external_change_clears_it() {
        let mut form = Form {
            value: 64,
            ..Default::default()
        };
        form.edit("=1/0");
        assert!(!form.blur());
        assert_eq!(form.value, 64);
        assert_eq!(form.read(), "=1/0");
        form.blur();
        form.edit("0x20 * 2");
        assert!(!form.blur());
        form.field = 1;
        assert_eq!(form.read(), "64");
        form.blur();
        form.field = 0;
        assert_eq!(form.read(), "0x20 * 2");
        form.blur();
        form.value = 55;
        assert_eq!(form.read(), "55");
        form.blur();
        form.edit("10*2");
        form.blur();
        clear(&form.ctx);
        assert_eq!(form.read(), "20");
    }

    #[test]
    fn escape_reverts_to_the_last_confirmed_expression() {
        let mut form = Form::default();
        form.edit("2 * 3");
        assert!(form.blur());
        for draft in ["=45", "1 /"] {
            form.edit(draft);
            let (changed, _) = form.run(
                false,
                vec![Event::Key {
                    key: Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }],
            );
            assert!(!changed);
            assert_eq!(form.value, 6);
            assert_eq!(form.read(), "2 * 3");
            form.blur();
        }
    }

    #[test]
    fn derived_source_only_when_consistent_with_the_model() {
        let mut ms = 500.;
        let w = Number::new(&mut ms).derived("22050 * 1000 / 44100".into(), 1000. / 44100.);
        assert_eq!(w.initial(false), "22050 * 1000 / 44100");
        assert_eq!(w.initial(true), "500");
        let stale = Number::new(&mut ms).derived("42/2".into(), 0.);
        assert_eq!(stale.initial(false), "500");
    }

    #[test]
    fn pasted_line_comments_stop_at_the_original_line_break() {
        let mut form = Form::default();
        form.run(true, vec![]);
        let text = "1 + 2 // 합계\r\n + 3";
        form.run(true, vec![Event::Paste(text.into())]);
        assert!(form.blur());
        assert_eq!(form.value, 6);
        assert_eq!(form.read(), text.replace("\r\n", "\n"));
    }
}
