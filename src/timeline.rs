//! 연주·기록 모드가 공유하는 타임라인이다. 가로·세로 보기 모두 곡에는 박 단위로 기록한다.
//! 확대율과 스크롤은 그리기와 마우스 위치 해석에만 반영한다.

use crate::formula_input::Number;
use crate::{
    app::{Studio, shortcuts::midi::Action as Cmd},
    command_ui::{CommandEditor, command_label},
    project::{Action, Control, MixParameter, Note, Project, note_name},
    ui_theme::{CAPTION, GOLD, MINT, WELL, signal},
};
use eframe::egui::*;
use std::{collections::BTreeSet, sync::Arc};

const BAR: f64 = 4.0;
const LANE_PADDING: f32 = 2.0;
pub(crate) const NOTE_CLIPBOARD_LABEL: &str = "아미고 뮤지션 · 타임라인 음표";

#[derive(Clone, Copy)]
pub struct Window {
    pub start: f64,
    span: f64,
    follow: bool,
    reveal_pending: bool,
    reveal_channel_frame: Option<u64>,
}

impl Window {
    pub fn defaults() -> [Self; 3] {
        let horizontal = Self {
            start: 0.,
            span: 16.,
            follow: true,
            reveal_pending: false,
            reveal_channel_frame: None,
        };
        [
            horizontal,
            Self {
                span: 8.,
                ..horizontal
            },
            horizontal,
        ]
    }

    // 목록과 타임라인의 도킹 순서와 관계없이 같은 프레임에 선택 채널을 표시한다.
    pub(crate) fn reveal_channel(&self, ui: &Ui) -> bool {
        self.reveal_channel_frame == Some(ui.ctx().cumulative_frame_nr())
    }

    fn clamp(&mut self, end: f64) {
        self.start = self.start.clamp(0., (end - self.span).max(0.));
    }

    fn zoom(&mut self, steps: f64, anchor: f64, end: f64) {
        let beat = self.start + anchor * self.span;
        self.span = (self.span / 1.25_f64.powf(steps)).clamp(BAR, 1024.);
        self.start = beat - anchor * self.span;
        self.clamp(end);
    }

    fn scroll(&mut self, points: f32, plot: Rect, vertical: bool, end: f64, playing: bool) {
        // 세로 보기에서는 위쪽, 가로 보기에서는 오른쪽이 곡의 나중 시점이다.
        let axis = if vertical {
            plot.height()
        } else {
            plot.width()
        };
        let beats = f64::from(points) * self.span / f64::from(axis.max(1.));
        let previous = self.start;
        self.start += if vertical { beats } else { -beats };
        self.clamp(end);
        if playing && self.start != previous {
            self.follow = false;
        }
    }

    fn follow_head(&mut self, head: f64, vertical: bool, end: f64) {
        if vertical {
            self.start = head - self.span * 0.25;
        } else if head < self.start || head >= self.start + self.span {
            self.start = (head / self.span).floor() * self.span;
        }
        self.clamp(end);
    }
}

// 기본키 등록과 사용자 지정 입력 모두 같은 화면 방향을 따른다.
pub(crate) const ARROW_BINDINGS: &[(Key, Cmd, Cmd, Cmd)] = &[
    (
        Key::ArrowLeft,
        Cmd::CursorLeft,
        Cmd::ExtendLeft,
        Cmd::MoveLeft,
    ),
    (
        Key::ArrowRight,
        Cmd::CursorRight,
        Cmd::ExtendRight,
        Cmd::MoveRight,
    ),
    (Key::ArrowUp, Cmd::CursorUp, Cmd::ExtendUp, Cmd::MoveUp),
    (
        Key::ArrowDown,
        Cmd::CursorDown,
        Cmd::ExtendDown,
        Cmd::MoveDown,
    ),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ArrowOp {
    Cursor,
    Extend,
    Edit,
}
pub(crate) fn arrow_action(action: Cmd) -> Option<(Key, ArrowOp)> {
    for &(key, cursor, extend, edit) in ARROW_BINDINGS {
        if action == cursor {
            return Some((key, ArrowOp::Cursor));
        }
        if action == extend {
            return Some((key, ArrowOp::Extend));
        }
        if action == edit {
            return Some((key, ArrowOp::Edit));
        }
    }
    None
}

// 표에서는 아래로, 세로 타임라인에서는 위로 시간이 흐른다.
// 두 번째 값은 채널 순서이며 가로 보기의 음높이는 위쪽이 높아 부호가 반대다.
fn arrow_delta(key: Key, vertical: bool, grid: bool) -> (i8, i8) {
    let x = i8::from(key == Key::ArrowRight) - i8::from(key == Key::ArrowLeft);
    let y = i8::from(key == Key::ArrowDown) - i8::from(key == Key::ArrowUp);
    if grid {
        (y, x)
    } else if vertical {
        (-y, x)
    } else {
        (x, y)
    }
}

fn adjacent_step(beat: f64, step: f64, direction: i8) -> f64 {
    // 자유 위치에서는 진행 방향의 첫 경계로 이동한다. 셋잇단음표의 반올림 오차는 한 칸으로 세지 않는다.
    let cell = beat / step;
    let index = if direction > 0 {
        (cell + 1e-9).floor() + 1.
    } else {
        (cell - 1e-9).ceil() - 1.
    };
    (index * step).clamp(0., 1e6)
}

const SNAP_STEPS: &[(f64, &str)] = &[
    (1., "1박"),
    (0.5, "1/2박"),
    (1. / 3., "1/3박"),
    (0.25, "1/4박"),
    (0.125, "1/8박"),
    (0., "끄기"),
];

/// 곡의 0박을 기준으로 가장 가까운 칸을 고른다. 간격 0은 자유 배치다.
fn snap_beat(beat: f64, step: f64) -> f64 {
    if step > 0. {
        (beat / step).round() * step
    } else {
        beat
    }
}

#[derive(Clone, Copy)]
struct NoteDrag {
    track: usize,
    note: usize,
    at: f64,
    len: f64,
    resize: bool,
    origin: Pos2,
    beats_per_point: f64,
    vertical: bool,
}

#[derive(Clone)]
enum NoteGesture {
    Move {
        hit: NoteDrag,
        starts: Vec<(usize, f64)>,
        remembered: bool,
    },
    Select {
        origin: Pos2,
    },
    Erase {
        previous: Pos2,
        hits: BTreeSet<usize>,
    },
}

// 각 프레임의 포인터 사이를 선분으로 검사해 빠른 드래그에도 블록이 빠지지 않는다.
fn stroke_hits(rect: Rect, from: Pos2, to: Pos2) -> bool {
    let mut low: f32 = 0.;
    let mut high: f32 = 1.;
    for (start, delta, min, max) in [
        (from.x, to.x - from.x, rect.left(), rect.right()),
        (from.y, to.y - from.y, rect.top(), rect.bottom()),
    ] {
        if delta == 0. {
            if !(min..=max).contains(&start) {
                return false;
            }
        } else {
            let a = (min - start) / delta;
            let b = (max - start) / delta;
            low = low.max(a.min(b));
            high = high.min(a.max(b));
        }
    }
    low <= high
}

impl NoteDrag {
    fn timing(self, point: Pos2, step: f64) -> (f64, f64) {
        let points = if self.vertical {
            self.origin.y - point.y
        } else {
            point.x - self.origin.x
        };
        if points == 0. {
            return (self.at, self.len);
        }
        let delta = f64::from(points) * self.beats_per_point;
        if self.resize {
            let mut end = snap_beat(self.at + self.len + delta, step);
            if step > 0. && end < self.at + 0.001 {
                end = ((self.at + 0.001) / step).ceil() * step;
            }
            (self.at, (end - self.at).clamp(0.001, 1e5))
        } else {
            (snap_beat(self.at + delta, step).clamp(0., 1e6), self.len)
        }
    }
}

// Include unplayed semitones and complete octaves within the channel's musical range.
fn channel_range(keys: u128) -> std::ops::RangeInclusive<u8> {
    if keys == 0 {
        return 60..=71;
    }
    let low = keys.trailing_zeros() as u8;
    let high = 127 - keys.leading_zeros() as u8;
    low / 12 * 12..=(high / 12 * 12 + 11).min(127)
}

fn channel_sizes(
    count: usize,
    selected: usize,
    available: f32,
    block: f32,
    pitches: usize,
) -> Vec<f32> {
    let minimum = 2. * block + 2. * LANE_PADDING;
    let others = (count - 1) as f32;
    let desired = pitches as f32 * (block + 2.) + 2. * LANE_PADDING;
    let focus = desired.min(available * 0.5);
    let ordinary = ((available - focus) / others.max(1.)).clamp(minimum, 2. * minimum);
    let mut sizes = vec![ordinary; count];
    sizes[selected] = focus;
    sizes
}

// 편집 중에는 원래 음표 순서와 선택 인덱스를 유지하고 검색용 순서만 별도로 저장한다.
pub(crate) struct LaneIndex {
    order: Vec<usize>,
    ends: Vec<f64>,
}
impl LaneIndex {
    pub(crate) fn new(notes: &[Note]) -> Self {
        let mut order: Vec<_> = (0..notes.len()).collect();
        order.sort_by(|&a, &b| notes[a].at.total_cmp(&notes[b].at));
        let mut end = 0f64;
        let ends = order
            .iter()
            .map(|&id| {
                end = end.max(notes[id].at + notes[id].len);
                end
            })
            .collect();
        Self { order, ends }
    }
    // 순서가 뒤섞인 편집 도중에도 원래 음표 번호로 접근한다. 화면 왼쪽에서 이미
    // 울리던 음은 누적 종료 시점으로 찾고, 앞서 끝난 짧은 음은 마지막에 걸러낸다.
    fn intersecting<'a>(
        &'a self,
        notes: &'a [Note],
        from: f64,
        before_end: impl Fn(f64) -> bool,
    ) -> impl Iterator<Item = usize> + 'a {
        let left = self.ends.partition_point(|&t| t <= from);
        let right = self.order.partition_point(|&id| before_end(notes[id].at));
        self.order[left.min(right)..right]
            .iter()
            .copied()
            .filter(move |&id| notes[id].at + notes[id].len > from)
    }

    fn selection_between(&self, notes: &[Note], origin: f64, cursor: f64) -> BTreeSet<usize> {
        // 선택에는 도착 박에 시작한 음도 포함한다. 시작 박에 정확히 끝난 음은 제외한다.
        let lo = origin.min(cursor) + 1e-9;
        let hi = origin.max(cursor) + 1e-9;
        self.intersecting(notes, lo, |at| at <= hi).collect()
    }

    // 트래커는 음이 시작된 행에만 표시한다. 화면과 같은 행 계산식으로 양쪽 경계를 찾는다.
    pub(crate) fn starts_in(
        &self,
        notes: &[Note],
        rows: std::ops::Range<usize>,
        row: impl Fn(f64) -> usize,
    ) -> &[usize] {
        let boundary = |r| self.order.partition_point(|&i| row(notes[i].at) < r);
        &self.order[boundary(rows.start)..boundary(rows.end)]
    }

    fn visible<'a>(&self, notes: &'a [Note], from: f64, to: f64) -> Vec<(usize, &'a Note)> {
        let mut hits: Vec<_> = self
            .intersecting(notes, from, |at| at < to)
            .map(|id| (id, &notes[id]))
            .collect();
        hits.sort_unstable_by_key(|n| n.0);
        hits
    }
}
pub(crate) struct Index {
    revision: usize,
    bar: f64,
    extent: Extent,
    pub(crate) lanes: Vec<LaneIndex>,
    slots: Vec<Vec<usize>>,
}
impl Index {
    fn new(p: &Project, revision: usize, bar: f64) -> Self {
        Self {
            revision,
            bar,
            extent: Extent::new(p, 0., bar),
            lanes: p.tracks.iter().map(|t| LaneIndex::new(&t.notes)).collect(),
            slots: conductor_slots(&p.controls),
        }
    }
}
#[cfg(test)]
#[test]
fn visible_index_preserves_overlaps_and_unordered_edit_ids() {
    let notes: Vec<_> = [(10., 1.), (0., 24.), (2., 1.), (4., 4.), (10., 2.)]
        .into_iter()
        .map(|(at, len)| Note {
            at,
            len,
            key: 60,
            strength: 0.8,
            patch: None,
            pitch_curve: None,
            articulation: None,
        })
        .collect();
    let lane = LaneIndex::new(&notes);
    for i in 0..26 {
        let a = i as f64;
        let expected: Vec<_> = notes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.at < a + 3. && n.at + n.len > a)
            .collect();
        assert_eq!(lane.visible(&notes, a, a + 3.), expected);
    }
}

#[derive(Clone)]
struct Extent {
    end: f64,
    low: u8,
    high: u8,
    track_keys: Vec<u128>,
}

impl Extent {
    fn new(project: &Project, head: f64, bar: f64) -> Self {
        let mut end = head.max(bar).max(project.tracker_end.unwrap_or(0.));
        let mut low = 127;
        let mut high = 0;
        let mut track_keys = Vec::with_capacity(project.tracks.len());
        for track in &project.tracks {
            let mut keys = 0u128;
            for note in &track.notes {
                end = end.max(note.at + note.len);
                low = low.min(note.key);
                high = high.max(note.key);
                keys |= 1u128 << note.key;
            }
            track_keys.push(keys);
        }
        for control in &project.controls {
            end = end.max(control.beat);
            if let Action::Jump { target, .. } = control.action {
                end = end.max(target);
            }
        }
        if low > high {
            low = 60;
            high = 71;
        }
        Self {
            end: (end / bar).ceil() * bar,
            track_keys,
            low: low / 12 * 12,
            high: (high / 12 * 12).saturating_add(11).min(127),
        }
    }

    // Keep blocks inside the lane when the occupied pitches cannot each have a full slot.
    fn pitch_offset(&self, track: usize, key: u8, length: f32, slot: f32) -> f32 {
        let keys = self.track_keys[track];
        let lower = (keys & ((1u128 << key) - 1)).count_ones() as f32;
        let count = keys.count_ones() as f32;
        if count * slot > length {
            let inset = slot.min(length) * 0.5;
            return inset + lower / (count - 1.).max(1.) * (length - 2. * inset);
        }
        let free = length - count * slot;
        let fraction = (f32::from(key - self.low) + 0.5) / f32::from(self.high - self.low + 1);
        (lower + 0.5) * slot + free * fraction
    }
}

struct VisibleNote<'a> {
    index: usize,
    note: &'a Note,
    label: Arc<Galley>,
    width: f32,
    offset: f32,
}

// Displace simultaneous notes only as far as needed to show the chord in pitch order.
fn fit_chords(notes: &mut [VisibleNote<'_>], length: f32, vertical: bool, height: f32) {
    notes.sort_unstable_by(|a, b| {
        a.note
            .at
            .total_cmp(&b.note.at)
            .then(a.note.key.cmp(&b.note.key))
            .then(a.index.cmp(&b.index))
    });
    for chord in notes.chunk_by_mut(|a, b| a.note.at == b.note.at) {
        if chord.len() < 2 {
            continue;
        }
        let size = |n: &VisibleNote| if vertical { n.width } else { height };
        let sum: f32 = chord.iter().map(size).sum();
        if sum > length {
            continue;
        }
        let gap = ((length - sum) / (chord.len() - 1) as f32).min(2.);
        let mut remaining = sum + gap * (chord.len() - 1) as f32;
        let mut cursor = 0.;
        for n in chord {
            let half = size(n) * 0.5;
            let left = n.offset - half;
            let left = left.clamp(cursor, (length - remaining).max(cursor));
            n.offset = left + half;
            cursor = left + 2. * half + gap;
            remaining -= 2. * half + gap;
        }
    }
}

fn vertical_note_rect(center: f32, size: Vec2, onset: f32, end: f32, lane: Rect) -> Rect {
    let height = (onset - end).max(size.y).min(lane.height());
    let top = (onset - height).min(lane.bottom() - height).max(lane.top());
    Rect::from_min_size(pos2(center - size.x / 2., top), vec2(size.x, height))
}

// Distance along the time axis grows rightwards or upwards in both the plot and the scrollbar.
fn fraction(rect: Rect, point: Pos2, vertical: bool) -> f64 {
    let value = if vertical {
        (rect.bottom() - point.y) / rect.height()
    } else {
        (point.x - rect.left()) / rect.width()
    };
    f64::from(value.clamp(0., 1.))
}

fn coordinate(rect: Rect, ratio: f64, vertical: bool) -> f32 {
    if vertical {
        rect.bottom() - ratio as f32 * rect.height()
    } else {
        rect.left() + ratio as f32 * rect.width()
    }
}

// Slot numbers depend on song time and project order, never on zoom or scroll position.
fn conductor_slots(controls: &[Control]) -> Vec<Vec<usize>> {
    let mut tick_counts = std::collections::HashMap::new();
    let mut slots = vec![Vec::new()];
    for (id, control) in controls.iter().enumerate() {
        let tick = (control.beat * 24.).floor() as u64;
        let slot = tick_counts.entry(tick).or_insert(0);
        if *slot == slots.len() {
            slots.push(Vec::new());
        }
        slots[*slot].push(id);
        *slot += 1;
    }
    for ids in &mut slots {
        ids.sort_by(|&a, &b| controls[a].beat.total_cmp(&controls[b].beat));
    }
    slots
}

/// 같은 화면에 보이는 곡 제어 레인들은 시간 범위와 블록 크기를 공유한다.
struct ConductorView<'a> {
    paint: &'a Painter,
    window: &'a Window,
    block: Vec2,
    vertical: bool,
    controls: &'a [Control],
    pointer: Option<Pos2>,
}

impl ConductorView<'_> {
    // 축소하면 서로 다른 틱도 한 블록에 겹친다. 그린 묶음 그대로 클릭 대상으로 돌려준다.
    fn draw_lane(&self, lane: Rect, events: &[usize]) -> Option<Vec<usize>> {
        let Self {
            paint,
            window,
            block,
            vertical,
            controls,
            pointer,
        } = *self;
        let Window { start, span, .. } = *window;
        let axis = if vertical {
            lane.height()
        } else {
            lane.width()
        };
        let size = if vertical { block.y } else { block.x };
        let offset =
            |beat| (((beat - start) / span) as f32 * axis).clamp(0., (axis - size).max(0.));
        let first = events.partition_point(|&id| controls[id].beat < start);
        let end = events.partition_point(|&id| controls[id].beat <= start + span);
        let mut remaining = &events[first..end];
        let mut hovered = None;
        while let Some(&id) = remaining.first() {
            let first = &controls[id];
            let at = offset(first.beat);
            let count = remaining.partition_point(|&id| offset(controls[id].beat) < at + size);
            let (group, rest) = remaining.split_at(count);
            remaining = rest;
            let origin = if vertical {
                pos2(lane.left(), lane.bottom() - at - block.y)
            } else {
                pos2(lane.left() + at, lane.top())
            };
            let rect = Rect::from_min_size(origin, block);
            let symbol = match first.action {
                Action::Tempo(_) => "BPM",
                Action::Jump { .. } => "JMP",
                Action::Ensemble { .. } => "ENS",
                Action::Position { .. } => "POS",
                Action::Equalizer { .. } => "EQ",
                Action::Compressor { .. } => "CMP",
                Action::Delay { .. } => "DLY",
                Action::Mix { parameter, .. } => match parameter {
                    MixParameter::MidiCc(_) => "CC",
                    MixParameter::KeyPressure(_) => "KPR",
                    MixParameter::Pressure => "PRS",
                    MixParameter::Wheel => "MOD",
                    MixParameter::Brightness => "CUT",
                    MixParameter::Bend => "BND",
                    MixParameter::Dynamics => "DYN",
                    MixParameter::Expression => "EXP",
                    MixParameter::Pedal => "PED",
                    MixParameter::Technique => "ART",
                    MixParameter::Pan => "PAN",
                    MixParameter::NoteVolume => "AMP",
                    MixParameter::Volume => "VOL",
                },
            };
            let label = if group.len() == 1 {
                symbol.to_owned()
            } else {
                format!("×{}", group.len())
            };
            paint.rect_filled(rect.shrink(0.5), 2., signal::COMMAND);
            paint.text(
                rect.center(),
                Align2::CENTER_CENTER,
                label,
                FontId::monospace(signal::NOTE_SIZE),
                WELL,
            );
            if pointer.is_some_and(|pt| rect.contains(pt) && lane.contains(pt)) {
                hovered = Some(group.to_vec());
            }
        }
        hovered
    }
}

fn scrollbar(
    ui: &mut Ui,
    rail: Rect,
    vertical: bool,
    window: &mut Window,
    end: f64,
    head: f64,
    bar: f64,
) {
    let total = end.max(window.span);
    let length = if vertical {
        rail.height()
    } else {
        rail.width()
    };
    let thumb = ((window.span / total) as f32).max((12. / length).min(1.));
    let travel = 1. - thumb;
    let max_start = total - window.span;
    let thumb_start = |start: f64| {
        if max_start > 0. {
            (start / max_start) as f32 * travel
        } else {
            0.
        }
    };

    let response = ui.interact(rail, ui.id().with("song-scroll"), Sense::click_and_drag());
    if travel > 0.
        && response.is_pointer_button_down_on()
        && let Some(pointer) = response.interact_pointer_pos()
    {
        let at = fraction(rail, pointer, vertical) as f32;
        let grab_id = response.id.with("grab");
        if ui.input(|i| i.pointer.primary_pressed()) {
            let offset = at - thumb_start(window.start);
            let grab = if (0. ..=thumb).contains(&offset) {
                offset
            } else {
                thumb / 2.
            };
            ui.data_mut(|data| data.insert_temp(grab_id, grab));
        }
        let grab = ui
            .data(|data| data.get_temp::<f32>(grab_id))
            .unwrap_or(thumb / 2.);
        window.start = f64::from(((at - grab) / travel).clamp(0., 1.)) * max_start;
    }
    let draw = ui.painter_at(rail);
    draw.rect_filled(rail, 4., WELL);
    let start = f64::from(thumb_start(window.start));
    let a = coordinate(rail, start, vertical);
    let b = coordinate(rail, start + f64::from(thumb), vertical);
    let mut handle = rail.shrink(2.);
    if vertical {
        handle.min.y = b;
        handle.max.y = a;
    } else {
        handle.min.x = a;
        handle.max.x = b;
    }
    draw.rect_filled(
        handle,
        4.,
        if response.hovered() || response.dragged() {
            MINT
        } else {
            signal::SCROLL
        },
    );
    let cursor = coordinate(rail, head / end, vertical);
    if vertical {
        draw.hline(rail.x_range(), cursor, (2., GOLD));
    } else {
        draw.vline(cursor, rail.y_range(), (2., GOLD));
    }
    let first_bar = (window.start / bar).floor() as u64 + 1;
    let last_bar = ((window.start + window.span).min(end) / bar).ceil() as u64;
    response.on_hover_text(format!(
        "현재 {first_bar}–{last_bar}마디 / 전체 {}마디 · 휠 또는 드래그로 이동 · Ctrl+휠로 확대/축소",
        (end / bar) as u64
    ));
}

fn timeline_wheel(input: &mut InputState) -> (f64, f32) {
    let zoom = input
        .events
        .iter()
        .map(|event| match event {
            Event::MouseWheel {
                unit,
                delta,
                modifiers,
                ..
            } if modifiers.ctrl => {
                let scale = match unit {
                    MouseWheelUnit::Line => 1.,
                    MouseWheelUnit::Point => 1. / 48.,
                    MouseWheelUnit::Page => 4.,
                };
                f64::from(delta.y) * scale
            }
            _ => 0.,
        })
        .sum();
    // 도크의 상위 스크롤 영역이 같은 휠로 채널이나 패널까지 움직이지 않게 한다.
    let scroll = if input.modifiers.is_none() {
        std::mem::take(&mut input.smooth_scroll_delta.y)
    } else {
        0.
    };
    (zoom, scroll)
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Travel {
    First,
    PreviousBar,
    PlayPause,
    NextBar,
    End,
}

const TRAVEL_BUTTONS: [(Travel, &str, &str); 5] = [
    (Travel::First, "⏮︎처음", "곡의 처음으로 이동"),
    (Travel::PreviousBar, "◀︎마디", "이전 마디 경계로 이동"),
    (
        Travel::PlayPause,
        "⏯︎재생",
        "현재 위치에서 재생 또는 일시정지",
    ),
    (Travel::NextBar, "마디▶︎", "다음 마디 경계로 이동"),
    (Travel::End, "끝⏭︎", "곡의 끝으로 이동"),
];

fn bar_target(beat: f64, bar: f64, next: bool) -> f64 {
    let relative = beat / bar;
    let boundary = if next {
        relative.floor() + 1.
    } else {
        relative.ceil() - 1.
    };
    (boundary * bar).max(0.)
}

/// 머리글이 좁아지면 탐색 묶음 전체를 다음 줄의 오른쪽에 놓는다.
fn travel_controls(
    ui: &mut Ui,
    shortcuts: &crate::app::shortcuts::Shortcuts,
    beat: &mut f64,
    idle: bool,
    playing: bool,
    enabled: bool,
) -> (bool, Option<Travel>) {
    let font = TextStyle::Button.resolve(ui.style());
    let width = |s: &str| {
        ui.painter()
            .layout_no_wrap(s.into(), font.clone(), Color32::WHITE)
            .size()
            .x
    };
    let spacing = ui.spacing();
    let required = width("시작 박")
        + spacing.interact_size.x
        + spacing.item_spacing.x * 6.
        + TRAVEL_BUTTONS
            .iter()
            .map(|(_, label, _)| width(label) + 2. * spacing.button_padding.x)
            .sum::<f32>();
    if ui.available_rect_before_wrap().width() < required {
        ui.end_row();
    }
    let size = vec2(
        ui.available_rect_before_wrap().width().max(1.),
        ui.spacing().interact_size.y,
    );
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center).with_main_wrap(true), |ui| {
        let mut action = None;
        for (kind, label, hint) in TRAVEL_BUTTONS.into_iter().rev() {
            let button = Button::selectable(kind == Travel::PlayPause && playing, label);
            let response=ui.add_enabled(enabled,button).on_hover_text(hint);
            let command=match kind{Travel::First=>Cmd::First,Travel::PreviousBar=>Cmd::BackBar,Travel::PlayPause=>Cmd::Play,Travel::NextBar=>Cmd::ForwardBar,Travel::End=>Cmd::End};
            shortcuts.tell(&response,&[command],0);
            if response.clicked(){action=Some(kind);}
        }
        let input = ui.add_enabled(idle && enabled, Number::new(beat).speed(0.25).range(0.0..=1000000.));
        shortcuts.tell(&input,&[crate::app::shortcuts::midi::Action::Seek],0);
        let label = ui.label("시작 박");
        let changed = input.labelled_by(label.id)
            .on_hover_text("녹음 스냅을 켜면 클릭한 위치를 가장 가까운 칸에 맞춥니다. 숫자를 입력하면 그 박에서 시작합니다.")
            .changed();
        (changed, action)
    }).inner
}

impl Studio {
    pub(crate) fn travel(&mut self, action: Travel, bar: f64) {
        let was_playing = self.tr.playing;
        if was_playing {
            self.stop();
        }
        let end = self.p.playback_end();
        let beat = self.tr.beat;
        self.tr.beat = match action {
            Travel::First => 0.,
            Travel::PreviousBar => bar_target(beat, bar, false),
            Travel::NextBar => bar_target(beat, bar, true).min(end).max(beat),
            Travel::End => end,
            Travel::PlayPause if !was_playing && beat >= end => 0.,
            Travel::PlayPause => beat,
        };
        // 키보드·매크로의 이동은 패널을 그리기 전에 수행된다. 자동 따라가기를 바꾸지 않고 한 번만 커서를 노출한다.
        if let Some(window) = self.timeline_views.get_mut(self.mode) {
            window.reveal_pending = true;
            self.selection_origin = None;
        }
        let play = if action == Travel::PlayPause {
            !was_playing
        } else {
            was_playing && self.tr.beat < end
        };
        if play {
            self.start(false);
        }
    }

    fn select_block(&mut self, hit: NoteDrag, modifiers: Modifiers) {
        let same_channel = hit.track == self.track;
        self.select_track(hit.track);
        if modifiers.shift && same_channel && !self.note_selection.is_empty() {
            let notes = &self.p.tracks[self.track].notes;
            let a = notes[self.selected_note].at;
            let b = notes[hit.note].at;
            self.note_selection.extend(
                notes
                    .iter()
                    .enumerate()
                    .filter(|(_, note)| (a.min(b)..=a.max(b)).contains(&note.at))
                    .map(|(index, _)| index),
            );
        } else if same_channel && (modifiers.ctrl || modifiers.command) {
            if self.note_selection.remove(&hit.note) {
                if self.selected_note == hit.note {
                    self.selected_note = self.note_selection.first().copied().unwrap_or(0);
                }
            } else {
                self.note_selection.insert(hit.note);
                self.selected_note = hit.note;
            }
        } else {
            self.selected_note = hit.note;
            self.note_selection = BTreeSet::from([hit.note]);
        }
    }

    fn delete_blocks(&mut self, indices: &BTreeSet<usize>, label: &'static str) {
        if indices.is_empty() {
            return;
        }
        self.remember_channel_edit(label);
        let mut index = 0;
        self.p.tracks[self.track].notes.retain(|_| {
            let keep = !indices.contains(&index);
            index += 1;
            keep
        });
        self.clear_note_selection();
    }

    // 자유 스냅에서도 한 칸의 길이가 필요한 스텝 입력, 커서, 트래커의 공통 기준이다.
    pub(crate) fn edit_step(&self) -> f64 {
        if self.note_snap > 0. {
            self.note_snap
        } else {
            0.25
        }
    }

    pub(crate) fn timeline_arrow(&mut self, ui: &Ui, key: Key, op: ArrowOp) -> bool {
        if !matches!(self.mode, 1 | 2)
            || self.layout_edit
            || self.tr.record
            || !(self.idle() || self.tr.playing)
            || ui.input(|i| i.pointer.primary_down())
            || Popup::is_any_open(ui.ctx())
            || ui.ctx().text_edit_focused()
        {
            return false;
        }
        let record_view = self.mode == 2;
        let grid = record_view && self.pattern_grid.view != crate::pattern_grid::View::Timeline;
        let vertical = if record_view {
            self.record_vertical
        } else {
            self.vertical
        };
        let (time, channel) = arrow_delta(key, vertical, grid);
        if (op == ArrowOp::Edit && !record_view) || (op != ArrowOp::Cursor && !self.idle()) {
            return false;
        }
        if op != ArrowOp::Extend {
            self.selection_origin = None;
        }
        let step = if !record_view {
            self.rhythm.step().unwrap_or(0.25)
        } else {
            self.pattern_grid.time_step(self.edit_step())
        };
        if op == ArrowOp::Edit {
            let pitch = if vertical || grid { channel } else { -channel };
            if self.note_selection.is_empty() {
                return false;
            }
            self.move_selected_blocks(time, pitch, step);
            return true;
        }
        if channel != 0 {
            if op == ArrowOp::Extend {
                return false;
            }
            let Some(next) = self
                .track
                .checked_add_signed(channel as isize)
                .filter(|&n| n < self.p.tracks.len())
            else {
                return false;
            };
            self.select_track(next);
            self.timeline_views[self.mode].reveal_channel_frame =
                Some(ui.ctx().cumulative_frame_nr());
            return true;
        }
        let playing = self.tr.playing;
        if playing {
            self.stop();
        }
        let from = self.tr.beat;
        let target = adjacent_step(from, step, time);
        if op == ArrowOp::Extend {
            let origin = self
                .selection_origin
                .filter(|&(t, _, last)| t == self.track && last == from)
                .map_or(from, |(_, origin, _)| origin);
            self.selection_origin = Some((self.track, origin, target));
            let index = self.timeline_data(self.rhythm.bar_beats());
            self.note_selection = index.lanes[self.track].selection_between(
                &self.p.tracks[self.track].notes,
                origin,
                target,
            );
            self.selected_note = self.note_selection.first().copied().unwrap_or(0);
        }
        self.tr.beat = target;
        self.timeline_views[self.mode].reveal_pending = true;
        if playing && target < self.p.playback_end() {
            self.start(false);
        }
        true
    }

    fn move_selected_blocks(&mut self, time: i8, pitch: i8, step: f64) {
        let notes = &self.p.tracks[self.track].notes;
        let mut shift = f64::from(time) * step;
        for &index in &self.note_selection {
            let note = &notes[index];
            shift = shift.clamp(-note.at, (1e6 - note.at).max(0.));
        }
        let pitch =
            if self.note_selection.iter().any(|&index| {
                !(0..=127).contains(&(i16::from(notes[index].key) + i16::from(pitch)))
            }) {
                0
            } else {
                pitch
            };
        if shift == 0. && pitch == 0 {
            return;
        }
        self.remember_channel_edit(if pitch != 0 {
            "음높이 변경"
        } else {
            "음표 이동"
        });
        for &index in &self.note_selection {
            let note = &mut self.p.tracks[self.track].notes[index];
            note.at += shift;
            note.key = (i16::from(note.key) + i16::from(pitch)) as u8;
        }
    }

    pub(crate) fn block_clipboard(&mut self, ui: &Ui, action: Cmd) -> bool {
        if self.mode != 2
            || !self.idle()
            || self.layout_edit
            || ui.ctx().text_edit_focused()
            || Popup::is_any_open(ui.ctx())
            || ui.ctx().memory(|m| m.top_modal_layer().is_some())
            || ui.input(|i| i.pointer.primary_down())
        {
            return false;
        }
        self.selection_origin = None;
        if matches!(action, Cmd::CopyBlocks | Cmd::CutBlocks) {
            if self.note_selection.is_empty() {
                return false;
            }
            let notes = &self.p.tracks[self.track].notes;
            let mut copied: Vec<_> = self
                .note_selection
                .iter()
                .map(|&index| notes[index].clone())
                .collect();
            copied.sort_by(|a, b| a.at.total_cmp(&b.at));
            let origin = self.pattern_grid.origin(copied[0].at);
            for note in &mut copied {
                note.at -= origin;
            }
            self.status = crate::app::Status::Message(format!("음표 {}개 복사됨", copied.len()));
            self.note_clipboard = copied;
            ui.ctx().copy_text(NOTE_CLIPBOARD_LABEL.to_owned());
            if action == Cmd::CutBlocks {
                self.delete_blocks(&self.note_selection.clone(), "음표 잘라내기");
                self.status = crate::app::Status::Message(format!(
                    "음표 {}개 잘라냄",
                    self.note_clipboard.len()
                ));
            }
        } else if action == Cmd::PasteBlocks && !self.note_clipboard.is_empty() {
            let mut pasted = self.note_clipboard.clone();
            for note in &mut pasted {
                note.at += self.tr.beat;
            }
            self.remember_channel_edit("음표 붙여넣기");
            let notes = &mut self.p.tracks[self.track].notes;
            let first = notes.len();
            let count = pasted.len();
            notes.extend(pasted);
            self.selected_note = first;
            self.note_selection = (first..notes.len()).collect();
            self.status = crate::app::Status::Message(format!("음표 {count}개 붙여넣음"));
        } else {
            return false;
        }
        true
    }

    // 마우스 편집의 미확정 변경까지 검사한 뒤 화면과 키보드가 같은 인덱스를 공유한다.
    pub(crate) fn timeline_data(&mut self, bar: f64) -> Arc<Index> {
        let revision = self.history.node_id();
        if self.history.has_pending_edits()
            || self.timeline_index.as_ref().is_some_and(|idx| {
                idx.revision != revision || idx.bar != bar || idx.lanes.len() != self.p.tracks.len()
            })
        {
            self.timeline_index = None;
        }
        self.timeline_index
            .get_or_insert_with(|| Arc::new(Index::new(&self.p, revision, bar)))
            .clone()
    }

    pub fn timeline(&mut self, ui: &mut Ui) {
        let idle = self.idle();
        let live = self.mode == 1;
        let meter = self.rhythm.meter;
        let bar = self.rhythm.bar_beats();
        let view_index = self.mode.min(2);
        let can_travel = !self.layout_edit && (idle || (self.tr.playing && !self.tr.record));
        let direction = if live {
            &mut self.vertical
        } else {
            &mut self.record_vertical
        };
        let window = &mut self.timeline_views[view_index];
        let record_view = self.mode == 2;
        let editable = record_view && idle && !self.layout_edit;
        let erase_enabled = live && idle && !self.layout_edit;
        let mut reveal = false;
        let (changed, action) = ui
            .horizontal_wrapped(|ui| {
                let heading = ui.strong(match self.mode {
                    1 => "연주 타임라인",
                    2 => "기록 타임라인",
                    _ => "타임라인",
                });
                if heading.hovered() && (live || record_view) {
                    let grid = record_view
                        && self.pattern_grid.view != crate::pattern_grid::View::Timeline;
                    let mut commands = Vec::new();
                    for &(key, cursor, extend, edit) in ARROW_BINDINGS {
                        commands.push(cursor);
                        if arrow_delta(key, *direction, grid).0 != 0 {
                            commands.push(extend);
                        }
                        if record_view {
                            commands.push(edit);
                        }
                    }
                    self.shortcuts.tell(&heading, &commands, 0);
                }
                ui.add_enabled_ui(!self.layout_edit && idle, |ui| {
                    use crate::pattern_grid::View;
                    let view = &mut self.pattern_grid.view;
                    for (v, name) in [(false, "가로"), (true, "세로")] {
                        if ui
                            .selectable_label(
                                (!record_view || *view == View::Timeline) && *direction == v,
                                name,
                            )
                            .clicked()
                        {
                            *direction = v;
                            if record_view {
                                *view = View::Timeline;
                            }
                        }
                    }
                    if record_view {
                        ui.selectable_value(view, View::Steps, "트래커")
                            .on_hover_text("음계 · 악기 번호 · 강도(16진수)");
                        ui.selectable_value(view, View::Patterns, "패턴");
                    }
                });
                if ui
                    .checkbox(&mut window.follow, "재생 위치 따라가기")
                    .changed()
                {
                    reveal = window.follow;
                }
                if record_view {
                    let current = SNAP_STEPS
                        .iter()
                        .find(|(step, _)| *step == self.note_snap)
                        .unwrap();
                    ui.label("스냅");
                    ComboBox::from_id_salt("note-snap")
                        .width(64.)
                        .selected_text(current.1)
                        .show_ui(ui, |ui| {
                            for &(step, name) in SNAP_STEPS {
                                ui.selectable_value(&mut self.note_snap, step, name);
                            }
                        });
                }
                travel_controls(
                    ui,
                    &self.shortcuts,
                    &mut self.tr.beat,
                    idle,
                    self.tr.playing,
                    can_travel,
                )
            })
            .inner;
        let vertical = *direction;
        if let Some(action) = action {
            self.travel(action, bar);
        }
        let window = &mut self.timeline_views[view_index];
        reveal |= changed;
        reveal |= std::mem::take(&mut window.reveal_pending);
        let head = self.tr.beat;
        let reveal_channel = window.reveal_channel(ui);
        if record_view && self.pattern_grid.view != crate::pattern_grid::View::Timeline {
            let follow = window.follow;
            if reveal || reveal_channel {
                self.pattern_grid.reveal();
            }
            crate::pattern_grid::show(self, ui, bar, follow);
            return;
        }
        let index = self.timeline_data(bar);
        let window = &mut self.timeline_views[view_index];
        let mut extent = index.extent.clone();
        extent.end = extent.end.max((head / bar).ceil() * bar);
        for (track, key) in self.tr.recording_pitches() {
            extent.low = extent.low.min(key / 12 * 12);
            extent.high = extent.high.max((key / 12 * 12).saturating_add(11).min(127));
            extent.track_keys[track] |= 1u128 << key;
        }
        window.clamp(extent.end);
        if reveal || (window.follow && self.tr.playing) {
            window.follow_head(head, vertical, extent.end);
        }

        let font = FontId::monospace(signal::NOTE_SIZE);
        // C♯-1 is a longest label in the MIDI range for this monospace font.
        let label_size = ui
            .painter()
            .layout_no_wrap(note_name(1), font.clone(), WELL)
            .size();
        let block = (label_size + vec2(6., 2.)).ceil();
        let slot = if vertical { block.x } else { block.y } + 2.;
        let width = ui.available_width().max(90.);
        let available_height = (ui
            .available_rect_before_wrap()
            .intersect(ui.clip_rect())
            .height()
            - 4.)
            .max(100.);
        let range = channel_range(extent.track_keys[self.track]);
        let pitch_count = range.clone().count();
        let slots = &index.slots;
        let slot_size = if vertical { block.x } else { block.y };
        let conductor_size = slot_size * slots.len() as f32;
        let cross_space = if vertical {
            width - 57.
        } else {
            available_height - 44.
        };
        // Large command stacks scroll with the tracks so every column remains reachable.
        let scroll_conductor = vertical && conductor_size > cross_space * 0.5;
        let lane_sizes = channel_sizes(
            extent.track_keys.len(),
            self.track,
            (cross_space - conductor_size).max((4. * slot_size).min(cross_space)),
            slot_size,
            pitch_count,
        );
        let lanes_length: f32 = lane_sizes.iter().sum();
        let height = if vertical {
            available_height
        } else {
            lanes_length + conductor_size + 44.
        };
        let (_, outer) = ui.allocate_space(vec2(width, height));
        let mut chart = outer;
        let mut rail = outer;
        if vertical {
            rail.min.x = outer.right() - 14.;
            rail.min.y += 26.;
            chart.max.x = rail.left() - 5.;
        } else {
            rail.max.y = outer.top() + 14.;
            rail.min.x += 92_f32.min(width * 0.30);
            chart.min.y = rail.bottom() + 4.;
        }
        let mut plot = chart;
        plot.min.y += 26.;
        plot.min.x += if vertical {
            38.
        } else {
            92_f32.min(width * 0.30)
        };
        let track_view = plot;
        let mut conductor = plot;
        if vertical {
            conductor.max.x = conductor.left() + conductor_size;
            if !scroll_conductor {
                plot.min.x = conductor.right();
            }
        } else {
            conductor.max.y = conductor.top() + conductor_size;
            plot.min.y = conductor.bottom();
        }
        let mut x_offset = 0.;
        let scroll_length = lanes_length + if scroll_conductor { conductor_size } else { 0. };
        if vertical && scroll_length > plot.width() + 0.5 {
            // Keep the time ruler and the song scrollbar in place when panning through channels.
            let strip = Rect::from_min_max(pos2(plot.left(), plot.bottom() - 16.), plot.max);
            plot.max.y = strip.top() - 2.;
            rail.max.y = plot.bottom();
            conductor.max.y = plot.bottom();
            chart.max.y = plot.bottom();
            let mut strip_ui = ui.new_child(UiBuilder::new().max_rect(strip));
            strip_ui.spacing_mut().scroll = style::ScrollStyle::solid();
            let scroll = ScrollArea::horizontal()
                .id_salt("timeline-channels")
                .min_scrolled_width(0.)
                .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysVisible)
                .show(&mut strip_ui, |ui| {
                    ui.set_min_width(scroll_length);
                    if reveal_channel {
                        let x = ui.min_rect().left()
                            + lane_sizes[..self.track].iter().sum::<f32>()
                            + if scroll_conductor { conductor_size } else { 0. };
                        ui.scroll_to_rect(
                            Rect::from_min_size(
                                pos2(x, strip.top()),
                                vec2(lane_sizes[self.track], strip.height()),
                            ),
                            None,
                        );
                    }
                });
            x_offset = scroll.state.offset.x;
        }
        if scroll_conductor {
            conductor = conductor.translate(vec2(-x_offset, 0.));
            plot.min.x = conductor
                .right()
                .clamp(track_view.left(), track_view.right());
        }
        let conductor_view = conductor.intersect(track_view);
        let response = ui.interact(
            chart,
            ui.id().with("timeline-plot"),
            if editable || erase_enabled {
                Sense::click_and_drag()
            } else {
                Sense::click()
            },
        );
        let gesture = response.id.with("note-drag");
        if (response.hovered() || ui.rect_contains_pointer(rail))
            && !ui.input(|i| i.pointer.any_down())
            && let Some(pointer) = ui.input(|i| i.pointer.hover_pos())
        {
            let (zoom, scroll) = ui.input_mut(timeline_wheel);
            if zoom != 0. {
                window.zoom(zoom, fraction(plot, pointer, vertical), extent.end);
            } else if scroll != 0. {
                window.scroll(scroll, plot, vertical, extent.end, self.tr.playing);
            }
        }
        scrollbar(ui, rail, vertical, window, extent.end, head, bar);
        let start = window.start;
        let span = window.span;
        let pos = |beat: f64| coordinate(plot, (beat - start) / span, vertical);
        let beat_at = |point: Pos2| start + fraction(plot, point, vertical) * span;
        let draw = ui.painter_at(chart);
        draw.rect_filled(chart, 4., WELL);
        let pixels = if vertical {
            plot.height()
        } else {
            plot.width()
        };
        let pulse = meter.pulse_beats();
        let pulses_per_bar = i64::from(meter.pulses_per_bar());
        let pulse_pixels = pixels * (pulse / span) as f32;
        let mut stride = 1;
        while pulse_pixels * (stride as f32) < 9. {
            stride *= 2;
        }
        let mut label_step = pulses_per_bar;
        while pulse_pixels * (label_step as f32) < 40. {
            label_step *= 2;
        }
        let first = (start / (stride as f64 * pulse)).ceil() as i64 * stride;
        for beat in (first..=((start + span) / pulse).floor() as i64).step_by(stride as usize) {
            let point = pos(beat as f64 * pulse);
            let stroke = (
                1.,
                if beat % pulses_per_bar == 0 {
                    signal::BAR
                } else {
                    signal::GRID
                },
            );
            if vertical {
                draw.hline(plot.x_range(), point, stroke);
            } else {
                draw.vline(point, plot.y_range(), stroke);
            }
            if beat % label_step == 0 {
                let label = if vertical {
                    pos2(
                        chart.left() + 2.,
                        (point - 8.).clamp(plot.top(), plot.bottom() - 15.),
                    )
                } else {
                    pos2(point + 2., chart.top() + 3.)
                };
                draw.text(
                    label,
                    Align2::LEFT_TOP,
                    format!("{:02}", beat / pulses_per_bar + 1),
                    FontId::monospace(CAPTION),
                    GOLD,
                );
            }
        }

        let notes = draw.with_clip_rect(plot.intersect(draw.clip_rect()));
        let mut edge = if vertical {
            if scroll_conductor {
                conductor.right()
            } else {
                plot.left() - x_offset
            }
        } else {
            plot.top()
        };
        let mut active = ui.data(|data| data.get_temp::<NoteGesture>(gesture));
        let was_dragging = active.is_some();
        let clicked = response.interact_pointer_pos().filter(|_| {
            response.clicked_by(PointerButton::Primary)
                && !was_dragging
                && !self.tr.record
                && !self.layout_edit
        });
        let ruler = if vertical {
            Rect::from_min_max(
                pos2(chart.left(), plot.top()),
                pos2(track_view.left(), plot.bottom()),
            )
        } else {
            Rect::from_min_max(pos2(plot.left(), chart.top()), track_view.right_top())
        };
        let mut cursor_target = clicked
            .filter(|pt| idle && ruler.contains(*pt))
            .map(beat_at);
        let ctrl = ui.input(|i| i.modifiers.ctrl);
        let drag_start = (editable || (erase_enabled && ctrl))
            && response.drag_started_by(PointerButton::Primary);
        let drag_origin = drag_start
            .then(|| ui.input(|i| i.pointer.press_origin()))
            .flatten();
        let mut current_lane = Rect::NOTHING;
        let mut blocks = Vec::new();
        let pointer = if drag_start {
            ui.input(|i| i.pointer.press_origin())
        } else {
            clicked.or(response.hover_pos())
        };
        let mut hit_note = None;
        let hover_point = response.hover_pos().filter(|pt| plot.contains(*pt));
        let mut hover_pitches = Vec::new();
        let mut labels: [Option<Arc<Galley>>; 128] = std::array::from_fn(|_| None);
        let mut selected_track = None;
        let control_header = if vertical {
            Rect::from_min_max(
                pos2(conductor_view.left(), chart.top()),
                conductor_view.right_top(),
            )
        } else {
            Rect::from_min_max(pos2(chart.left(), conductor.top()), conductor.left_bottom())
        };
        let mut hovered_command = None;
        if conductor_view.is_positive() {
            draw.with_clip_rect(draw.clip_rect().intersect(control_header))
                .text(
                    control_header.center(),
                    Align2::CENTER_CENTER,
                    if vertical { "00" } else { "00  곡 제어" },
                    font.clone(),
                    MINT,
                );
            let paint = ui.painter_at(conductor_view);
            paint.rect_filled(conductor_view, 0., signal::CONDUCTOR);
            let pointer = clicked
                .or(response.hover_pos())
                .filter(|pt| conductor_view.contains(*pt));
            let commands = ConductorView {
                paint: &paint,
                window,
                block,
                vertical,
                controls: &self.p.controls,
                pointer,
            };
            for (i, ids) in slots.iter().enumerate() {
                let mut lane = conductor;
                if vertical {
                    lane.min.x += i as f32 * slot_size;
                    lane.max.x = lane.left() + slot_size;
                } else {
                    lane.min.y += i as f32 * slot_size;
                    lane.max.y = lane.top() + slot_size;
                }
                if lane.intersects(paint.clip_rect())
                    && let Some(hit) = commands.draw_lane(lane, ids)
                {
                    hovered_command = Some(hit);
                }
            }
        }
        if let Some(ids) = &hovered_command {
            response.clone().on_hover_ui(|ui| {
                for &id in ids.iter().take(8) {
                    ui.label(command_label(&self.p.controls[id]));
                }
                if ids.len() > 8 {
                    ui.label(format!("외 {}개", ids.len() - 8));
                }
                if editable {
                    ui.label("클릭하여 편집");
                }
            });
        }
        if response
            .hover_pos()
            .is_some_and(|pt| control_header.contains(pt))
        {
            response.clone().on_hover_text("00 · 곡 제어");
        }
        let command_point = response
            .interact_pointer_pos()
            .filter(|pt| conductor_view.contains(*pt));
        let mut menu_target =
            command_point.map(|pt| (None, snap_beat(beat_at(pt), self.note_snap)));
        if let Some(pt) = clicked.filter(|pt| idle && conductor_view.contains(*pt)) {
            if let Some(ids) = hovered_command {
                cursor_target = Some(self.p.controls[ids[0]].beat);
                if editable {
                    self.command_editor = Some(CommandEditor::pick(ids, &self.p));
                }
            } else {
                cursor_target = Some(beat_at(pt));
            }
        }
        let recording_step = self.rhythm.step();
        let grid = if live {
            // 시작 위치를 고를 때는 곡 격자, 녹음 중에는 첫 음이나 점프에서 시작한 격자를 표시한다.
            let origin = if self.tr.record {
                self.tr.recording_origin()
            } else {
                0.
            };
            recording_step.map(|step| (origin, step))
        } else {
            (editable && self.note_snap > 0.).then_some((0., self.note_snap))
        };
        // 음표 배경은 한 번에 그리고, 텍스트와 선택 테두리는 기존 순서로 위에 얹는다.
        let mut gpu = crate::acceleration::Batch::new(&notes, plot)
            .map(|batch| (notes.add(Shape::Noop), batch));
        for (i, track) in self.p.tracks.iter().enumerate() {
            let color = if i == self.track { GOLD } else { MINT };
            let mut lane = plot;
            let (label, text) = if vertical {
                lane.min.x = edge;
                edge += lane_sizes[i];
                lane.max.x = edge;
                if lane.right() <= plot.left() || lane.left() >= plot.right() {
                    continue;
                }
                notes.vline(lane.left(), plot.y_range(), (1., signal::GRID));
                (
                    pos2(lane.left() + 3., chart.top() + 3.),
                    format!("{:02}", i + 1),
                )
            } else {
                lane.min.y = edge;
                edge += lane_sizes[i];
                lane.max.y = edge;
                if reveal_channel && i == self.track {
                    ui.scroll_to_rect(lane, None);
                }
                draw.hline(chart.x_range(), lane.top(), (1., signal::GRID));
                (
                    pos2(chart.left() + 4., lane.top() + 8.),
                    track.name.chars().take(11).collect(),
                )
            };
            let header = if vertical {
                Rect::from_min_max(
                    pos2(lane.left().max(plot.left()), chart.top()),
                    lane.right_top(),
                )
            } else {
                Rect::from_min_max(pos2(chart.left(), lane.top()), lane.left_bottom())
            };
            draw.with_clip_rect(header.intersect(draw.clip_rect()))
                .text(
                    label,
                    Align2::LEFT_TOP,
                    text,
                    FontId::proportional(CAPTION),
                    color,
                );
            if clicked
                .is_some_and(|pt| header.contains(pt) || (plot.contains(pt) && lane.contains(pt)))
            {
                selected_track = Some(i);
            }
            if i == self.track {
                current_lane = lane.intersect(notes.clip_rect());
            }
            if i == self.track
                && let Some((origin, step)) = grid
                && f64::from(pixels) * step / span >= 8.
            {
                for tick in ((start - origin) / step).ceil() as i64
                    ..=((start + span - origin) / step).floor() as i64
                {
                    let beat = origin + tick as f64 * step;
                    if (beat / pulse - (beat / pulse).round()).abs() < 1e-8 {
                        continue;
                    }
                    let stroke = (1., signal::SUBDIVISION);
                    if vertical {
                        notes.hline(lane.x_range(), pos(beat), stroke);
                    } else {
                        notes.vline(pos(beat), lane.y_range(), stroke);
                    }
                }
            }
            if let Some(pt) = response
                .interact_pointer_pos()
                .filter(|pt| lane.contains(*pt) && plot.contains(*pt))
            {
                menu_target = Some((Some(i), snap_beat(beat_at(pt), self.note_snap)));
            }
            let inner = ((if vertical {
                lane.width()
            } else {
                lane.height()
            }) - 2. * LANE_PADDING)
                .max(0.);
            let preview = self
                .tr
                .recording_preview(i, &track.notes, start, start + span);
            let hits = match &preview {
                Some(notes) => notes.iter().enumerate().collect(),
                None => index.lanes[i].visible(&track.notes, start, start + span),
            };
            let mut visible: Vec<_> = hits
                .into_iter()
                .map(|(index, note)| {
                    let label = labels[usize::from(note.key)]
                        .get_or_insert_with(|| {
                            draw.layout_no_wrap(note_name(note.key), font.clone(), WELL)
                        })
                        .clone();
                    VisibleNote {
                        index,
                        note,
                        width: (label.size().x + 6.).ceil(),
                        label,
                        offset: if i == self.track {
                            let inset = slot.min(inner) * 0.5;
                            inset
                                + f32::from(note.key - range.start()) / (pitch_count - 1) as f32
                                    * (inner - 2. * inset)
                        } else {
                            extent.pitch_offset(i, note.key, inner, slot)
                        },
                    }
                })
                .collect();
            let slots = if i == self.track {
                pitch_count
            } else {
                extent.track_keys[i].count_ones() as usize
            };
            if inner < slots as f32 * slot {
                fit_chords(&mut visible, inner, vertical, block.y);
            }
            // 겹치는 음표는 나중 블록이 앞 블록의 글자까지 덮어야 한다.
            // 시간 순서가 흐트러진 편집 중에는 해당 레인의 나머지를 순서대로 그린다.
            let mut active_blocks = Vec::<Rect>::new();
            let mut last_onset = f32::NEG_INFINITY;
            let mut can_batch = gpu.is_some();
            for VisibleNote {
                index,
                note,
                label,
                width: label_width,
                offset,
            } in visible
            {
                let a = pos(note.at.max(start));
                let b = pos((note.at + note.len).min(start + span));
                let rect = if vertical {
                    let x = lane.left() + LANE_PADDING + offset;
                    vertical_note_rect(x, vec2(label_width.min(inner), block.y), a, b, lane)
                } else {
                    let y = lane.bottom() - LANE_PADDING - offset;
                    let width = (b - a).max(label_width).min(plot.width());
                    let height = block.y.min(inner);
                    Rect::from_min_size(
                        pos2(a.min(plot.right() - width), y - height / 2.),
                        vec2(width, height),
                    )
                };
                if i == self.track && (editable || erase_enabled) {
                    let clipped = rect.intersect(current_lane);
                    if clipped.is_positive() {
                        blocks.push((index, clipped));
                    }
                }
                let erased = matches!(&active, Some(NoteGesture::Erase { hits, .. })
                    if i == self.track && hits.contains(&index));
                let ink = if erased {
                    color.gamma_multiply(0.36)
                } else {
                    color
                };
                let time = |r: Rect| if vertical { -r.bottom() } else { r.left() };
                let onset = time(rect);
                can_batch &= onset >= last_onset && active_blocks.len() < 128;
                last_onset = onset;
                let mut covered = false;
                if can_batch {
                    active_blocks.retain(|r| {
                        if vertical {
                            -r.top() > onset
                        } else {
                            r.right() > onset
                        }
                    });
                    covered = active_blocks
                        .iter()
                        .any(|r| r.intersect(rect).is_positive());
                    active_blocks.push(rect);
                }
                if can_batch
                    && !covered
                    && let Some((_, batch)) = &mut gpu
                {
                    batch.rect(rect, 2., ink);
                } else {
                    notes.rect_filled(rect, 2., ink);
                }
                // 음이름과 길이 조절 핸들을 가리지 않을 때만 곡선 표시를 붙인다.
                if note.pitch_curve.is_some() {
                    let marker = if vertical
                        && rect.height() > label.size().y + 30.
                        && rect.width() >= 14.
                    {
                        Some(pos2(rect.center().x, rect.bottom() - 8.))
                    } else if !vertical
                        && rect.width() > label.size().x + 38.
                        && rect.height() >= 10.
                    {
                        Some(pos2(rect.left() + 11., rect.center().y))
                    } else {
                        None
                    };
                    if let Some(center) = marker {
                        let path = [(-5., 3.), (-2., 3.), (2., -3.), (5., -3.)]
                            .map(|(x, y)| center + vec2(x, y));
                        for pair in path.windows(2) {
                            notes.line_segment([pair[0], pair[1]], (1.25, WELL));
                        }
                    }
                }
                let label_pos = rect.center() - label.size() * 0.5;
                if label.size().x <= rect.width() && label.size().y <= rect.height() {
                    notes.galley(label_pos, label, WELL);
                } else {
                    notes
                        .with_clip_rect(notes.clip_rect().intersect(rect))
                        .galley(label_pos, label, WELL);
                }
                if hover_point.is_some_and(|pt| rect.contains(pt)) {
                    hover_pitches.push(note.key);
                }
                let end_visible = note.at + note.len <= start + span;
                if preview.is_none()
                    && i == self.track
                    && self.note_selection.contains(&index)
                    && (record_view || live && idle)
                {
                    notes.rect_stroke(rect, 2., (1.5, Color32::WHITE), StrokeKind::Inside);
                    if editable && end_visible {
                        if vertical {
                            notes.hline(rect.x_range(), rect.top() + 1., (2., WELL));
                        } else {
                            notes.vline(rect.right() - 1., rect.y_range(), (2., WELL));
                        }
                    }
                }
                if record_view
                    && let Some(pt) = pointer.filter(|pt| plot.contains(*pt) && rect.contains(*pt))
                {
                    let (distance, size) = if vertical {
                        (pt.y - rect.top(), rect.height())
                    } else {
                        (rect.right() - pt.x, rect.width())
                    };
                    hit_note = Some(NoteDrag {
                        track: i,
                        note: index,
                        at: note.at,
                        len: note.len,
                        resize: end_visible && distance <= (size * 0.4).min(7.),
                        origin: pt,
                        beats_per_point: span / f64::from(pixels),
                        vertical,
                    });
                }
            }
        }
        if let Some((slot, batch)) = gpu {
            notes.set(slot, batch.shape());
        }
        if editable {
            let key = response.id.with("mix-menu-position");
            if response.secondary_clicked() {
                ui.data_mut(|d| {
                    d.remove::<(Option<usize>, f64)>(key);
                    if let Some(target) = menu_target {
                        d.insert_temp(key, target);
                    }
                });
            }
            if let Some((track, beat)) = ui
                .data(|d| d.get_temp::<(Option<usize>, f64)>(key))
                .filter(|(i, _)| i.is_none_or(|i| i < self.p.tracks.len()))
            {
                response.context_menu(|ui| self.timeline_command_menu(ui, track, beat));
            }
        }
        if vertical && edge < plot.right() {
            notes.vline(edge, plot.y_range(), (1., signal::GRID));
        }
        if hover_pitches.len() > 1 {
            hover_pitches.sort_unstable();
            hover_pitches.dedup();
            response.clone().on_hover_text(
                hover_pitches
                    .into_iter()
                    .map(note_name)
                    .collect::<Vec<_>>()
                    .join(" · "),
            );
        }
        if record_view {
            if editable
                && response.dragged_by(PointerButton::Primary)
                && let Some(origin) = ui
                    .input(|i| i.pointer.press_origin())
                    .filter(|pt| ruler.contains(*pt))
                && let Some(pt) = response.interact_pointer_pos()
            {
                let [a, b] = [origin, pt].map(|p| snap_beat(beat_at(p), self.note_snap).max(0.));
                self.song_range.span = [a.min(b), a.max(b)];
            }
            let [a, b] = self.song_range.span;
            if b > a && b > start && a < start + span {
                let (a, b) = (pos(a.max(start)), pos(b.min(start + span)));
                let selected = if vertical {
                    Rect::from_min_max(pos2(chart.left(), a), pos2(plot.right(), b))
                } else {
                    Rect::from_min_max(pos2(a, chart.top()), pos2(b, plot.bottom()))
                };
                draw.rect_filled(selected, 0., MINT.gamma_multiply(0.16));
                draw.rect_stroke(selected, 0., (1., MINT), StrokeKind::Inside);
            }
            if response.hover_pos().is_some_and(|pt| ruler.contains(pt)) {
                response
                    .clone()
                    .on_hover_text("드래그로 모든 채널 선택 · 상단 구간 메뉴에서 잘라내기");
            }
        }
        if (start..=start + span).contains(&head) {
            if vertical {
                draw.hline(track_view.left()..=plot.right(), pos(head), (2., GOLD));
            } else {
                draw.vline(pos(head), conductor.top()..=plot.bottom(), (2., GOLD));
            }
        }
        if let Some(origin) = drag_origin.filter(|pt| current_lane.contains(*pt)) {
            response.request_focus();
            active = if erase_enabled {
                Some(NoteGesture::Erase {
                    previous: origin,
                    hits: BTreeSet::new(),
                })
            } else if let Some(hit) = hit_note.filter(|hit| hit.track == self.track) {
                if !self.note_selection.contains(&hit.note) {
                    self.select_block(hit, Modifiers::NONE);
                }
                self.selected_note = hit.note;
                let starts = self
                    .note_selection
                    .iter()
                    .map(|&index| (index, self.p.tracks[self.track].notes[index].at))
                    .collect();
                Some(NoteGesture::Move {
                    hit,
                    starts,
                    remembered: false,
                })
            } else {
                Some(NoteGesture::Select { origin })
            };
        }
        if clicked.is_some() {
            if let Some(hit) = hit_note.filter(|_| record_view) {
                response.request_focus();
                self.select_block(hit, ui.input(|i| i.modifiers));
            } else if let Some(index) = selected_track {
                self.select_track(index);
                if editable {
                    self.clear_note_selection();
                    response.request_focus();
                }
                if let Some(point) = clicked.filter(|pt| idle && plot.contains(*pt)) {
                    cursor_target = Some(beat_at(point));
                }
            }
        }
        if let Some(beat) = cursor_target {
            self.tr.beat = snap_beat(beat, recording_step.unwrap_or(0.));
        }

        if editable && let Some(hit) = hit_note {
            ui.ctx().set_cursor_icon(if !hit.resize {
                CursorIcon::Grab
            } else if vertical {
                CursorIcon::ResizeVertical
            } else {
                CursorIcon::ResizeHorizontal
            });
        }
        let stopped = response.drag_stopped_by(PointerButton::Primary);
        if (editable || erase_enabled)
            && let Some(active) = &mut active
            && let Some(point) = response
                .interact_pointer_pos()
                .or_else(|| ui.input(|i| i.pointer.latest_pos()))
        {
            match active {
                NoteGesture::Select { origin } => {
                    let area = Rect::from_two_pos(*origin, point).intersect(current_lane);
                    notes.rect_filled(area, 0., MINT.gamma_multiply(0.15));
                    notes.rect_stroke(area, 0., (1., MINT), StrokeKind::Inside);
                    if stopped {
                        self.clear_note_selection();
                        self.note_selection.extend(
                            blocks
                                .iter()
                                .filter(|(_, rect)| area.intersects(*rect))
                                .map(|(index, _)| *index),
                        );
                        if let Some(&first) = self.note_selection.iter().min_by(|a, b| {
                            self.p.tracks[self.track].notes[**a]
                                .at
                                .total_cmp(&self.p.tracks[self.track].notes[**b].at)
                        }) {
                            self.selected_note = first;
                        }
                    }
                }
                NoteGesture::Erase { previous, hits } => {
                    hits.extend(
                        blocks
                            .iter()
                            .filter(|(_, rect)| stroke_hits(*rect, *previous, point))
                            .map(|(index, _)| *index),
                    );
                    *previous = point;
                    if stopped {
                        self.delete_blocks(hits, "음표 지우개");
                    }
                }
                NoteGesture::Move {
                    hit,
                    starts,
                    remembered,
                } => {
                    let (at, len) = hit.timing(point, self.note_snap);
                    let shift = starts.iter().fold(at - hit.at, |delta, &(_, start)| {
                        delta.clamp(-start, (1e6 - start).max(0.))
                    });
                    let changed = starts.iter().any(|&(index, start)| {
                        let note = &self.p.tracks[hit.track].notes[index];
                        if hit.resize {
                            note.len != len
                        } else {
                            note.at != start + shift
                        }
                    });
                    if changed {
                        if !*remembered {
                            self.remember_channel_edit(if hit.resize {
                                "음표 길이 변경"
                            } else {
                                "음표 이동"
                            });
                            *remembered = true;
                        }
                        self.timeline_index = None;
                        for &(index, start) in starts.iter() {
                            let note = &mut self.p.tracks[hit.track].notes[index];
                            if hit.resize {
                                note.len = len;
                            } else {
                                note.at = start + shift;
                            }
                        }
                    }
                }
            }
        }
        if editable && response.has_focus() {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    response.id,
                    EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        ..Default::default()
                    },
                )
            });
        }
        let keep_dragging = !stopped && ui.input(|i| i.pointer.primary_down());
        ui.data_mut(|data| {
            if let Some(active) = active.filter(|_| keep_dragging) {
                data.insert_temp(gesture, active);
            } else {
                data.remove::<NoteGesture>(gesture);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Note;

    #[test]
    fn indexed_selection_matches_scan_in_unsorted_polyphonic_track() {
        // 시작 박 순서가 섞이고 긴 음이 짧은 음을 덮어도 선택 결과는 원래 배열 번호다.
        let notes: Vec<_> = (0..8192)
            .map(|i| Note {
                at: ((i * 101) % 1024) as f64 / 3.,
                len: if i % 211 == 0 { 15. } else { 1. / 3. },
                key: 60,
                strength: 0.8,
                patch: None,
                articulation: None,
                pitch_curve: None,
            })
            .collect();
        let lane = LaneIndex::new(&notes);
        for i in 0..64 {
            let a = (i * 17) as f64 / 3.;
            let b = a + (i % 5) as f64 / 3.;
            let expected = notes
                .iter()
                .enumerate()
                .filter_map(|(id, n)| (n.at <= b + 1e-9 && n.at + n.len > a + 1e-9).then_some(id))
                .collect::<BTreeSet<_>>();
            assert_eq!(lane.selection_between(&notes, a, b), expected);
            assert_eq!(lane.selection_between(&notes, b, a), expected);
        }
    }

    #[test]
    #[ignore = "release 모드에서 대형 채널의 반복 선택 비용을 비교할 때만 실행"]
    fn benchmark_shift_selection() {
        use std::{hint::black_box, time::Instant};
        let notes = (0..100_000)
            .map(|i| Note {
                at: (i / 4) as f64 * 0.25,
                len: 1.,
                key: 60 + (i % 4) as u8,
                strength: 0.8,
                patch: None,
                articulation: None,
                pitch_curve: None,
            })
            .collect::<Vec<_>>();
        let started = Instant::now();
        let lane = LaneIndex::new(&notes);
        let build = started.elapsed();
        let measure = |select: &dyn Fn(f64, f64) -> BTreeSet<usize>| {
            let started = Instant::now();
            let mut selections = Vec::with_capacity(512);
            for i in 0..512 {
                let from = f64::from(i * 11);
                selections.push(black_box(select(from, from + 1.)));
            }
            (started.elapsed(), selections)
        };
        let (scan, expected) = measure(&|from, to| {
            notes
                .iter()
                .enumerate()
                .filter_map(|(i, n)| (n.at <= to + 1e-9 && n.at + n.len > from + 1e-9).then_some(i))
                .collect()
        });
        let (indexed, actual) = measure(&|from, to| lane.selection_between(&notes, from, to));
        assert_eq!(expected, actual);
        eprintln!("100k notes, 512 ranges: build={build:?}, scan={scan:?}, indexed={indexed:?}");
    }

    #[test]
    fn arrow_axes_follow_time_and_channel_order_in_each_view() {
        for (vertical, grid, later, next) in [
            (false, false, Key::ArrowRight, Key::ArrowDown),
            (true, false, Key::ArrowUp, Key::ArrowRight),
            (true, true, Key::ArrowDown, Key::ArrowRight),
            (false, true, Key::ArrowDown, Key::ArrowRight),
        ] {
            assert_eq!(arrow_delta(later, vertical, grid), (1, 0));
            assert_eq!(arrow_delta(next, vertical, grid), (0, 1));
        }
    }

    #[test]
    fn cursor_moves_to_first_grid_line_in_requested_direction() {
        assert_eq!(adjacent_step(1.1, 0.25, -1), 1.);
        assert_eq!(adjacent_step(1.1, 0.25, 1), 1.25);
        assert_eq!(adjacent_step(1., 0.25, -1), 0.75);
        assert_eq!(adjacent_step(0., 0.25, -1), 0.);
        let step = 1. / 3.;
        let mut at = 0.;
        for i in 1..=1024 {
            at = adjacent_step(at, step, 1);
            assert_eq!(at, i as f64 * step);
        }
        for _ in 0..1024 {
            at = adjacent_step(at, step, -1);
        }
        assert_eq!(at, 0.);
    }

    #[test]
    fn shift_selection_includes_sounding_chord_and_contracts_to_anchor() {
        let note = |at, len, key| Note {
            at,
            len,
            key,
            strength: 0.8,
            patch: None,
            articulation: None,
            pitch_curve: None,
        };
        // 인덱스와 시간 순서가 달라도 끝난 음은 제외하고 경계에서 시작한 음은 포함한다.
        let notes = [
            note(1., 0.5, 60),
            note(0., 1., 60),
            note(0.5, 1., 64),
            note(1.1, 0.05, 67),
            note(1.5, 0.5, 72),
        ];
        let index = LaneIndex::new(&notes);
        let range = |a, b| index.selection_between(&notes, a, b);
        assert_eq!(range(1., 1.), BTreeSet::from([0, 2]));
        assert_eq!(range(1., 1.5), BTreeSet::from([0, 2, 3, 4]));
        assert_eq!(range(1., 1.25), BTreeSet::from([0, 2, 3]));
        assert_eq!(range(1., 0.75), BTreeSet::from([0, 1, 2]));
        assert_eq!(range(1.5, 1.), range(1., 1.5));
        assert!(range(2.25, 2.).is_empty());
        assert_eq!(range(2.25, 1.75), BTreeSet::from([4]));
    }

    #[test]
    fn eraser_detects_a_block_between_pointer_events_without_hitting_a_neighbor() {
        let block = Rect::from_min_max(pos2(10., 10.), pos2(20., 20.));
        assert!(stroke_hits(block, pos2(0., 15.), pos2(30., 15.)));
        assert!(stroke_hits(block, pos2(15., 30.), pos2(15., 0.)));
        assert!(stroke_hits(block, block.center(), block.center()));
        assert!(!stroke_hits(block, pos2(0., 9.), pos2(30., 9.)));
        assert!(!stroke_hits(block, pos2(0., 0.), pos2(5., 5.)));
    }

    #[test]
    fn navigation_finds_adjacent_bar_lines_with_simple_and_compound_meters() {
        for meter in amm_runtime::metronome::Meter::ALL {
            let bar = meter.pulse_beats() * f64::from(meter.pulses_per_bar());
            assert_eq!(bar_target(0., bar, false), 0.);
            assert_eq!(bar_target(bar, bar, false), 0.);
            assert_eq!(bar_target(bar + 0.25, bar, false), bar);
            assert_eq!(bar_target(bar, bar, true), 2. * bar);
            assert_eq!(bar_target(bar + 0.25, bar, true), 2. * bar);
        }
    }

    #[test]
    fn new_views_follow_playback_and_zoom_preserves_the_choice() {
        for mut view in Window::defaults() {
            assert!(view.follow);
            view.zoom(1., 0.5, 64.);
            assert!(view.follow);
            view.follow_head(32., false, 64.);
            assert!((view.start..view.start + view.span).contains(&32.));
            view.follow = false;
            view.zoom(-1., 0.5, 64.);
            assert!(!view.follow);
        }
    }

    #[test]
    fn scrolling_moves_the_view_in_plot_units_and_only_interrupts_follow_after_moving() {
        let plot = Rect::from_min_size(Pos2::ZERO, vec2(800., 400.));
        for vertical in [false, true] {
            let mut view = Window {
                start: 0.,
                span: 16.,
                follow: true,
                reveal_pending: false,
                reveal_channel_frame: None,
            };
            let quarter_screen = if vertical { 100. } else { -200. };
            view.scroll(-quarter_screen, plot, vertical, 64., true);
            assert_eq!(view.start, 0.);
            assert!(view.follow);

            view.scroll(quarter_screen, plot, vertical, 64., false);
            assert_eq!((view.start, view.span), (4., 16.));
            assert!(view.follow);
            view.zoom(1., 0., 64.);
            view.scroll(quarter_screen, plot, vertical, 64., true);
            assert_eq!(view.start, 4. + view.span * 0.25);
            assert!(!view.follow);
            view.scroll(100. * quarter_screen, plot, vertical, 64., true);
            assert_eq!(view.start, 64. - view.span);
        }
    }

    #[test]
    fn timeline_consumes_plain_vertical_scroll_and_preserves_ctrl_wheel_zoom() {
        let mut input = InputState::default();
        input.smooth_scroll_delta = vec2(3., -7.5);
        assert_eq!(timeline_wheel(&mut input), (0., -7.5));
        assert_eq!(input.smooth_scroll_delta, vec2(3., 0.));
        assert_eq!(timeline_wheel(&mut input), (0., 0.));

        input.modifiers = Modifiers::CTRL;
        input.events.push(Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0., 24.),
            phase: TouchPhase::Move,
            modifiers: Modifiers::CTRL,
        });
        assert_eq!(timeline_wheel(&mut input), (0.5, 0.));
    }

    #[test]
    fn clicked_start_uses_the_song_grid_from_a_fractional_window_in_both_orientations() {
        let plot = Rect::from_min_size(pos2(20., 40.), vec2(800., 400.));
        let mut rhythm = crate::rhythm::Rhythm::default();
        let simple = rhythm.step().unwrap();
        rhythm.meter = amm_runtime::metronome::Meter::SixEight;
        let compound = rhythm.step().unwrap();
        for (vertical, point) in [(false, pos2(220., 80.)), (true, pos2(60., 340.))] {
            let beat = 2.15625 + fraction(plot, point, vertical) * 4.;
            assert_eq!(snap_beat(beat, simple), 3.25);
            assert_eq!(snap_beat(beat, compound), 3.);
            assert_eq!(snap_beat(beat, 0.), 3.15625);
        }
    }

    #[test]
    fn commands_in_the_same_tick_expand_the_conductor_in_project_order() {
        let mut controls = [2., 1., 2.01, 2., 1. + 1. / 24., 9.]
            .map(|beat| Control {
                beat,
                action: Action::Tempo(120.),
            })
            .to_vec();
        assert_eq!(
            conductor_slots(&controls),
            [vec![1, 4, 0, 5], vec![2], vec![3]]
        );
        controls.remove(0);
        assert_eq!(conductor_slots(&controls).len(), 2);
        assert_eq!(conductor_slots(&[]), [Vec::<usize>::new()]);
    }

    #[test]
    fn move_and_resize_snap_on_the_song_grid_in_either_direction() {
        for vertical in [false, true] {
            let drag = NoteDrag {
                track: 0,
                note: 0,
                at: 1.1,
                len: 0.7,
                resize: false,
                origin: Pos2::ZERO,
                beats_per_point: 0.01,
                vertical,
            };
            let point = |d: f32| if vertical { pos2(0., -d) } else { pos2(d, 0.) };
            assert_eq!(drag.timing(point(0.), 0.25), (1.1, 0.7));
            assert_eq!(drag.timing(point(37.), 0.25), (1.5, 0.7));
            assert_eq!(drag.timing(point(-300.), 0.25), (0., 0.7));
            let trim = NoteDrag {
                resize: true,
                ..drag
            };
            let (at, len) = trim.timing(point(37.), 0.25);
            assert_eq!((at, at + len), (1.1, 2.25));
            let (at, len) = trim.timing(point(-500.), 0.25);
            assert_eq!(at + len, 1.25);
            let (at, len) = trim.timing(point(-500.), 0.);
            assert_eq!((at, len), (1.1, 0.001));
            assert!((drag.timing(point(37.), 0.).0 - 1.47).abs() < 1e-10);
        }
    }

    #[test]
    fn compact_lanes_fit_whenever_the_minimums_fit() {
        let block = 30.;
        let min = 2. * block + 2. * LANE_PADDING;
        for n in 1..=32 {
            for width in [40., 100., 512., 875., 1920.] {
                for selected in [0, n - 1] {
                    let sizes = channel_sizes(n, selected, width, block, 12);
                    assert!(sizes[selected] <= width * 0.5);
                    for (i, size) in sizes.iter().enumerate() {
                        if i != selected {
                            assert!(*size >= min);
                        }
                    }
                    if (n - 1) as f32 * min + sizes[selected] <= width {
                        assert!(sizes.iter().sum::<f32>() <= width + 0.01);
                    }
                }
            }
        }
        assert_eq!(channel_sizes(12, 2, 875., block, 12)[2], 388.);
        assert_eq!(channel_sizes(12, 2, 875., block, 128)[2], 437.5);
        assert_eq!(channel_range((1u128 << 60) | (1u128 << 84)), 60..=95);
        assert_eq!(channel_range(u128::MAX), 0..=127);
        assert_eq!(channel_range(0), 60..=71);
    }

    #[test]
    fn dense_chromatic_pitches_stay_ordered_and_inside_a_two_block_lane() {
        let extent = Extent {
            end: 4.,
            low: 0,
            high: 127,
            track_keys: vec![u128::MAX],
        };
        for length in [20., 60., 120.] {
            let mut previous = 0.;
            for key in 0..=127 {
                let center = extent.pitch_offset(0, key, length, 32.);
                let half = length.min(30.) / 2.;
                assert!(center - half >= 0. && center + half <= length);
                assert!(center >= previous);
                previous = center;
            }
        }
    }

    #[test]
    fn wheel_keeps_pointed_beat_in_both_directions_and_clamps_at_ends() {
        let plot = Rect::from_min_size(pos2(20., 40.), vec2(800., 400.));
        for vertical in [false, true] {
            let mut window = Window {
                start: 40.,
                span: 16.,
                follow: false,
                reveal_pending: false,
                reveal_channel_frame: None,
            };
            let point = pos2(220., 140.);
            let anchor = fraction(plot, point, vertical);
            let beat = window.start + anchor * window.span;
            window.zoom(3., anchor, 128.);
            let after = coordinate(plot, (beat - window.start) / window.span, vertical);
            assert!((after - if vertical { point.y } else { point.x }).abs() < 0.001);
            window.zoom(-3., anchor, 128.);
            assert!((window.start - 40.).abs() < 0.001);
            window.zoom(100., anchor, 128.);
            assert_eq!(window.span, BAR);
            window.zoom(-100., anchor, 128.);
            assert_eq!((window.start, window.span), (0., 1024.));
        }
    }

    #[test]
    fn overview_includes_control_destinations_and_separates_notes_across_octaves() {
        let mut project = Project::empty();
        let id = project.track("Test", 0);
        for key in [0, 59, 60, 72, 127] {
            project.tracks[id].notes.push(Note {
                pitch_curve: None,
                articulation: None,
                at: 32.,
                len: 2.,
                key,
                strength: 90. / 127.,
                patch: None,
            });
        }
        project.controls.push(Control {
            beat: 40.,
            action: Action::Jump {
                target: 61.,
                times: 1,
            },
        });
        let extent = Extent::new(&project, 0., BAR);
        assert_eq!(extent.end, 64.);
        assert_eq!(Extent::new(&project, 73., BAR).end, 76.);
        let lane = Rect::from_min_size(pos2(50., 0.), vec2(240., 200.));
        for (length, slot) in [(lane.width(), 26.), (lane.height(), 14.)] {
            let mut previous = 0.;
            for key in [0, 59, 60, 72, 127] {
                let offset = extent.pitch_offset(id, key, length, slot);
                assert!(offset - slot / 2. >= previous && offset + slot / 2. <= length);
                previous = offset + slot / 2.;
            }
        }
    }

    #[test]
    fn short_vertical_notes_fit_the_label_at_both_viewport_edges() {
        let lane = Rect::from_min_size(pos2(10., 30.), vec2(60., 100.));
        let label = vec2(32., 14.);
        for onset in [lane.top() + 0.1, lane.center().y, lane.bottom()] {
            let rect = vertical_note_rect(lane.center().x, label, onset, onset - 0.1, lane);
            assert_eq!(rect.size(), label);
            assert!(lane.contains_rect(rect));
        }
        assert_eq!(
            vertical_note_rect(40., label, 120., 40., lane).y_range(),
            40. ..=120.
        );
    }
}
