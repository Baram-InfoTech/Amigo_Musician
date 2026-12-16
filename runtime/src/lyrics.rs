//! LRC 시각은 곡의 처음부터 센 밀리초다. 같은 시각의 번역·화음 가사는 함께 표시한다.
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Default)]
pub struct Lyrics {
    cues: Vec<Cue>,
}

#[derive(Default)]
struct Cue {
    at: i64,
    text: String,
    rows: Vec<Row>,
}

#[derive(Clone, Default)]
struct Row {
    bytes: Range<usize>,
    // 글자 위치는 완성형·조합형 한글, 결합 문자, 이모지를 모두 한 글자 단위로 센다.
    boundaries: Vec<usize>,
    marks: Vec<(i64, usize)>, // 줄 시작 기준 밀리초, 글자 번호
}

#[derive(Clone, Copy)]
pub struct LyricFrame<'a> {
    cue: &'a Cue,
    pub index: usize,
    pub end_seconds: f64,
    relative_ms: f64,
}

pub struct LyricLine<'a> {
    pub sung: &'a str,
    pub remaining: &'a str,
    pub enhanced: bool,
}

impl<'a> LyricFrame<'a> {
    pub fn start_seconds(self) -> f64 {
        self.cue.at as f64 / 1000.
    }
    pub fn text(self) -> &'a str {
        &self.cue.text
    }
    pub fn lines(self) -> impl ExactSizeIterator<Item = LyricLine<'a>> + 'a {
        self.cue.rows.iter().map(move |row| self.progress(row))
    }
    pub fn line(self, i: usize) -> Option<LyricLine<'a>> {
        self.cue.rows.get(i).map(|row| self.progress(row))
    }
    fn progress(self, row: &'a Row) -> LyricLine<'a> {
        let text = &self.cue.text[row.bytes.clone()];
        let n = row
            .marks
            .partition_point(|&(at, _)| at as f64 <= self.relative_ms);
        let bytes = if n == 0 {
            0
        } else {
            let (start, first) = row.marks[n - 1];
            let (end, last) = row
                .marks
                .get(n)
                .map(|&(t, i)| (t as f64, i))
                .unwrap_or_else(|| {
                    (
                        self.end_seconds * 1000. - self.cue.at as f64,
                        row.boundaries.len() - 1,
                    )
                });
            let count = last - first;
            let lit = if end <= start as f64 {
                count
            } else {
                let phase =
                    ((self.relative_ms - start as f64) / (end - start as f64)).clamp(0., 1.);
                ((phase * count as f64).floor() as usize + 1).min(count)
            };
            row.boundaries[first + lit]
        };
        let (sung, remaining) = text.split_at(bytes);
        LyricLine {
            sung,
            remaining,
            enhanced: !row.marks.is_empty(),
        }
    }
}

pub fn timestamp_ms(tag: &str) -> Option<i64> {
    let (minutes, rest) = tag.split_once(':')?;
    let (seconds, fraction) = rest
        .split_once('.')
        .map_or((rest, None), |(s, f)| (s, Some(f)));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(minutes) || seconds.len() != 2 || !digits(seconds) || seconds >= "60" {
        return None;
    }
    let ms = match fraction {
        None => 0,
        Some(f) if digits(f) && f.len() <= 3 => {
            f.parse::<i64>().ok()? * 10_i64.pow(3 - f.len() as u32)
        }
        _ => return None,
    };
    minutes
        .parse::<i64>()
        .ok()?
        .checked_mul(60_000)?
        .checked_add(seconds.parse::<i64>().ok()? * 1000 + ms)
}

pub fn format_timestamp_ms(ms: u64) -> String {
    format!("{:02}:{:02}.{:03}", ms / 60_000, ms / 1000 % 60, ms % 1000)
}

/// 태그를 제거한 전체 문자열에서 글자 경계를 구한다. 태그가 결합 문자 사이에 있어도
/// 한 글자를 둘로 나누지 않는다. 공백은 앞 글자에 붙여서 공백만 칠하는 박을 만들지 않는다.
fn parse_row(mut line: &str, first_time: Option<i64>) -> (String, Row) {
    let mut text = String::new();
    let mut marks = Vec::new();
    while let Some((before, after)) = line.split_once('<') {
        text.push_str(before);
        let digits = after
            .bytes()
            .take_while(|b| b.is_ascii_digit() || matches!(b, b':' | b'.'))
            .count();
        if let Some(rest) = after[digits..].strip_prefix('>')
            && let Some(time) = timestamp_ms(&after[..digits])
        {
            if let Some(origin) = first_time {
                let at = (time - origin).max(0);
                if marks.last().is_none_or(|&(prev, _)| at >= prev) {
                    marks.push((at, text.len()));
                }
            }
            line = rest;
        } else {
            text.push('<');
            line = after;
        }
    }
    text.push_str(line);
    let leading = text.len() - text.trim_start().len();
    let text = text.trim().to_owned();
    let mut row = Row {
        bytes: 0..text.len(),
        ..Row::default()
    };
    if !marks.is_empty() && !text.is_empty() {
        row.boundaries = text
            .grapheme_indices(true)
            .filter(|(_, g)| !g.trim().is_empty())
            .map(|(i, _)| i)
            .collect();
        for (at, byte) in marks {
            let offset = byte.saturating_sub(leading).min(text.len());
            let index = row.boundaries.partition_point(|&i| i < offset);
            if row.marks.is_empty() && index > 0 {
                row.marks.push((0, 0));
            }
            row.marks.push((at, index));
        }
        row.boundaries.push(text.len());
    }
    (text, row)
}

impl Cue {
    fn push(&mut self, text: &str, mut row: Row) {
        if text.is_empty() {
            return;
        }
        if !self.text.is_empty() {
            self.text.push('\n');
        }
        let start = self.text.len();
        self.text.push_str(text);
        row.bytes = start..self.text.len();
        self.rows.push(row);
    }
}

impl Lyrics {
    pub fn parse(source: &str) -> Self {
        let mut entries = Vec::new();
        let mut plain = Vec::new();
        let mut offset = 0i64;
        for line in source.trim_start_matches('\u{feff}').lines() {
            let mut rest = line.trim();
            let mut times = Vec::new();
            let mut metadata = false;
            while let Some((tag, after)) = rest.strip_prefix('[').and_then(|s| s.split_once(']')) {
                if let Some(time) = timestamp_ms(tag) {
                    times.push(time);
                } else if let Some((key, value)) = tag.split_once(':')
                    && key.bytes().all(|b| b.is_ascii_alphabetic())
                {
                    metadata = true;
                    if key.eq_ignore_ascii_case("offset")
                        && let Ok(ms) = value.trim().parse()
                    {
                        offset = ms;
                    }
                } else {
                    break;
                }
                rest = after;
            }
            if times.is_empty() {
                if !metadata {
                    plain.push(parse_row(rest, None).0);
                }
            } else {
                let (text, row) = parse_row(rest, times.first().copied());
                entries.extend(
                    times
                        .into_iter()
                        .map(|time| (time, text.clone(), row.clone())),
                );
            }
        }
        if entries.is_empty() {
            let text = plain.join("\n");
            if text.trim().is_empty() {
                return Self::default();
            }
            let text = text.trim().to_owned();
            let mut start = 0;
            let rows = text
                .split('\n')
                .map(|line| {
                    let end = start + line.len();
                    let row = Row {
                        bytes: start..end,
                        ..Row::default()
                    };
                    start = end + 1;
                    row
                })
                .collect();
            let cue = Cue { at: 0, text, rows };
            return Self { cues: vec![cue] };
        }
        entries.sort_by_key(|entry| entry.0);
        let mut cues: Vec<Cue> = Vec::new();
        for (time, text, row) in entries {
            let at = time.saturating_sub(offset);
            if cues.last().is_none_or(|cue| cue.at != at) {
                cues.push(Cue {
                    at,
                    ..Cue::default()
                });
            }
            cues.last_mut().unwrap().push(&text, row);
        }
        Self { cues }
    }

    pub fn index_at(&self, seconds: f64) -> Option<usize> {
        if !seconds.is_finite() || seconds < 0. {
            return None;
        }
        self.cues
            .partition_point(|c| c.at as f64 / 1000. <= seconds)
            .checked_sub(1)
    }

    pub fn frame(&self, seconds: f64, song_end_seconds: f64) -> Option<LyricFrame<'_>> {
        self.frame_with_end(seconds, || song_end_seconds)
    }

    /// 편집 중인 프로젝트는 마지막 구절에 도달했을 때만 곡 길이를 계산한다.
    pub fn frame_with_end(
        &self,
        seconds: f64,
        song_end: impl FnOnce() -> f64,
    ) -> Option<LyricFrame<'_>> {
        let index = self.index_at(seconds)?;
        let cue = &self.cues[index];
        let end_seconds = self.cues.get(index + 1).map_or_else(
            || song_end().max(cue.at as f64 / 1000.),
            |c| c.at as f64 / 1000.,
        );
        Some(LyricFrame {
            index,
            cue,
            end_seconds,
            relative_ms: seconds * 1000. - cue.at as f64 + 1e-7,
        })
    }

    pub fn line(&self, index: usize) -> Option<&str> {
        self.cues.get(index).map(|c| c.text.as_str())
    }

    pub fn lines(&self) -> impl Iterator<Item = &str> {
        self.cues.iter().map(|c| c.text.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cues_handle_offsets_repeated_times_translations_silence_and_backward_seeks() {
        let l = Lyrics::parse(
            "\u{feff}[ar:작곡가]\r\n[00:02.0][00:04.00]<00:02.12>오늘 <봄>\n[00:02]Today\n[00:03.250]\n[offset:100]",
        );
        let at = |time| l.index_at(time).and_then(|i| l.line(i));
        assert_eq!(at(1.899), None);
        assert_eq!(at(1.900), Some("오늘 <봄>\nToday"));
        assert_eq!(at(3.150), Some(""));
        assert_eq!(at(4.), Some("오늘 <봄>"));
        assert_eq!(at(2.5), Some("오늘 <봄>\nToday"));
    }

    #[test]
    fn untimed_lyrics_remain_readable_and_metadata_alone_is_empty() {
        let l = Lyrics::parse("[ar:봄]\n첫 줄\n\n다음 줄");
        assert_eq!(l.line(0), Some("첫 줄\n\n다음 줄"));
        assert_eq!(Lyrics::parse("[ti:제목]\n  ").index_at(8.), None);
        let rows: Vec<_> = l
            .frame(0., 8.)
            .unwrap()
            .lines()
            .map(|l| (l.remaining, l.enhanced))
            .collect();
        assert_eq!(rows, [("첫 줄", false), ("", false), ("다음 줄", false)]);
    }

    #[test]
    fn a2_offsets_repeats_and_simultaneous_lines_keep_independent_grapheme_time() {
        let lyrics = Lyrics::parse(
            "[00:01][00:09]<00:02>가👩‍🎤<00:04> 별<00:05>\n[00:01]<00:01>가<00:04>요\n[00:06]\n[offset:100]",
        );
        let sung = |time, i| lyrics.frame(time, 14.).unwrap().line(i).unwrap().sung;
        assert!(lyrics.frame(0.899, 14.).is_none());
        assert_eq!(sung(0.90, 0), "");
        assert_eq!(sung(0.90, 1), "가");
        assert_eq!(sung(1.90, 0), "가");
        assert_eq!(sung(2.90, 0), "가👩‍🎤 ");
        assert_eq!(sung(3.90, 0), "가👩‍🎤 별");
        assert_eq!(sung(5.89, 1), "가요");
        assert_eq!(lyrics.frame(6., 14.).unwrap().lines().len(), 0);
        assert_eq!(sung(9.90, 0), "가");
        assert_eq!(sung(1.90, 0), "가");
    }

    #[test]
    fn groups_end_at_next_mark_or_cue_or_song_and_plain_text_stays_uncolored() {
        let lyrics = Lyrics::parse(
            "[00:00]도레<00:02.500>미파<00:04.500>\n[00:08]일반 <태그>\n[00:10]<00:11>가나다라",
        );
        let line = |t| lyrics.frame(t, 15.).unwrap().line(0).unwrap();
        assert_eq!((line(0.).sung, line(0.).remaining), ("도", "레미파"));
        assert_eq!(line(2.499).sung, "도레");
        assert_eq!(line(2.5).sung, "도레미");
        assert_eq!(line(7.).sung, "도레미파");
        assert_eq!(
            (line(8.).sung, line(8.).remaining, line(8.).enhanced),
            ("", "일반 <태그>", false)
        );
        assert_eq!(line(10.9).sung, "");
        assert_eq!(line(13.).sung, "가나다");
        assert_eq!(line(15.).sung, "가나다라");
        assert!(lyrics.frame(f64::NAN, 15.).is_none());
        assert!(lyrics.frame(-0.001, 15.).is_none());
        let bounded = Lyrics::parse("[00:00]<00:01>별빛\n[00:05]다음");
        assert_eq!(
            bounded
                .frame_with_end(3., || panic!("unused song end"))
                .unwrap()
                .line(0)
                .unwrap()
                .sung,
            "별빛"
        );
    }

    #[test]
    fn malformed_or_decreasing_tags_cannot_split_a_combining_sequence() {
        let lyrics = Lyrics::parse("[00:00]<00:01>e<00:02>\u{301}<00:00>! <3 <00:99>\n[00:05]끝");
        let cue = lyrics.frame(1., 6.).unwrap();
        assert_eq!(cue.text(), "e\u{301}! <3 <00:99>");
        assert_eq!(cue.line(0).unwrap().sung, "e\u{301}");
        assert!(cue.line(1).is_none());
    }
}
