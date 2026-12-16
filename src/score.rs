//! MusicXML의 마디 내부 시계(division)를 프로젝트 박 위치로 변환한다.
//! 여러 성부는 backup·forward로 시간을 이동하며 마디를 넘는 음표는 붙임줄로 연결한다.
use crate::project::*;
use anyhow::{Context, Result, ensure};
use roxmltree::Node;
use std::{collections::HashMap, fmt::Write};
fn val<'a>(n: Node<'a, '_>, tag: &str) -> Option<&'a str> {
    n.children().find(|x| x.has_tag_name(tag))?.text()
}
fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
pub fn read(src: &str) -> Result<Project> {
    let doc = roxmltree::Document::parse_with_options(
        src,
        roxmltree::ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        },
    )?;
    let root = doc.root_element();
    ensure!(
        root.has_tag_name("score-partwise"),
        "partwise MusicXML 필요"
    );
    let mut p = Project::empty();
    let piano = p.factory("p0", "Studio Piano", 60, Family::Keys)?;
    if let Some(t) = root
        .descendants()
        .find(|x| x.has_tag_name("work-title"))
        .and_then(|n| n.text())
    {
        p.title = t.into()
    }
    p.song_info.composer = root
        .descendants()
        .filter(|x| x.has_tag_name("creator") && x.attribute("type") == Some("composer"))
        .filter_map(|x| x.text())
        .collect::<Vec<_>>()
        .join(", ");
    for part in root.children().filter(|x| x.has_tag_name("part")) {
        let name = root
            .descendants()
            .find(|x| x.has_tag_name("score-part") && x.attribute("id") == part.attribute("id"))
            .and_then(|x| val(x, "part-name"))
            .unwrap_or("Part");
        let t = p.track(name, piano);
        let mut division = 1.;
        let mut bar = 0.;
        let mut tied: HashMap<(String, u8), usize> = HashMap::new();
        for measure in part.children().filter(|x| x.has_tag_name("measure")) {
            let mut pos = bar;
            let mut end = bar;
            let mut prev = bar;
            for e in measure.children().filter(|x| x.is_element()) {
                let dur = val(e, "duration")
                    .and_then(|s| s.parse::<f64>().ok())
                    .unwrap_or(0.)
                    / division;
                match e.tag_name().name() {
                    "attributes" => {
                        if let Some(d) = val(e, "divisions") {
                            division = d.parse::<f64>()?.max(1.)
                        }
                    }
                    "direction" => {
                        if t == 0
                            && let Some(bpm) = e
                                .descendants()
                                .find_map(|x| x.attribute("tempo"))
                                .and_then(|s| s.parse::<f64>().ok())
                        {
                            p.controls.push(Control {
                                beat: pos,
                                action: Action::Tempo(bpm),
                            });
                            if pos == 0. {
                                p.bpm = bpm
                            }
                        }
                    }
                    "backup" => pos = (pos - dur).max(bar),
                    "forward" => pos += dur,
                    "note" => {
                        let chord = e.children().any(|x| x.has_tag_name("chord"));
                        let at = if chord { prev } else { pos };
                        if let Some(pitch) = e.children().find(|x| x.has_tag_name("pitch")) {
                            let step = match val(pitch, "step") {
                                Some("C") => 0,
                                Some("D") => 2,
                                Some("E") => 4,
                                Some("F") => 5,
                                Some("G") => 7,
                                Some("A") => 9,
                                Some("B") => 11,
                                _ => continue,
                            };
                            let oct: i32 = val(pitch, "octave").context("octave")?.parse()?;
                            let alter = val(pitch, "alter")
                                .and_then(|v| v.parse::<i32>().ok())
                                .unwrap_or(0);
                            let key = ((oct + 1) * 12 + step + alter).clamp(0, 127) as u8;
                            let id = (val(e, "voice").unwrap_or("1").to_string(), key);
                            let stop = e.children().any(|x| {
                                x.has_tag_name("tie") && x.attribute("type") == Some("stop")
                            });
                            let start = e.children().any(|x| {
                                x.has_tag_name("tie") && x.attribute("type") == Some("start")
                            });
                            let notes = &mut p.tracks[t].notes;
                            let idx = if let Some(i) = tied.remove(&id).filter(|_| stop) {
                                notes[i].len += dur;
                                i
                            } else {
                                notes.push(Note {
                                    pitch_curve: None,
                                    articulation: None,
                                    at,
                                    len: dur.max(0.001),
                                    key,
                                    strength: 96. / 127.,
                                    patch: None,
                                });
                                notes.len() - 1
                            };
                            if start {
                                tied.insert(id, idx);
                            }
                        }
                        if !chord {
                            prev = at;
                            pos += dur
                        }
                        end = f64::max(end, at + dur);
                    }
                    _ => (),
                };
                end = f64::max(end, pos);
            }
            bar = end;
        }
    }
    ensure!(!p.tracks.is_empty(), "악보 파트 없음");
    Ok(p)
}
pub fn write(p: &Project) -> String {
    const DIV: i64 = 960;
    const BAR: i64 = 4 * DIV;
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><score-partwise version=\"4.0\"><work><work-title>{}</work-title></work><part-list>",
        esc(&p.title)
    );
    for (i, t) in p.tracks.iter().enumerate() {
        write!(
            out,
            "<score-part id=\"P{i}\"><part-name>{}</part-name></score-part>",
            esc(&t.name)
        )
        .unwrap()
    }
    out.push_str("</part-list>");
    let measures = (p.end() / 4.).ceil().max(1.) as i64;
    for (i, t) in p.tracks.iter().enumerate() {
        write!(out, "<part id=\"P{i}\">").unwrap();
        // 강약·주법·음높이 곡선을 복제하지 않고 참조만 시작 박 순서로 정렬한다.
        let mut sorted: Vec<_> = t.notes.iter().collect();
        sorted.sort_by(|a, b| a.at.total_cmp(&b.at));
        let mut lanes: Vec<Vec<(i64, i64, u8)>> = vec![];
        for n in sorted {
            let a = (n.at * DIV as f64).round() as i64;
            let b = ((n.at + n.len) * DIV as f64).round() as i64;
            let lane = lanes
                .iter()
                .position(|l| l.last().unwrap().1 <= a)
                .unwrap_or(lanes.len());
            if lane == lanes.len() {
                lanes.push(vec![])
            }
            lanes[lane].push((a, b.max(a + 1), n.key));
        }
        // 같은 성부의 음은 서로 겹치지 않는다. 마디가 끝날 때까지 울리는 음만
        // 다음 마디에 남겨 전체 악보를 마디마다 처음부터 다시 순회하지 않는다.
        let mut remaining: Vec<_> = lanes.iter().map(Vec::as_slice).collect();
        for m in 0..measures {
            amm_runtime::progress::report(
                i as u64 * measures as u64 + m as u64,
                p.tracks.len() as u64 * measures as u64,
            );
            write!(out, "<measure number=\"{}\">", m + 1).unwrap();
            if m == 0 {
                write!(out,"<attributes><divisions>{DIV}</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes><direction><direction-type><words>Tempo</words></direction-type><sound tempo=\"{}\"/></direction>",p.bpm).unwrap()
            }
            let mut cursor = m * BAR;
            for (v, lane) in remaining.iter_mut().enumerate() {
                while lane.first().is_some_and(|&(_, end, _)| end <= m * BAR) {
                    *lane = &lane[1..];
                }
                for &(a, b, k) in lane.iter().take_while(|(a, _, _)| *a < (m + 1) * BAR) {
                    let from = a.max(m * BAR);
                    let to = b.min((m + 1) * BAR);
                    let delta = from - cursor;
                    if delta != 0 {
                        let tag = if delta < 0 { "backup" } else { "forward" };
                        write!(out, "<{tag}><duration>{}</duration></{tag}>", delta.abs()).unwrap()
                    }
                    let steps = ["C", "C", "D", "D", "E", "F", "F", "G", "G", "A", "A", "B"];
                    let semi = (k % 12) as usize;
                    let alter = if [1, 3, 6, 8, 10].contains(&semi) {
                        "<alter>1</alter>"
                    } else {
                        ""
                    };
                    write!(out,"<note><pitch><step>{}</step>{alter}<octave>{}</octave></pitch><duration>{}</duration>",steps[semi],k as i16/12-1,to-from).unwrap();
                    if a < from {
                        out.push_str("<tie type=\"stop\"/>")
                    }
                    if b > to {
                        out.push_str("<tie type=\"start\"/>")
                    }
                    write!(out, "<voice>{}</voice></note>", v + 1).unwrap();
                    cursor = to;
                }
            }
            if cursor < (m + 1) * BAR {
                write!(
                    out,
                    "<forward><duration>{}</duration></forward>",
                    (m + 1) * BAR - cursor
                )
                .unwrap()
            }
            out.push_str("</measure>")
        }
        out.push_str("</part>")
    }
    out.push_str("</score-partwise>");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(count: usize) -> Project {
        let mut p = Project::empty();
        let t = p.track("Piano & strings", 0);
        p.tracks[t].notes = (0..count)
            .rev()
            .map(|i| Note {
                at: i as f64 / 2.,
                len: if i % 16 == 0 { 9. } else { 0.5 },
                key: 60 + (i % 12) as u8,
                strength: 0.8,
                patch: None,
                articulation: None,
                pitch_curve: None,
            })
            .collect();
        p
    }

    #[test]
    fn chords_and_ties_survive_multiple_barlines() -> Result<()> {
        let p = fixture(33);
        let q = read(&write(&p))?;
        assert_eq!(q.tracks[0].name, p.tracks[0].name);
        let sorted = |p: &Project| {
            let mut rows: Vec<_> = p.tracks[0]
                .notes
                .iter()
                .map(|n| (n.at, n.len, n.key))
                .collect();
            rows.sort_by(|a, b| a.0.total_cmp(&b.0));
            rows
        };
        assert_eq!(sorted(&p), sorted(&q));
        Ok(())
    }

    #[test]
    #[ignore = "긴 악보 내보내기 성능과 XML 해시 비교"]
    fn musicxml_profile() {
        use sha2::{Digest, Sha256};
        let p = fixture(32000);
        let mut times = [std::time::Duration::ZERO; 3];
        for t in &mut times {
            let started = std::time::Instant::now();
            let xml = write(&p);
            *t = started.elapsed();
            eprintln!("XML {:x}", Sha256::digest(xml.as_bytes()));
        }
        times.sort();
        eprintln!("MusicXML median {:?}", times[1]);
    }
}
