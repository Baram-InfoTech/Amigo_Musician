//! cargo run -p amm-runtime --example disco_shark -- engines/Samples
//! 캠프의 문답 놀이를 4마디 단위로 엮었다. 외부 악보나 녹음은 읽지 않는다.
mod common;
use amm_runtime::project::{Family, Note, Project};
use std::{f32::consts::TAU, path::PathBuf};

const NOTICE: &str = include_str!("../../engines/Samples/DiscoShark.txt");
const BARS: usize = 44;
const RATE: u32 = 32000;
// 이름, 기준음, 초, 음량, 좌우 위치. 건반과 현은 떼는 순간부터 짧은 잔향을 둔다.
const SOUNDS: [(&str, u8, f32, f32, f32); 9] = [
    ("Sunfin Brass", 72, 1.4, 0.85, -0.09),
    ("Pearl FM", 76, 1.0, 0.84, 0.35),
    ("Reef Chops", 64, 0.48, 0.63, -0.49),
    ("Tide Strings", 64, 2.9, 0.45, 0.4),
    ("Rubber Bass", 38, 1.5, 0.66, 0.0),
    ("Dive Kick", 36, 0.41, 0.83, 0.0),
    ("Double Clap", 39, 0.33, 0.90, -0.16),
    ("Foam Hat", 42, 0.10, 0.95, 0.32),
    ("Splash Hat", 46, 0.35, 0.84, -0.29),
];

fn sounds(song: &mut Project) {
    let mut seed = 0x146bacu32;
    for (i, (name, key, duration, gain, x)) in SOUNDS.into_iter().enumerate() {
        let hz = 440. * 2f32.powf((key as f32 - 69.) / 12.);
        let mut previous = 0.;
        let pcm = (0..(RATE as f32 * duration) as usize)
            .map(|n| {
                let t = n as f32 / RATE as f32;
                let a = TAU * hz * t;
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let white = (seed >> 8) as f32 / 8388608. - 1.;
                let air = (white - previous) * 0.5;
                previous = white;
                let env = |k: f32| (-k * t).exp();
                let s = match i {
                    0 => {
                        let p = a - 0.34 * (1. - env(72.)) + 0.075 * (TAU * 5.3 * t).sin();
                        (p.sin() * 0.42
                            + (p * 1.005).sin() * 0.14
                            + (p * 2.).sin() * 0.19
                            + (3. * p).sin() * 0.11
                            + (p * 4.).sin() * 0.08 * env(4.))
                            * (1. - env(170.))
                            * env(1.35)
                    }
                    1 => {
                        (a + 1.9 * env(9.) * (a * 3.002).sin()).sin() * 0.62 * env(5.)
                            + 0.14 * (a * 2.).sin() * env(6.)
                    }
                    2 => {
                        ((a + 0.68 * env(16.) * (3. * a).sin()).sin() * 0.4
                            + (a * 2.).sin() * 0.21
                            + (a * 4.01).sin() * 0.18)
                            * env(14.)
                            + air * 0.18 * env(86.)
                    }
                    3 => {
                        (1. - env(7.))
                            * (0.16 * (a * 0.994).sin()
                                + 0.19 * a.sin()
                                + 0.14 * (a * 1.006).sin()
                                + 0.13 * (2.002 * a).sin()
                                + 0.073 * (3. * a).sin()
                                + 0.045 * (4.01 * a).sin())
                            * env(0.48)
                    }
                    4 => {
                        (0.64 * (a + 0.54 * (2. * a).sin() * env(17.)).sin()
                            + 0.21 * (2. * a).sin()
                            + 0.09 * (3. * a).sin())
                            * env(2.6)
                    }
                    5 => {
                        0.91 * (TAU * (51. * t + 2.35 * (1. - env(37.)))).sin() * env(11.)
                            + 0.08 * air * env(170.)
                    }
                    6 => {
                        let bursts = [0., 0.011, 0.024]
                            .into_iter()
                            .filter(|&d| t >= d)
                            .map(|d| (-115. * (t - d)).exp())
                            .sum::<f32>();
                        (air * 0.46 + white * 0.24) * (bursts * 0.71 + 0.53 * env(19.))
                            + 0.22 * (TAU * 192. * t).sin() * env(32.)
                    }
                    _ => {
                        (0.51 * air
                            + 0.075 * (TAU * 6229. * t).sin()
                            + 0.064 * (TAU * 8731. * t).sin())
                            * env(if i == 7 { 57. } else { 13. })
                    }
                };
                (s * 31000. * ((duration - t) * 24.).clamp(0., 1.)) as i16
            })
            .collect();
        let family = match i {
            3 => Family::Strings,
            5.. => Family::Drums,
            _ => Family::Keys,
        };
        let id = song.add(name, RATE, pcm, key, family);
        song.patches[id].gain = gain;
        song.patches[id].release = match i {
            3 => 0.19,
            4 => 0.025,
            _ => 0.055,
        };
        let track = song.track(name, id);
        song.tracks[track].position = Some([x, 0., 0.]);
    }
}

// 각 행의 두 숫자열은 영어와 한국어의 독립적인 16분음표 위치다.
// 0~f는 한 마디의 16스텝이며, | 는 단어 안의 음절 경계다.
const WORDS: [(&str, &str, &str, &str); 37] = [
    (
        "Lit|tle fin, tap a star",
        "0358ac",
        "아기 상어, 별을 톡",
        "0358ace",
    ),
    (
        "Lit|tle fin, tap the moon",
        "0358ac",
        "아기 상어, 달을 톡",
        "0358ace",
    ),
    (
        "Lit|tle fin, tap the night",
        "0358ac",
        "아기 상어, 밤을 톡",
        "0358ace",
    ),
    (
        "Click! The lights come on",
        "0368a",
        "반짝, 불이 켜져",
        "0368ac",
    ),
    (
        "Ma|ma shark, slide to the left",
        "0358abd",
        "엄마 상어, 왼쪽으로",
        "03578abd",
    ),
    (
        "Pa|pa shark, slide to the right",
        "0358abd",
        "아빠 상어, 오른쪽으로",
        "03578abde",
    ),
    (
        "Tail to tail, we make a wheel",
        "03578ad",
        "온 가족이 꼬리 맞대",
        "03578abd",
    ),
    ("One, two, spin!", "036", "하나 둘, 돌아", "036ac"),
    (
        "Dis|co Shark, a|round we go",
        "03678ac",
        "디스코상어, 둥글게",
        "023568ac",
    ),
    (
        "Sil|ver rip|ples down be|low",
        "03568ac",
        "은빛 물결, 발밑에",
        "03568ac",
    ),
    (
        "Clap your fins, then clap once more",
        "03678ac",
        "지느러미 짝, 한 번 더",
        "023568ac",
    ),
    ("O|cean dis|co floor!", "0368c", "바닷속은 춤판", "0368ac"),
    (
        "Grand|ma blows a bub|ble",
        "0358ac",
        "할머니가 공기 방울",
        "02358ace",
    ),
    (
        "On his nose it wob|bles",
        "0358ac",
        "할아버지 코에 뽀글",
        "02358ace",
    ),
    (
        "Hang|ing by a whisk|er",
        "0358ac",
        "턱수염에 매달렸다",
        "02358ace",
    ),
    ("Pop! There it goes", "036a", "퐁, 터졌네", "036a"),
    (
        "Swim up to the sur|face",
        "03578b",
        "수면 위로, 헤엄쳐",
        "03578bd",
    ),
    (
        "Swim a|long the star|light",
        "03578b",
        "별을 따라, 헤엄쳐",
        "03578bd",
    ),
    (
        "Fast|er through the foam",
        "0357a",
        "물살 가르며 더 빨리",
        "03578abd",
    ),
    ("Breathe, then dive!", "06a", "숨 한 번, 쏙", "036a"),
    (
        "Dis|co Shark, a|round we go",
        "03678ac",
        "디스코상어, 둥글게",
        "023568ac",
    ),
    (
        "Cir|cles in the sand be|low",
        "03568ac",
        "모래 위에 동그라미",
        "023568ac",
    ),
    (
        "Draw a line with ev|ery fin",
        "03568ac",
        "등지느러미로 그려 봐",
        "0123568ac",
    ),
    ("Ride that wave a|gain", "0368c", "다시 물결 속에", "0368ac"),
    (
        "Hush, the o|cean takes a breath",
        "0358ace",
        "쉿, 바다의 숨소리",
        "0358ace",
    ),
    (
        "Tap it with your fin|ger|tips",
        "0358ace",
        "손끝으로 톡톡",
        "0358ac",
    ),
    ("Tap it with your toes", "0358c", "발끝으로 톡톡", "0358ac"),
    ("Ev|ery|bod|y rise!", "0368a", "다 같이, 위로", "036ac"),
    (
        "Lit|tle fin, tap a star",
        "0358ad",
        "아기 상어, 별을 톡",
        "03578ad",
    ),
    (
        "Big fins, tap the moon",
        "0358b",
        "엄마 아빠, 달을 톡",
        "03578ad",
    ),
    (
        "Light the o|cean up to|night",
        "03578ad",
        "온 바다가 불을 밝혀",
        "03578abd",
    ),
    ("One, two, spin!", "036", "하나 둘, 돌아", "036ac"),
    (
        "Dis|co Shark, a|round we go",
        "03678ac",
        "디스코상어, 둥글게",
        "023568ac",
    ),
    (
        "Sil|ver rip|ples down be|low",
        "03568ac",
        "은빛 물결, 발밑에",
        "03568ac",
    ),
    (
        "We drew a star with our tails",
        "03568ac",
        "우리 꼬리로 그린 별",
        "023568ac",
    ),
    ("Shin|ing till the dawn", "0368c", "새벽까지 반짝", "0368ac"),
    (
        "Good|night, lit|tle star!",
        "0368c",
        "안녕, 작은 별!",
        "0368c",
    ),
];

fn karaoke() -> String {
    use amm_runtime::lyrics::format_timestamp_ms as stamp;
    let mut lrc = String::new();
    for (i, (en, beats_en, ko, beats_ko)) in WORDS.iter().enumerate() {
        // 40~41마디의 기악 간주에는 앞의 가사가 남지 않도록 빈 큐를 둔다.
        if i == 36 {
            lrc.push_str("[01:20.000]\n");
        }
        let start = if i == 36 {
            84000
        } else {
            8000 + i as u64 * 2000
        };
        for (text, steps) in [(en, beats_en), (ko, beats_ko)] {
            lrc.push_str(&format!("[{}]", stamp(start)));
            let mut marks = steps.chars();
            let mut boundary = true;
            for c in text.chars() {
                if c == '|' {
                    boundary = true;
                    continue;
                }
                if c.is_alphanumeric() && (boundary || !c.is_ascii()) {
                    let step = marks
                        .next()
                        .unwrap_or_else(|| panic!("Missing syllable in {text}"))
                        .to_digit(16)
                        .unwrap();
                    lrc.push_str(&format!("<{}>", stamp(start + 125 * u64::from(step))));
                }
                lrc.push(c);
                boundary = c == ' ';
            }
            assert!(marks.next().is_none(), "Extra mark in {text}");
            lrc.push_str(&format!("<{}>\n", stamp(start + 2000)));
        }
    }
    lrc.push_str("[01:27.000]");
    lrc
}

fn main() -> anyhow::Result<()> {
    let dir = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| "engines/Samples".into());
    let mut song = Project::empty();
    song.title = "디스코상어 · Disco Shark".into();
    song.song_info.composer = "Baram InfoTech LLC".into();
    song.song_info.description = NOTICE.into();
    song.bpm = 120.;
    song.song_info.lyrics = karaoke();
    sounds(&mut song);
    let mut events = Vec::new();
    // 9개 트랙을 5줄에 표시한다. 첫 바이트의 상위 5비트에 긴 곡의 시작 스텝 상위 비트를 담는다.
    let mut hit = |track: usize, step: usize, len: u8, keys: &[u8], strength: f32| {
        let lane = [0, 1, 2, 2, 3, 4, 4, 4, 4][track];
        events.extend([lane | ((step >> 8) as u8) << 3, step as u8, len]);
        for &key in keys {
            song.tracks[track].notes.push(Note {
                at: step as f64 / 4.,
                len: len as f64 / 4.,
                key,
                strength,
                patch: None,
                pitch_curve: None,
                articulation: None,
            });
        }
    };
    // D단조의 문답과 B♭ 장7화음에서 열리는 후렴. 마지막 12마디는 온음 위로 전조한다.
    let verse = [
        (38, [53, 60, 64, 69]),
        (31, [53, 59, 64, 69]),
        (36, [52, 59, 62, 67]),
        (33, [55, 58, 61, 64]),
    ];
    let hook = [
        (34, [53, 57, 62, 65]),
        (36, [52, 55, 60, 69]),
        (33, [55, 60, 64, 67]),
        (38, [53, 57, 60, 64]),
    ];
    let calls = [[69, 72, 77], [69, 71, 76], [67, 72, 76], [73, 76, 79]];
    let replies = [
        [81, 77, 76, 72, 74, 77],
        [79, 76, 74, 71, 69, 71],
        [79, 76, 72, 74, 76, 79],
        [76, 73, 70, 69, 73, 76],
    ];
    let chorus = [
        [77, 74, 72, 74, 77, 81],
        [79, 76, 72, 69, 72, 76],
        [76, 72, 69, 72, 76, 79],
        [77, 76, 72, 69, 72, 74],
    ];
    for b in 0..BARS {
        let t = b * 16;
        let part = b / 4;
        let j = b % 4;
        let up = if part >= 8 { 2 } else { 0 };
        let refrain = matches!(part, 3 | 6 | 9 | 10);
        let (root, chord) = if refrain { hook[j] } else { verse[j] };
        let root = root + up;
        let chord = chord.map(|k| k + up);
        if b == 43 {
            hit(0, t, 8, &[76], 0.9);
            hit(1, t + 3, 4, &[83, 88], 0.6);
            hit(3, t, 12, &chord, 0.8);
            hit(4, t, 8, &[root], 0.94);
            hit(5, t, 1, &[36], 0.98);
            hit(8, t, 1, &[46], 0.7);
            continue;
        }
        let breakdown = part == 7 && j < 3;
        if !breakdown {
            for off in [0, 4, 8, 12] {
                if (part == 4 || b < 2) && off % 8 != 0 {
                    continue;
                }
                hit(5, t + off, 1, &[36], if off == 0 { 0.98 } else { 0.86 });
            }
            for (off, len, interval) in [
                (0, 3, 0),
                (3, 1, 7),
                (6, 2, 12),
                (8, 3, 0),
                (11, 1, 7),
                (14, 2, 12),
            ] {
                if (b < 2 || part == 4) && off % 2 != 0 {
                    continue;
                }
                hit(
                    4,
                    t + off,
                    len,
                    &[root + interval],
                    if interval == 0 { 0.95 } else { 0.74 },
                );
            }
            if b > 1 {
                for off in [2, 5, 7, 10, 14] {
                    if off == 5 && !refrain {
                        continue;
                    }
                    hit(
                        2,
                        t + off,
                        1,
                        &chord[1..],
                        if off % 2 == 0 { 0.68 } else { 0.46 },
                    );
                }
            }
        }
        if b > 0 {
            for off in [4, 12] {
                hit(6, t + off, 1, &[39], if breakdown { 0.49 } else { 0.86 });
            }
            if j == 3 && part != 10 {
                for off in [14, 15] {
                    hit(6, t + off, 1, &[39], 0.52);
                }
            }
        }
        for off in 0..16 {
            if (breakdown || b < 2) && off % 4 != 2 {
                continue;
            }
            if off % 2 == 1 && !(part == 5 && j >= 2 || j == 3 && off >= 13) {
                continue;
            }
            if off % 4 == 2 && !breakdown && b >= 2 {
                hit(8, t + off, 1, &[46], 0.7);
            } else {
                hit(7, t + off, 1, &[42], if off % 2 == 0 { 0.53 } else { 0.32 });
            }
        }
        if refrain || matches!(part, 0 | 2 | 8) || j == 3 {
            hit(3, t, if refrain { 14 } else { 7 }, &chord, 0.66);
        }
        if refrain {
            for (n, (off, len)) in [(0, 3), (3, 2), (6, 2), (8, 2), (10, 1), (12, 3)]
                .into_iter()
                .enumerate()
            {
                let key = chorus[j][n] + up;
                hit(
                    0,
                    t + off,
                    len,
                    &[key],
                    if n % 2 == 0 { 0.84 } else { 0.72 },
                );
                if part == 9 || n == 5 {
                    hit(1, t + off, len, &[key + 12], 0.43);
                }
            }
        } else if j == 3 {
            for (off, k) in [(0, 73), (3, 76), (6, 79), (10, 76)] {
                hit(0, t + off, 2, &[k + up], 0.79);
            }
            if part == 7 {
                for (n, k) in [71, 74, 78, 81].into_iter().enumerate() {
                    hit(1, t + 12 + n, 1, &[k], 0.81);
                }
            }
        } else {
            let fast = matches!(part, 2 | 5 | 8);
            let voice = if breakdown || part == 0 { 1 } else { 0 };
            for (n, off) in [0, 3, 5].into_iter().enumerate() {
                let key = calls[j][n] + up - if part == 2 || part == 4 { 12 } else { 0 };
                hit(voice, t + off, 2, &[key], 0.82);
            }
            let offsets: &[usize] = if fast {
                &[7, 8, 10, 11, 13, 14]
            } else {
                &[8, 10, 12, 14]
            };
            for (n, &off) in offsets.iter().enumerate() {
                let key = replies[j][n] + up + if part == 1 { 12 } else { 0 };
                hit(1, t + off, if part == 4 { 1 } else { 2 }, &[key], 0.78);
            }
        }
    }
    for track in &mut song.tracks {
        track.notes.sort_by(|a, b| a.at.total_cmp(&b.at));
        println!("{}: {} notes", track.name, track.notes.len());
    }
    common::export(
        &dir,
        "DiscoShark",
        song,
        events,
        BARS,
        ("DiscoShark.txt", NOTICE.as_bytes()),
    )
}
