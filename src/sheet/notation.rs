use crate::project::Track;
use std::fmt::Write;

pub const WIDTH: f32 = 595.276;
pub const HEIGHT: f32 = 841.890;
const BAR: usize = 16; // Sixteenth-note grid, four quarter notes per measure.
const ROWS: usize = 6;
const SPACE: f32 = 6.0;

struct Chord {
    start: usize,
    end: usize,
    keys: Vec<u8>,
}

pub struct Part {
    voices: Vec<Vec<Chord>>,
    bars: usize,
    pub empty: bool,
}

impl Part {
    pub fn new(track: &Track) -> Self {
        let mut notes = Vec::with_capacity(track.notes.len());
        for n in &track.notes {
            let end = n.at + n.len;
            if !end.is_finite() || n.at < 0. || n.len <= 0. || end >= (usize::MAX / 64) as f64 {
                continue;
            }
            let start = (n.at * 4.).round() as usize;
            notes.push((start, ((end * 4.).round() as usize).max(start + 1), n.key));
        }
        notes.sort_unstable();
        let empty = notes.is_empty();
        let mut voices: Vec<Vec<Chord>> = vec![vec![]];
        let mut bars = 1;
        for group in notes.chunk_by(|a, b| a.0 == b.0 && a.1 == b.1) {
            let (start, end, _) = group[0];
            bars = bars.max(end.div_ceil(BAR));
            let lane = voices
                .iter()
                .position(|v| v.last().is_none_or(|c| c.end <= start));
            let lane = lane.unwrap_or_else(|| {
                voices.push(vec![]);
                voices.len() - 1
            });
            let mut keys: Vec<_> = group.iter().map(|n| n.2).collect();
            keys.dedup();
            voices[lane].push(Chord { start, end, keys });
        }
        Self {
            voices,
            bars,
            empty,
        }
    }

    pub fn pages(&self) -> usize {
        self.bars
            .div_ceil(2)
            .saturating_mul(self.voices.len())
            .div_ceil(ROWS)
    }

    pub fn svg(&self, page: usize, title: &str, channel: &str) -> String {
        let mut s = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}"><rect width="100%" height="100%" fill="white"/><g fill="#191919" font-family="Unifont, Noto Sans CJK KR">"##
        );
        label(&mut s, 32., 41., 19., title, 56);
        label(&mut s, 32., 65., 13., channel, 75);
        for line in 0..ROWS {
            let row = page * ROWS + line;
            let bar = row / self.voices.len() * 2;
            if bar >= self.bars {
                break;
            }
            let voice = row % self.voices.len();
            let lane = &self.voices[voice];
            let y = 144. + line as f32 * 113.;
            let last = (bar + 2).min(self.bars);
            let begin = lane.partition_point(|c| c.end <= bar * BAR);
            let stop = lane.partition_point(|c| c.start < last * BAR);
            let chords = &lane[begin..stop];
            let pitches = chords.iter().flat_map(|c| &c.keys);
            let (sum, count) =
                pitches.fold((0usize, 0usize), |(s, n), k| (s + usize::from(*k), n + 1));
            let bass = count > 0 && sum < count * 57;
            let row_label = if self.voices.len() > 1 {
                format!("{}   ·   성부 {}", bar + 1, voice + 1)
            } else {
                (bar + 1).to_string()
            };
            label(&mut s, 32., y - 45., 10., &row_label, 32);
            for k in 0..5 {
                line_to(
                    &mut s,
                    32.,
                    y - k as f32 * SPACE,
                    75. + 243.5 * (last - bar) as f32,
                    y - k as f32 * SPACE,
                    0.65,
                );
            }
            glyph(
                &mut s,
                34.,
                y - if bass { 3. } else { 1. } * SPACE,
                if bass { 0xe062 } else { 0xe050 },
            );
            if bar == 0 {
                glyph(&mut s, 55., y - 3. * SPACE, 0xe084);
                glyph(&mut s, 55., y - SPACE, 0xe084);
            }
            for b in bar..last {
                let left = 75. + (b - bar) as f32 * 243.5;
                measure(&mut s, chords, b, left, y, bass);
                line_to(&mut s, left + 243.5, y - 4. * SPACE, left + 243.5, y, 1.);
            }
        }
        label(
            &mut s,
            32.,
            812.,
            10.,
            &format!("{} / {}", page + 1, self.pages()),
            40,
        );
        s.push_str("</g></svg>");
        s
    }
}

fn label(s: &mut String, x: f32, y: f32, size: f32, text: &str, limit: usize) {
    let mut value: String = text
        .chars()
        .filter(|c| !c.is_control())
        .take(limit)
        .collect();
    if text.chars().count() > limit {
        value.push('…');
    }
    let value = value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    // A CJK character can occupy a whole em. Fit long labels to the printable area.
    let size = size.min(
        524. / value
            .chars()
            .map(|c| if c.is_ascii() { 0.5 } else { 1. })
            .sum::<f32>()
            .max(1.),
    );
    write!(
        s,
        r#"<text x="{x}" y="{y}" font-size="{size}">{value}</text>"#
    )
    .unwrap();
}

fn glyph(s: &mut String, x: f32, y: f32, code: u32) {
    write!(
        s,
        r#"<text x="{x}" y="{y}" font-family="Bravura" font-size="24">&#{code};</text>"#
    )
    .unwrap();
}
fn line_to(s: &mut String, x: f32, y: f32, end: f32, bottom: f32, width: f32) {
    write!(
        s,
        r#"<path d="M{x} {y} L{end} {bottom}" stroke="black" stroke-width="{width}"/>"#
    )
    .unwrap();
}

fn measure(s: &mut String, chords: &[Chord], bar: usize, left: f32, y: f32, bass: bool) {
    let start = bar * BAR;
    let end = start + BAR;
    let mut cursor = start;
    let mut altered = [false; 128];
    while cursor < end {
        let i = chords.partition_point(|c| c.end <= cursor);
        let next = chords.get(i);
        let active = next.filter(|c| c.start <= cursor);
        let until = active
            .map(|c| c.end)
            .or_else(|| next.map(|c| c.start))
            .unwrap_or(end)
            .min(end);
        let remaining = until - cursor;
        let (ticks, base, dotted) = [
            (16, 16, false),
            (12, 8, true),
            (8, 8, false),
            (6, 4, true),
            (4, 4, false),
            (3, 2, true),
            (2, 2, false),
            (1, 1, false),
        ]
        .into_iter()
        .find(|(n, _, _)| *n <= remaining)
        .unwrap();
        let x = left + 9. + (cursor - start) as f32 * 14.25;
        if let Some(c) = active {
            for &key in &c.keys {
                draw_note(
                    s,
                    x,
                    y,
                    key,
                    bass,
                    base,
                    dotted,
                    c.start < cursor && cursor == start,
                    (c.end > cursor + ticks).then_some(if cursor + ticks == end {
                        left + 243.5
                    } else {
                        x + ticks as f32 * 14.25
                    }),
                    &mut altered,
                );
            }
        } else {
            let rest = match base {
                16 => 0xe4e3,
                8 => 0xe4e4,
                4 => 0xe4e5,
                2 => 0xe4e6,
                _ => 0xe4e7,
            };
            glyph(
                s,
                if base == 16 { left + 114. } else { x },
                if base == 16 {
                    y - 3. * SPACE
                } else {
                    y - 2. * SPACE
                },
                rest,
            );
            if dotted {
                dot(s, x + 10., y - 2.5 * SPACE);
            }
        }
        cursor += ticks;
    }
}
fn dot(s: &mut String, x: f32, y: f32) {
    write!(s, r#"<circle cx="{x}" cy="{y}" r="1.2"/>"#).unwrap();
}
#[allow(clippy::too_many_arguments)]
fn draw_note(
    s: &mut String,
    x: f32,
    bottom: f32,
    key: u8,
    bass: bool,
    base: usize,
    dotted: bool,
    tie_in: bool,
    tie_end: Option<f32>,
    altered: &mut [bool; 128],
) {
    let pitch = key as usize;
    let degree = pitch / 12 * 7 + [0, 0, 1, 1, 2, 3, 3, 4, 4, 5, 5, 6][pitch % 12];
    let mut step = degree as i32 - if bass { 25 } else { 37 }; // G2 or E4 on the bottom line
    let mut octave = 0i32;
    while step > 16 {
        step -= 7;
        octave += 1;
    }
    while step < -8 {
        step += 7;
        octave -= 1;
    }
    let y = bottom - step as f32 * SPACE / 2.;
    if octave != 0 {
        label(s, x - 2., y - 7., 7., &format!("{octave:+}oct"), 8);
    }
    for k in (-8..=16).filter(|k| k % 2 == 0 && ((*k < 0 && *k >= step) || (*k > 8 && *k <= step)))
    {
        let ly = bottom - k as f32 * SPACE / 2.;
        line_to(s, x - 2., ly, x + 9., ly, 0.7);
    }
    let sharp = matches!(pitch % 12, 1 | 3 | 6 | 8 | 10);
    if sharp != altered[degree] || (sharp && tie_in) {
        glyph(s, x - 7., y, if sharp { 0xe262 } else { 0xe261 });
    }
    altered[degree] = sharp;
    glyph(
        s,
        x,
        y,
        match base {
            16 => 0xe0a2,
            8 => 0xe0a3,
            _ => 0xe0a4,
        },
    );
    if base < 16 {
        let up = step < 4;
        let sx = if up { x + 6.8 } else { x + 0.4 };
        let tip = y + if up { -19. } else { 19. };
        line_to(s, sx, y, sx, tip, 0.85);
        if base <= 2 {
            glyph(
                s,
                sx,
                tip,
                match (base, up) {
                    (2, true) => 0xe240,
                    (2, false) => 0xe241,
                    (_, true) => 0xe242,
                    _ => 0xe243,
                },
            );
        }
    }
    if dotted {
        dot(s, x + 10., if step % 2 == 0 { y - 3. } else { y });
    }
    let arcs = [
        tie_in.then_some((x - 7., x)),
        tie_end.map(|end| (x + 7., end)),
    ];
    for (a, b) in arcs.into_iter().flatten() {
        let span = b - a;
        write!(
            s,
            r#"<path d="M{a} {} q{} 5 {span} 0" fill="none" stroke="black" stroke-width="0.8"/>"#,
            y + 3.,
            span / 2.
        )
        .unwrap();
    }
}
