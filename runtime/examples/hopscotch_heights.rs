//! cargo run -p amm-runtime --example hopscotch_heights -- engines/Samples
//! 구름길 폴짝. 기존 합성 악기만 읽고 독립적인 40마디 악보를 만든다.
use amm_runtime::{
    bank::Bank,
    linked,
    project::{Note, Project},
};
use std::path::PathBuf;

// 각 마디의 베이스와 반주 보이싱. 16마디 뒤에는 내림나장조를 거쳐
// 라단조로 내려갔다가 마지막 여덟 마디에서 바장조로 돌아온다.
type Chord = (u8, [u8; 3]);
const F: Chord = (41, [57, 60, 65]);
const D7: Chord = (38, [54, 60, 69]);
const GM: Chord = (31, [58, 62, 65]);
const C7: Chord = (36, [58, 64, 67]);
const BB: Chord = (34, [58, 62, 65]);
const AM: Chord = (33, [57, 60, 64]);
const DM: Chord = (38, [57, 62, 65]);
const G7: Chord = (31, [59, 62, 65]);
#[rustfmt::skip]
const HARMONY: [Chord; 40] = [
    F, D7, GM, C7, AM, DM, G7, C7,
    F, D7, GM, C7, BB, (34, [56, 61, 65]), F, (41, [57, 63, 67]),
    BB, (39, [55, 62, 67]), AM, D7, GM, C7, F, (33, [55, 61, 64]),
    DM, AM, BB, F, GM, DM, G7, C7,
    F, D7, GM, C7, BB, (34, [56, 61, 65]), F, C7,
];

// 16분음표 위치와 MIDI 음높이. 두 번째 주제에서는 약박으로 시작하고
// 중간의 낮은 통로에서는 벨이 선율을 맡는다.
type Phrase = &'static [(u8, u8)];
const HOOK: [Phrase; 4] = [
    &[(0, 77), (3, 72), (5, 74), (6, 81), (10, 79), (12, 77)],
    &[
        (0, 78),
        (3, 74),
        (5, 72),
        (6, 69),
        (10, 72),
        (12, 74),
        (14, 78),
    ],
    &[(0, 79), (4, 74), (6, 70), (9, 72), (10, 74), (12, 77)],
    &[(0, 76), (3, 72), (6, 70), (8, 67), (11, 70), (12, 72)],
];
const TURN: [Phrase; 4] = [
    &[(0, 76), (2, 79), (4, 81), (7, 79), (8, 76), (12, 72)],
    &[(0, 74), (2, 77), (4, 81), (7, 77), (8, 74), (12, 69)],
    &[(0, 71), (3, 74), (6, 77), (9, 79), (12, 83)],
    &[(0, 82), (2, 79), (4, 76), (6, 72), (10, 67), (14, 76)],
];
const LAND: [Phrase; 4] = [
    &[(0, 82), (4, 81), (6, 77), (10, 74), (12, 70)],
    &[(0, 80), (4, 77), (6, 73), (10, 70), (12, 68)],
    &[(0, 69), (3, 72), (6, 77), (8, 81), (12, 84)],
    &[(0, 87), (4, 84), (6, 81), (10, 79), (12, 77)],
];
const SKY: [Phrase; 8] = [
    &[(2, 74), (4, 77), (8, 82), (14, 81)],
    &[(0, 79), (6, 74), (8, 75), (12, 79)],
    &[(2, 72), (4, 76), (8, 81), (14, 79)],
    &[(0, 78), (6, 72), (8, 74), (12, 78)],
    &[(0, 79), (3, 82), (6, 86), (10, 84), (12, 82)],
    &[(0, 84), (3, 79), (6, 76), (10, 74), (12, 72)],
    &[(0, 69), (4, 72), (6, 74), (8, 77)],
    &[(0, 76), (4, 73), (6, 69), (10, 67), (12, 64), (14, 61)],
];
const TUNNEL: [Phrase; 8] = [
    &[(0, 62), (2, 69), (4, 65), (6, 69), (9, 74), (12, 72)],
    &[(0, 69), (3, 64), (6, 60), (8, 64), (11, 67), (14, 69)],
    &[(0, 70), (2, 77), (4, 74), (6, 77), (9, 82), (12, 81)],
    &[(0, 77), (3, 72), (6, 69), (8, 65), (12, 69)],
    &[(0, 70), (3, 67), (6, 62), (10, 65), (12, 67)],
    &[(0, 69), (3, 65), (6, 62), (10, 65), (12, 69)],
    &[(0, 71), (2, 74), (4, 77), (6, 79), (8, 83), (12, 86)],
    &[(0, 84), (3, 79), (6, 76), (8, 72)],
];

fn main() -> anyhow::Result<()> {
    let dir = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| "engines/Samples".into());
    let bank = dir.join("ArcadeBand.ami");
    let mut p = Project::empty();
    p.title = "구름길 폴짝 · Hopscotch Heights".into();
    p.song_info.composer = "Baram InfoTech LLC".into();
    p.song_info.description = "구름 징검다리와 지하 통로를 달리는 게임 배경음악. 150 BPM, 40마디, 64초. 전체 곡 반복용.\nOriginal platform game music composed with AI assistance. Music and synthesized instruments under CC0 1.0 Universal. https://creativecommons.org/publicdomain/zero/1.0/\nKeep ArcadeBand.ami beside this AMM.".into();
    p.bpm = 150.;
    let beats = HARMONY.len() as f64 * 4.;
    p.tracker_end = Some(beats);
    Bank::open(&bank)?.append(&mut p)?;
    for (name, volume, pan) in [
        ("Sunfin Brass", 89, -0.10),
        ("Pearl FM", 86, 0.25),
        ("Reef Chops", 76, -0.38),
        ("Tide Strings", 69, 0.38),
        ("Rubber Bass", 86, 0.),
        ("Dive Kick", 76, 0.),
        ("Double Clap", 77, -0.15),
        ("Foam Hat", 76, 0.27),
        ("Splash Hat", 75, -0.24),
    ] {
        let patch = p.patches.iter().position(|s| s.name == name).expect(name);
        let i = p.track(name, patch);
        p.tracks[i].volume = volume;
        p.tracks[i].position = Some([pan, 0., 0.]);
    }
    for (b, &(root, keys)) in HARMONY.iter().enumerate() {
        let tunnel = (24..30).contains(&b);
        let sky = (16..24).contains(&b);
        let last = b == 39;
        // 뒷박만 20ms 늦춰 뛰어오르는 느낌을 주고 마디의 길이는 일정하게 둔다.
        let mut hit = |ch: usize, step: u8, len: f64, key: u8, strength: f32| {
            let hop = if step % 4 == 2 { 0.05 } else { 0. };
            p.tracks[ch].notes.push(Note {
                at: b as f64 * 4. + step as f64 / 4. + hop,
                len: len / 4.,
                key,
                strength,
                patch: None,
                pitch_curve: None,
                articulation: None,
            });
        };
        let melody: Phrase = match b {
            0..=3 | 8..=11 | 32..=35 => HOOK[b % 4],
            4..=7 => TURN[b - 4],
            16..=23 => SKY[b - 16],
            24..=31 => TUNNEL[b - 24],
            39 => &[(0, 82), (3, 79), (6, 76), (8, 72), (12, 74), (14, 76)],
            _ => LAND[b % 4],
        };
        let bell = tunnel || matches!(b, 9 | 11 | 17 | 19 | 23 | 33);
        for (i, &(step, key)) in melody.iter().enumerate() {
            let gap = melody.get(i + 1).map_or(16, |n| n.0) - step;
            // 마지막 이끎음은 릴리스까지 마디 안에 담아 첫 음과 이어 준다.
            let length = if last && step == 14 {
                0.95
            } else {
                (gap as f64 * if sky { 0.83 } else { 0.67 }).min(4.)
            };
            hit(
                usize::from(bell),
                step,
                length,
                key,
                if step % 4 == 0 { 0.88 } else { 0.75 },
            );
            if b >= 32 && !last && step % 4 == 0 {
                hit(usize::from(!bell), step, length, key - 12, 0.51);
            }
        }
        if !last && !tunnel {
            // 긴 음 사이로 높은 벨 소리가 응답한다.
            if b % 4 == 3 || b == 22 {
                for (j, k) in [keys[0], keys[1], keys[2], keys[1]].into_iter().enumerate() {
                    hit(1, 12 + j as u8, 0.73, k + 24, 0.54);
                }
            } else if b % 2 == 0 && !sky {
                hit(1, 8, 1.2, keys[2] + 24, 0.53);
                hit(1, 14, 1.1, keys[1] + 24, 0.48);
            }
        }
        if sky || (32..39).contains(&b) || matches!(b, 12 | 13 | 30) {
            for k in keys {
                hit(3, 0, if sky { 12. } else { 6. }, k, 0.59);
            }
        }
        let offbeats: &[u8] = if last {
            &[2, 6]
        } else if tunnel {
            &[6, 14]
        } else if b % 4 == 2 {
            &[2, 5, 10, 14]
        } else {
            &[2, 6, 10, 14]
        };
        for &step in offbeats {
            for k in keys {
                hit(2, step, 1.22, k, if step % 8 == 2 { 0.71 } else { 0.56 });
            }
        }
        let next = HARMONY[(b + 1) % HARMONY.len()].0;
        let approach = if next > root { next - 1 } else { next + 1 };
        hit(4, 0, if sky { 5. } else { 2.7 }, root, 0.93);
        if !tunnel && !sky {
            hit(4, 4, 1.4, root + 12, 0.63);
        }
        hit(4, 8, 2.65, root + 7, 0.81);
        hit(
            4,
            12,
            if last { 1.6 } else { 2.3 },
            if b % 2 == 1 { approach } else { root + 12 },
            0.71,
        );
        if b % 4 == 2 {
            hit(4, 15, 0.75, approach, 0.57);
        }
        hit(5, 0, 1., 36, 0.93);
        if !last && !tunnel {
            hit(5, 8, 1., 36, 0.81);
            if b % 4 == 1 {
                hit(5, 6, 1., 36, 0.52);
            }
        }
        if !tunnel {
            hit(6, 4, 1., 39, 0.80);
        }
        if !last {
            hit(6, 12, 1., 39, 0.83);
        }
        if b % 8 == 7 && !last {
            hit(6, 10, 1., 39, 0.51);
            hit(6, 13, 1., 39, 0.54);
        }
        for s in (0..16).step_by(2) {
            if (last && s >= 8) || (tunnel && s % 4 == 0) {
                continue;
            }
            if (s == 6 && b % 2 == 1) || (s == 14 && b % 4 == 2) {
                hit(8, s, 1., 46, 0.62);
            } else {
                hit(7, s, 1., 42, if s % 4 == 0 { 0.40 } else { 0.60 });
            }
        }
        // 마지막 하이햇은 다음 첫 박 직전에 자연스럽게 사라진다.
        if last {
            hit(7, 15, 1., 42, 0.44);
        }
    }
    for t in &mut p.tracks {
        t.notes.sort_by(|a, b| a.at.total_cmp(&b.at));
    }
    let path = dir.join("HopscotchHeights.amm");
    linked::save(&p, &path, &[bank])?;
    let saved = linked::open_path(&path, |_, _| Ok(None))?;
    anyhow::ensure!(saved.end() == beats && saved.tracks.len() == 9);
    Ok(())
}
