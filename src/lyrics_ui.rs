//! LRC의 한 줄을 한 행으로 편집한다. 같은 가사에 붙은 여러 시각과 확장 태그를 유지한다.
use crate::formula_input::{self, expression};
use amm_runtime::{SongTime, lyrics::format_timestamp_ms};
use eframe::egui::{self, Response, TextEdit, Ui};

#[derive(Default)]
struct Row {
    times: LyricCell,
    text: LyricCell,
}

#[derive(Default)]
struct LyricCell {
    input: String,
    // 입력 중에는 사용자가 쓴 박을 보여 주고 저장·재생에는 변환한 LRC 시각을 쓴다.
    beat_preview: Option<(egui::Id, String)>,
    // 행을 삽입하거나 삭제해도 입력한 식은 해당 행과 함께 이동한다.
    source: Option<String>,
}

impl LyricCell {
    fn new(input: String) -> Self {
        Self {
            input,
            ..Default::default()
        }
    }

    fn lrc(&self) -> &str {
        self.beat_preview
            .as_ref()
            .map_or(&self.input, |(_, text)| text)
    }

    fn edit(
        &mut self,
        ui: &mut Ui,
        width: f32,
        label: egui::Id,
        lyric_hint: Option<&str>,
        convert: impl FnOnce(&str) -> Option<String>,
    ) -> (Response, Option<&str>) {
        if let Some((_, text)) = self
            .beat_preview
            .take_if(|(field, _)| !ui.memory(|memory| memory.has_focus(*field)))
        {
            let source = std::mem::replace(&mut self.input, text);
            if lyric_hint.is_none()
                && !expression::value_only(&source)
                && is_beat_expression(&source)
            {
                self.source = Some(source);
            }
        }
        let id = ui.next_auto_id().with("lrc-cell");
        if ui.memory(|m| m.has_focus(id))
            && let Some(source) = self.source.take()
        {
            self.beat_preview = Some((id, std::mem::replace(&mut self.input, source)));
        }
        // 시각과 박을 섞어 쓰는 칸이다. 유효한 여러 시각이나 가사 본문에 수식 오류를 표시하지 않는다.
        let invalid = lyric_hint.is_none()
            && self.beat_preview.is_none()
            && is_beat_expression(&self.input)
            && expression::evaluate(&self.input).is_err();
        let mut layouter = |ui: &Ui, buf: &dyn egui::TextBuffer, _: f32| {
            let input = buf.as_str();
            let job = formula_input::styled(
                ui,
                input,
                egui::TextStyle::Body.resolve(ui.style()),
                expression::evaluate(input).err(),
            );
            ui.fonts_mut(|f| f.layout_job(job))
        };
        let mut field = TextEdit::singleline(&mut self.input)
            .id(id)
            .hint_text(lyric_hint.unwrap_or("시각 또는 박"));
        if invalid {
            let mut margin = egui::Margin::from(ui.spacing().button_padding);
            margin.right = 18;
            field = field.margin(margin).layouter(&mut layouter);
        }
        let edit = ui
            .add_sized([width, ui.spacing().interact_size.y], field)
            .labelled_by(label);
        if invalid && !edit.changed() {
            formula_input::error_icon(ui, &edit);
        }
        if edit.changed() {
            self.source = None;
            self.beat_preview = convert(&self.input).map(|value| (edit.id, value));
        }
        let preview = self
            .beat_preview
            .as_ref()
            .filter(|(field, _)| *field == edit.id)
            .map(|(_, text)| text.as_str());
        (edit, preview)
    }
}

fn valid_time(value: &str) -> bool {
    amm_runtime::lyrics::timestamp_ms(value).is_some()
}

fn beat_timestamp(input: &str, clock: &SongTime) -> Option<String> {
    let input = input.trim();
    let number = input.strip_suffix('박').unwrap_or(input).trim_end();
    let beat = expression::evaluate(number).ok()?;
    if !beat.is_finite() || beat < 0.0 {
        return None;
    }
    let ms = (clock.seconds(beat) * 1000.).round();
    (0.0..i64::MAX as f64)
        .contains(&ms)
        .then(|| format_timestamp_ms(ms as u64))
}

fn is_beat_expression(input: &str) -> bool {
    !input.contains([':', '<', '>'])
        && input.contains([
            '+', '-', '−', '*', '/', '×', '÷', '(', ')', '=', ',', '_', 'x', 'X', 'b', 'B', 'o',
            'O',
        ])
}

/// 공백으로 구분한 여러 시각은 유지한다. 연산자가 있는 단일 수식은 공백까지 함께 읽는다.
fn convert_beats(input: &str, clock: &SongTime) -> Option<String> {
    if is_beat_expression(input)
        && let Some(stamp) = beat_timestamp(input, clock)
    {
        return Some(stamp);
    }
    let mut entries = input.split_whitespace().peekable();
    let mut stamps = Vec::new();
    let mut has_beat = false;
    while let Some(entry) = entries.next() {
        if valid_time(entry) {
            stamps.push(entry.to_owned());
            continue;
        }
        if !entry.ends_with('박') {
            entries.next_if_eq(&"박");
        }
        stamps.push(beat_timestamp(entry, clock)?);
        has_beat = true;
    }
    has_beat.then(|| stamps.join(" "))
}

/// 본문에서 완성된 `<8>` 같은 박 표식만 치환한다. 시각, 일반 꺾쇠 텍스트와 메타데이터는 보존한다.
fn convert_inline_beats(input: &str, clock: &SongTime) -> Option<String> {
    let mut body = input.trim_start();
    while let Some((tag, rest)) = body.strip_prefix('[').and_then(|s| s.split_once(']'))
        && tag
            .split_once(':')
            .is_some_and(|(key, _)| key.bytes().all(|b| b.is_ascii_alphabetic()))
    {
        body = rest;
    }
    let body_start = input.len() - body.len();
    let mut open = None;
    let mut copied = 0;
    let mut converted = String::new();
    for (index, bracket) in body.match_indices(['<', '>']) {
        let at = body_start + index;
        if bracket == "<" {
            open = Some(at);
        } else if let Some(start) = open.take()
            && let Some(stamp) = beat_timestamp(&input[start + 1..at], clock)
        {
            converted.push_str(&input[copied..=start]);
            converted.push_str(&stamp);
            converted.push('>');
            copied = at + 1;
        }
    }
    if copied == 0 {
        return None;
    }
    converted.push_str(&input[copied..]);
    Some(converted)
}

impl Row {
    fn clears_lyrics(&self) -> bool {
        let times = self.times.lrc().trim();
        self.text.lrc().trim().is_empty()
            && !times.is_empty()
            && times.split_whitespace().all(valid_time)
    }

    fn parse(mut line: &str) -> Self {
        let mut times = Vec::new();
        while let Some((tag, rest)) = line.strip_prefix('[').and_then(|v| v.split_once(']')) {
            // 숫자로 시작한 시각은 틀려도 시간 칸에 남겨 수정할 수 있게 한다.
            if !tag
                .split_once(':')
                .is_some_and(|(min, _)| !min.is_empty() && min.bytes().all(|b| b.is_ascii_digit()))
            {
                break;
            }
            times.push(tag);
            line = rest;
        }
        Self {
            times: LyricCell::new(times.join(" ")),
            text: LyricCell::new(line.to_owned()),
        }
    }
}

fn rows(text: &str) -> Vec<Row> {
    if text.is_empty() {
        return vec![];
    }
    text.trim_start_matches('\u{feff}')
        .split('\n')
        .map(|s| Row::parse(s.strip_suffix('\r').unwrap_or(s)))
        .collect()
}

fn encode(rows: &[Row]) -> Result<String, usize> {
    let mut text = String::new();
    for (index, row) in rows.iter().enumerate() {
        if index > 0 {
            text.push('\n');
        }
        for stamp in row.times.lrc().split_whitespace() {
            if !valid_time(stamp) {
                return Err(index);
            }
            text.push('[');
            text.push_str(stamp);
            text.push(']');
        }
        text.push_str(row.text.lrc());
    }
    Ok(text)
}

fn visible_rows(
    ui: &mut Ui,
    height: f32,
    count: usize,
    reveal: Option<usize>,
) -> std::ops::Range<usize> {
    // 스크롤은 앨범 정보 패널에 맡긴다. 전체 높이를 확보하고 화면 근처의 행만 그린다.
    let spacing = ui.spacing().item_spacing.y;
    let step = height + spacing;
    let top = ui.cursor().top();
    ui.set_min_height((step * count as f32 - spacing).max(0.));
    if let Some(i) = reveal.filter(|&i| i < count) {
        let y = top + i as f32 * step;
        ui.scroll_to_rect(
            egui::Rect::from_x_y_ranges(ui.max_rect().x_range(), y..=y + height),
            None,
        );
    }
    let clip = ui.clip_rect();
    let first = (((clip.top() - top) / step).floor() as usize)
        .saturating_sub(1)
        .min(count);
    let end = (((clip.bottom() - top) / step).ceil() as usize)
        .saturating_add(1)
        .min(count);
    ui.add_space(first as f32 * step);
    // 스크롤해도 같은 입력칸이 포커스와 박 변환 미리보기를 유지해야 한다.
    ui.skip_ahead_auto_ids(first);
    first..end
}

#[derive(Default)]
pub struct LyricsEditor {
    rows: Option<Vec<Row>>,
    invalid: Option<usize>,
    reveal: Option<usize>,
}

impl LyricsEditor {
    pub fn error(&self) -> Option<String> {
        self.invalid.map(|i| {
            format!(
                "가사 {}행에 00:04.250 같은 시각이나 8.5 같은 박 위치를 입력하세요.",
                i + 1
            )
        })
    }

    pub fn import(&mut self, input: &str, lyrics: &mut String, clock: &SongTime) {
        let mut imported = rows(input);
        for row in &mut imported {
            if let Some(text) = convert_inline_beats(&row.text.input, clock) {
                row.text.input = text;
            }
        }
        self.reveal = None;
        self.rows = Some(imported);
        self.apply(lyrics);
    }

    fn apply(&mut self, lyrics: &mut String) {
        match encode(self.rows.as_deref().unwrap_or_default()) {
            Ok(text) => {
                *lyrics = text;
                self.invalid = None;
            }
            Err(row) => self.invalid = Some(row),
        }
    }

    pub fn table(
        &mut self,
        ui: &mut Ui,
        lyrics: &mut String,
        append: bool,
        clock: &SongTime,
    ) -> bool {
        let data = self.rows.get_or_insert_with(|| rows(lyrics));
        let mut changed = append;
        if append {
            self.reveal = Some(data.len());
            data.push(Row::default());
        }
        let time_width = (ui.available_width() * 0.28).clamp(72., 155.);
        let (time_label, lyric_label, preview_rect) = ui
            .horizontal(|ui| {
                let time = ui.allocate_ui_with_layout(
                    egui::vec2(time_width, 18.),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_width(time_width);
                        ui.label(crate::i18n::tr("시간 / 박")).id
                    },
                );
                let lyric = ui.label(crate::i18n::tr("가사"));
                let mut preview_rect = ui.available_rect_before_wrap();
                preview_rect.set_top(lyric.rect.top());
                preview_rect.set_bottom(lyric.rect.bottom());
                (time.inner, lyric.id, preview_rect)
            })
            .inner;
        let height = ui.spacing().interact_size.y;
        let mut remove = None;
        let mut insert = None;
        let mut preview = None;
        ui.vertical(|ui| {
            let range = visible_rows(ui, height, data.len(), self.reveal.take());
            // 같은 열 폭을 모든 행이 공유해야 아래쪽 행의 버튼이 패널 밖으로 밀리지 않는다.
            let gap = ui.spacing().item_spacing.x;
            let insert_width = 32.;
            let delete_width = 48.;
            let text_width =
                (ui.available_width() - time_width - 3. * gap - insert_width - delete_width)
                    .max(32.);
            for i in range {
                let row = &mut data[i];
                ui.push_id(i, |ui| {
                    ui.horizontal(|ui| {
                        let (time, stamps) = row.times.edit(
                            ui, time_width, time_label, None,
                            |s| convert_beats(s, clock),
                        );
                        changed |= time.on_hover_text(
                            crate::i18n::tr("곡 시작은 0박입니다. 8이나 8.5처럼 숫자만 적어도 박 위치로 계산합니다. Enter로 시각을 확정합니다. 여러 위치는 공백으로 구분하고, 시간이 없는 가사는 비워 두세요."),
                        ).changed();
                        if let Some(stamps) = stamps {
                            preview = Some(format!("{}행 변환 시각  {stamps}", i + 1));
                        }
                        let clear = row.clears_lyrics();
                        let (lyric, words) = row.text.edit(
                            ui, text_width, lyric_label, Some(if clear { "" } else { "가사 입력" }),
                            |s| convert_inline_beats(s, clock),
                        );
                        changed |= lyric.on_hover_text(if clear {
                            "시각만 있는 행입니다. 이 시각에 가사가 사라지고, 앞 구절에서 다음 가사를 미리 보여 주지 않습니다. 미리보기를 이어가려면 이 행을 삭제하세요."
                        } else {
                            "예시  <8>달<8.5>빛\n음절 앞에 박이나 <00:02.50> 같은 시각을 적으세요. Enter를 누르거나 다른 칸을 선택하면 박이 확장 LRC 시각으로 바뀝니다."
                        }).changed();
                        if let Some(words) = words {
                            preview = Some(format!("{}행 음절 시각  {words}", i + 1));
                        }
                        if ui
                            .add_sized([insert_width, height], egui::Button::new("＋").small())
                            .on_hover_text(crate::i18n::tr("이 행 아래에 가사 삽입"))
                            .clicked()
                        {
                            insert = Some(i + 1);
                        }
                        if ui
                            .add_sized([delete_width, height], egui::Button::new(crate::i18n::tr("삭제")).small())
                            .on_hover_text(format!("{}행 삭제", i + 1))
                            .clicked()
                        {
                            remove = Some(i);
                        }
                    })
                });
            }
        });
        if let Some(i) = insert {
            data.insert(i, Row::default());
            self.reveal = Some(i);
            changed = true;
        }
        if let Some(i) = remove {
            data.remove(i);
            changed = true;
        }
        if changed {
            self.apply(lyrics);
        }
        if let Some(preview) = preview {
            ui.place(
                preview_rect,
                egui::Label::new(egui::RichText::new(preview).weak())
                    .halign(egui::Align::Min)
                    .truncate(),
            );
        }
        if let Some(error) = self.error() {
            ui.colored_label(ui.visuals().error_fg_color, error);
            if ui.button(crate::i18n::tr("유효한 가사로 복원")).clicked() {
                *self = Self::default();
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use amm_runtime::project::{Action, Control, Project};

    fn song_clock() -> SongTime {
        let mut p = Project::empty();
        p.bpm = 75.;
        p.song_info.initial_controls = vec![Action::Tempo(90.), Action::Tempo(120.)];
        p.controls = vec![
            Control {
                beat: 8.,
                action: Action::Jump {
                    target: 2.,
                    times: 2,
                },
            },
            Control {
                beat: 4.,
                action: Action::Tempo(60.),
            },
        ];
        SongTime::new(&p, 48_000)
    }

    #[test]
    fn timed_empty_rows_clear_the_caption_without_saving_hint_text() {
        let source = "[00:07.127]첫 줄<00:20.860>\n[00:20.860]\n[00:21.594]다음 줄";
        let data = rows(source);
        assert!(!data[0].clears_lyrics());
        assert!(data[1].clears_lyrics());
        assert!(!Row::default().clears_lyrics());
        assert!(!Row::parse("[00:60.00]").clears_lyrics());
        assert_eq!(encode(&data).unwrap(), source);
        let cues = amm_runtime::lyrics::Lyrics::parse(source);
        assert_eq!(cues.line(1), Some(""));
        assert_eq!(cues.frame(20.860, 30.).unwrap().text(), "");
        assert_eq!(cues.frame(21.594, 30.).unwrap().text(), "다음 줄");
    }

    #[test]
    fn long_table_reserves_all_rows_in_the_parent_even_when_clipped() {
        let mut text = "[00:20.860]\n".repeat(100);
        let clock = song_clock();
        let mut editor = LyricsEditor::default();
        let mut frame = egui::Context::default().run_ui(Default::default(), |ui| {
            ui.set_max_width(500.);
            ui.set_clip_rect(egui::Rect::from_min_size(
                ui.cursor().min,
                egui::vec2(500., 180.),
            ));
            let step = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
            let start = ui.cursor().top();
            assert!(!editor.table(ui, &mut text, false, &clock));
            assert!(ui.cursor().top() - start >= step * 101.);
        });
        frame.textures_delta.clear();
    }

    #[test]
    fn beat_entries_use_score_time_across_tempo_changes_and_repeats() {
        let clock = song_clock();
        assert_eq!(
            convert_beats("0 2.5박 4 박 00:03.20 6.5 62박", &clock).as_deref(),
            Some("00:00.000 00:01.250 00:02.000 00:03.20 00:04.500 01:00.000")
        );
        assert_eq!(
            convert_beats(".001박", &clock).as_deref(),
            Some("00:00.001")
        );
    }

    #[test]
    fn a_number_alone_means_a_beat_and_a_colon_keeps_lrc_time() {
        let clock = song_clock();
        for (input, expected) in [
            ("8", "00:06.000"),
            ("(2 + 2) * 2", "00:06.000"),
            ("0x10 / 2=", "00:06.000"),
            ("=0b10 * 0o4", "00:06.000"),
            ("6.5", "00:04.500"),
            ("6.5박", "00:04.500"),
            (".5", "00:00.250"),
            ("4.", "00:02.000"),
            ("  +1e1  ", "00:08.000"),
        ] {
            assert_eq!(convert_beats(input, &clock).as_deref(), Some(expected));
        }
        assert!(convert_beats("00:06.5", &clock).is_none());
        assert_eq!(
            encode(&[Row::parse("[00:06.5]가사")]).unwrap(),
            "[00:06.5]가사"
        );
    }

    #[test]
    fn beat_draft_saves_lrc_while_typing_and_keeps_absolute_word_tags() {
        let mut editor = LyricsEditor::default();
        let mut saved = String::new();
        let clock = song_clock();
        editor.import(
            "[offset:100]\n[00:01.25]<00:02.250>달<00:02.750>빛\n",
            &mut saved,
            &clock,
        );
        let row = &mut editor.rows.as_mut().unwrap()[1];
        row.times.input = "4박 00:07.5".into();
        row.times.beat_preview =
            convert_beats(&row.times.input, &clock).map(|s| (egui::Id::new("time"), s));
        editor.apply(&mut saved);
        assert_eq!(
            saved,
            "[offset:100]\n[00:02.000][00:07.5]<00:02.250>달<00:02.750>빛\n"
        );
        assert!(editor.error().is_none());
        let cues = amm_runtime::lyrics::Lyrics::parse(&saved);
        assert_eq!(cues.frame(1.9, 10.).unwrap().start_seconds(), 1.9);
        assert_eq!(cues.frame(2.15, 10.).unwrap().line(0).unwrap().sung, "달");
    }

    #[test]
    fn only_complete_inline_beats_change_in_mixed_lyrics() {
        let clock = song_clock();
        let input = "  [ti:노래 <8>][ar:<2>] <후렴> <3 <8>달<8.5>빛<00:07.50> <9 박>👩‍🎤<10>";
        let expected = "  [ti:노래 <8>][ar:<2>] <후렴> <3 <00:06.000>달<00:06.500>빛<00:07.50> <00:07.000>👩‍🎤<00:08.000>";
        assert_eq!(
            convert_inline_beats(input, &clock).as_deref(),
            Some(expected)
        );
        assert!(convert_inline_beats(expected, &clock).is_none());
        for untouched in [
            "<8.5",
            "<-2> <NaN> <inf> <1e30>",
            "온도 <3도> 8.5",
            "<00:07.50>달<00:99>",
        ] {
            assert!(
                convert_inline_beats(untouched, &clock).is_none(),
                "{untouched}"
            );
        }
    }

    #[test]
    fn imported_syllables_highlight_at_score_beats_with_offset_and_repeated_starts() {
        let mut editor = LyricsEditor::default();
        let mut saved = String::new();
        editor.import(
            "[offset:100]\n[00:01.25][00:11.25]<2.5>별<4>이<8>빛<8.5>나<9>",
            &mut saved,
            &song_clock(),
        );
        assert_eq!(
            saved,
            "[offset:100]\n[00:01.25][00:11.25]<00:01.250>별<00:02.000>이<00:06.000>빛<00:06.500>나<00:07.000>"
        );
        let cues = amm_runtime::lyrics::Lyrics::parse(&saved);
        assert!(cues.frame(1.149, 18.).is_none());
        let sung = |seconds| cues.frame(seconds, 18.).unwrap().line(0).unwrap().sung;
        for (at, expected) in [
            (1.150, "별"),
            (1.899, "별"),
            (1.900, "별이"),
            (5.899, "별이"),
            (5.900, "별이빛"),
            (6.400, "별이빛나"),
            (15.900, "별이빛"),
        ] {
            assert_eq!(sung(at), expected, "{at}");
        }
    }

    #[test]
    fn invalid_or_partial_beats_never_publish_a_partial_timestamp_list() {
        let clock = song_clock();
        for input in [
            "-3",
            "-0.00001",
            ".",
            "NaN",
            "inf",
            "1e",
            "2.5.1",
            "박",
            "4박 00:99",
            "99999999999999999999999박",
        ] {
            assert_eq!(convert_beats(input, &clock), None);
            let row = Row {
                times: LyricCell::new(input.into()),
                ..Default::default()
            };
            assert_eq!(encode(&[row]), Err(0));
        }
    }

    #[test]
    fn round_trip_preserves_repeated_timestamps_tags_plain_text_and_empty_lines() {
        let source = "[ar:작곡가]\n[offset:-125]\n[00:01.20][13:02.345]<00:01.21>안녕\n\n아직 시간이 없는 줄\n";
        let mut editor = LyricsEditor::default();
        let mut saved = String::new();
        editor.import(
            &format!("\u{feff}{}", source.replace('\n', "\r\n")),
            &mut saved,
            &song_clock(),
        );
        assert_eq!(saved, source);
        assert!(editor.error().is_none());
    }

    #[test]
    fn incomplete_edit_keeps_saved_lyrics_until_repaired() {
        let mut editor = LyricsEditor::default();
        let mut saved = String::from("기존");
        editor.import("[00:60.05]가사", &mut saved, &song_clock());
        assert_eq!(saved, "기존");
        assert!(editor.error().unwrap().contains("1행"));
        editor.rows.as_mut().unwrap()[0].times.input = "100:00.1".into();
        editor.apply(&mut saved);
        assert_eq!(saved, "[100:00.1]가사");
        for invalid in ["-1:00", "00:6", "00:00.", "00:00.1234"] {
            assert!(!valid_time(invalid));
        }
    }
}
