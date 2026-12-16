//! 음원 편집은 다른 악기가 참조하는 PCM을 수정하지 않는다. 변경된 악기만 새
//! 버퍼를 참조하고, 이력은 처음 버퍼를 공유하므로 실행 취소로 원음을 복원할 수 있다.
use crate::{
    app::{Status, Studio},
    project::{Pcm, PcmFormat, PlayMode, Sample, note_name},
};
use amm_runtime::spatial::Easing;
use anyhow::{Context, Result, ensure};
use eframe::egui::{self, DragValue, Ui};
use std::sync::Arc;

#[derive(Clone, Copy)]
enum Operation {
    Attacks(bool),
    Stretch(f64, f64),
    Normalize,
    Reverse,
    Trim,
    Fade(bool, Easing),
    Loop,
    Pitch,
}
enum Change {
    Cuts(Vec<usize>),
    Tempo(f64),
    New(Sample),
    Pcm(Sample),
    Loop(usize, usize),
    Pitch(u8, f64),
}

pub(super) fn loop_points(
    section: &[f32],
    ch: usize,
    rate: usize,
    accelerate: bool,
) -> Result<(usize, usize)> {
    let n = section.len() / ch;
    let win = (rate / 350).clamp(16, 256).min(n / 10);
    let mut best = None;
    let mut min = 0.45;
    let stride = (n / 120).max(1);
    let step = (n / 2400).max(1);
    let error = |a: usize, b: usize| {
        let mut diff = 0.;
        let mut energy = 0.;
        let mut left = 0.;
        for i in (0..win * 2).step_by((win / 24).max(1)) {
            for c in 0..ch.min(2) {
                let x = section[(a + i - win) * ch + c];
                let y = section[(b + i - win) * ch + c];
                diff += (x - y) * (x - y);
                energy += x * x + y * y;
                left += x * x;
            }
        }
        if left < 1e-6 { 1. } else { diff / energy }
    };
    // 그래픽 장치에서 1차 후보를 좁힌 뒤 경합하는 위치와 최종 경계는 CPU 정밀도로 다시 비교한다.
    let scores = if accelerate {
        crate::compute::loops(section, ch, win, stride, step)
    } else {
        None
    };
    let ceiling = scores
        .as_ref()
        .map_or(0.45, |s| s.iter().copied().fold(0.45, f32::min) + 1e-4);
    let cols = (n * 4 / 5 - n * 3 / 5).div_ceil(step);
    for (row, a) in amm_runtime::progress::items((n / 5..n * 2 / 5).step_by(stride)).enumerate() {
        for (col, b) in (n * 3 / 5..n * 4 / 5).step_by(step).enumerate() {
            if scores
                .as_ref()
                .is_some_and(|s| s[row * cols + col] > ceiling)
            {
                continue;
            }
            let d = error(a, b);
            if d < min {
                min = d;
                best = Some((a, b));
            }
        }
    }
    let (a, b) = best.context("안정적으로 이어지는 반복 지점을 찾지 못했습니다.")?;
    let mut end_point = b;
    let radius = step.min(4096);
    for j in b.saturating_sub(radius).max(n / 2)..=(b + radius).min(n - win) {
        let d = error(a, j);
        if d < min {
            min = d;
            end_point = j;
        }
    }
    Ok((a, end_point))
}

pub(super) fn correlations(x: &[f64], max: usize, accelerate: bool) -> Vec<f64> {
    let estimate = if accelerate && max * x.len() >= 200_000 {
        crate::compute::correlation(x, max)
    } else {
        None
    };
    // 음높이를 결정할 수 있는 극대값과 양옆은 원래의 64비트 정밀도로 다시 계산한다.
    let mut corr = vec![0.; max + 1];
    for lag in amm_runtime::progress::items(1..max + 1) {
        if let Some(values) = &estimate
            && values[lag.saturating_sub(1)..=(lag + 1).min(max)]
                .iter()
                .all(|&v| v < 0.6999)
        {
            corr[lag] = values[lag] as f64;
            continue;
        }
        let (mut a, mut b, mut ab) = (0., 0., 0.);
        for (&u, &v) in x.iter().zip(&x[lag..]) {
            a += u * u;
            b += v * v;
            ab += u * v;
        }
        corr[lag] = ab / (a * b).sqrt().max(1e-12);
    }
    corr
}

fn apply(mut s: Sample, start: usize, end: usize, op: Operation) -> Result<Change> {
    ensure!(
        end <= s.frames() && end.saturating_sub(start) >= 4,
        "시작과 종료 사이에 네 프레임 이상 필요합니다."
    );
    let ch = s.channels as usize;
    let n = end - start;
    let section = &s.pcm[start * ch..end * ch];
    if let Operation::Attacks(split) = op {
        let (cuts, bpm) = crate::stretch::attacks(section, ch, s.rate as usize);
        if !split {
            return Ok(Change::Tempo(bpm.context("박자를 추정하기 어렵습니다.")?));
        }
        ensure!(cuts.len() > 2, "추가 타격을 찾지 못했습니다.");
        ensure!(
            cuts.len() <= 49,
            "타격이 48개보다 많습니다. 선택 범위를 줄여 주세요."
        );
        return Ok(Change::Cuts(cuts.into_iter().map(|v| v + start).collect()));
    }
    if let Operation::Stretch(length, key) = op {
        let data = crate::stretch::stretch(section, ch, s.rate as usize, length, key)?;
        s.pcm = Arc::new(Pcm::from_values(data));
        s.format = PcmFormat::F32;
        return Ok(Change::New(s));
    }
    if matches!(op, Operation::Loop) {
        // 앞뒤 1/5은 어택과 릴리스로 남긴다. 스테레오 양쪽의 경계 이전과 이후를
        // 함께 비교해 진폭과 위상이 모두 비슷한 두 구간만 후보로 삼는다.
        ensure!(n >= 512, "반복 지점을 찾기에는 구간이 짧습니다.");
        let (a, end_point) = loop_points(section, ch, s.rate as usize, crate::compute::enabled())?;
        return Ok(Change::Loop(start + a, start + end_point));
    }
    if matches!(op, Operation::Pitch) {
        // 중앙부의 정규화 자기상관에서 최초의 강한 극댓값을 찾는다. 단음용이다.
        let skip = (s.rate as usize / 16000).max(1);
        let rate = s.rate as f64 / skip as f64;
        let count = (n / skip).min(5000);
        let max = ((rate / 35.) as usize).min(count / 3);
        ensure!(max > 8, "기준음을 찾기에는 구간이 짧습니다.");
        let mut x: Vec<_> = (0..count)
            .map(|i| f64::from(section[((n - count * skip) / 2 + i * skip) * ch]))
            .collect();
        let mean = x.iter().sum::<f64>() / count as f64;
        for v in &mut x {
            *v -= mean;
        }
        let corr = correlations(&x, max, crate::compute::enabled());
        let peak = corr[2..].iter().copied().fold(0., f64::max);
        let t = ((rate / 2200.).floor().max(2.) as usize..max)
            .find(|&i| {
                corr[i] > (peak * 0.92).max(0.70) && corr[i] > corr[i - 1] && corr[i] >= corr[i + 1]
            })
            .context("단음의 기준음을 확인하기 어렵습니다.")?;
        let fine = 0.5 * (corr[t - 1] - corr[t + 1]) / (corr[t - 1] - 2. * corr[t] + corr[t + 1]);
        let freq = rate / (t as f64 + fine);
        let key = (69. + 12. * (freq / 440.).log2()).round().clamp(0., 127.) as u8;
        return Ok(Change::Pitch(key, freq));
    }
    let mut values = if matches!(op, Operation::Trim) {
        section.to_vec()
    } else {
        s.pcm.to_vec()
    };
    if !matches!(op, Operation::Trim) {
        let area = &mut values[start * ch..end * ch];
        match op {
            Operation::Normalize => {
                let peak = area.iter().map(|x| x.abs()).fold(0., f32::max);
                ensure!(peak > 1e-8, "무음은 정규화할 수 없습니다.");
                for x in area {
                    *x *= 0.98 / peak;
                }
                s.format = PcmFormat::F32;
            }
            Operation::Reverse => {
                for i in 0..n / 2 {
                    for c in 0..ch {
                        area.swap(i * ch + c, (n - 1 - i) * ch + c);
                    }
                }
            }
            Operation::Fade(intro, curve) => {
                for (i, f) in area.chunks_exact_mut(ch).enumerate() {
                    let v = if i == n - 1 {
                        1.
                    } else {
                        curve.amount(i as f32 / (n - 1) as f32).clamp(0., 1.)
                    };
                    for x in f {
                        *x *= if intro { v } else { 1. - v };
                    }
                }
                s.format = PcmFormat::F32;
            }
            _ => unreachable!(),
        }
    }
    s.pcm = Arc::new(Pcm::from_values(values));
    Ok(Change::Pcm(s))
}

// 조각마다 경계만 저장한다. PCM과 원래 악기의 재생 설정은 그대로 남는다.
fn slice_kit(
    p: &mut crate::project::Project,
    id: usize,
    start: usize,
    end: usize,
    count: usize,
) -> usize {
    let cuts: Vec<_> = (0..=count)
        .map(|i| start + i * (end - start) / count)
        .collect();
    kit(p, id, &cuts)
}
fn kit(p: &mut crate::project::Project, id: usize, cuts: &[usize]) -> usize {
    let count = cuts.len() - 1;
    use crate::project::{Family, Region};
    let source = p.patches[id].sample;
    let name = format!("{} · {}분할", p.patches[id].name, count);
    let root = p.add_sample_patch(&name, source, 60, Family::Drums);
    p.patches[root].keyboard_q_octave = Some(4);
    for i in 0..count {
        let key = 60 + i as u8;
        let child =
            p.add_sample_patch(&format!("{} · {}", name, i + 1), source, key, Family::Drums);
        let (from, to) = (cuts[i], cuts[i + 1]);
        let patch = &mut p.patches[child];
        patch.points = [from, from + (to - from) / 3, from + 2 * (to - from) / 3, to];
        patch.auxiliary = true;
        let mut region = Region::new(child);
        region.keys = [key, key];
        p.patches[root].regions.push(region);
    }
    root
}

pub fn show(app: &mut Studio, ui: &mut Ui, id: usize) {
    ui.collapsing("파형 처리 · 반복과 기준음 분석", |ui| {
        crate::compute::prepare();
        let patch = &app.p.patches[id];
        let sample = &app.p.samples[patch.sample];
        let [a, _, _, b] = patch.points;
        let key = ui
            .id()
            .with(("selection", id, Arc::as_ptr(&sample.pcm) as usize));
        let (mut start, mut end, mut curve, mut beats) = ui
            .data(|d| d.get_temp::<(usize, usize, Easing, u16)>(key))
            .unwrap_or((a, b, Easing::Linear, 4));
        let mut op = None;
        let mut slices = ui
            .data(|d| d.get_temp::<usize>(key.with("slices")))
            .unwrap_or(8);
        let mut create = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("프레임");
            ui.add(DragValue::new(&mut start).range(0..=end.saturating_sub(1)));
            ui.add(DragValue::new(&mut end).range(start + 1..=sample.frames()));
            if ui.button("시작~종료").clicked() {
                (start, end) = (a, b);
            }
            ui.add(DragValue::new(&mut beats).range(1..=512).suffix(" 박"));
            ui.weak(format!(
                "{:.2} BPM",
                60. * beats as f64 * sample.rate as f64 / (end - start).max(1) as f64
            ))
            .on_hover_text("선택한 길이가 입력한 박 수에 해당할 때의 템포");
        });
        ui.add_enabled_ui(app.idle() && !app.layout_edit, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (text, action) in [
                    ("정규화", Operation::Normalize),
                    ("역재생", Operation::Reverse),
                    ("구간만 남기기", Operation::Trim),
                    ("반복점 찾기", Operation::Loop),
                    ("기준음 추정", Operation::Pitch),
                    ("BPM 추정", Operation::Attacks(false)),
                    ("타격점 분할 악기 추가", Operation::Attacks(true)),
                ] {
                    let alters_bounds = matches!(action, Operation::Trim | Operation::Loop);
                    if ui
                        .add_enabled(
                            !alters_bounds || patch.sample_loops.is_none(),
                            egui::Button::new(text),
                        )
                        .on_disabled_hover_text("트래커의 별도 루프 설정이 있는 음원입니다.")
                        .clicked()
                    {
                        op = Some(action);
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button("페이드 인").clicked() {
                    op = Some(Operation::Fade(true, curve));
                }
                if ui.button("페이드 아웃").clicked() {
                    op = Some(Operation::Fade(false, curve));
                }
                crate::command_ui::curve_picker(ui, &mut curve);
            });
            ui.horizontal_wrapped(|ui| {
                let k = key.with("stretch");
                let (mut length, mut semi) = ui
                    .data(|d| d.get_temp::<(f64, f64)>(k))
                    .unwrap_or((100., 0.));
                ui.add(
                    DragValue::new(&mut length)
                        .range(50.0..=200.)
                        .prefix("길이 ")
                        .suffix("%"),
                );
                ui.add(
                    DragValue::new(&mut semi)
                        .range(-12.0..=12.)
                        .speed(0.1)
                        .suffix(" 반음"),
                );
                if ui
                    .button("변환 악기 추가")
                    .on_hover_text(
                        "선택 구간의 길이와 음높이를 조절해 별도의 단일 샘플 악기로 만듭니다.",
                    )
                    .clicked()
                {
                    op = Some(Operation::Stretch(length / 100., semi));
                }
                ui.data_mut(|d| d.insert_temp(k, (length, semi)));
            });
            ui.horizontal_wrapped(|ui| {
                ui.add(DragValue::new(&mut slices).range(2..=48).suffix(" 등분"));
                create = ui
                    .add_enabled(
                        end.saturating_sub(start) >= slices * 4,
                        egui::Button::new("분할 악기 추가"),
                    )
                    .on_hover_text("같은 음원을 나누어 C4부터 반음씩 배치한 새 악기를 만듭니다.")
                    .clicked();
            });
        });
        ui.data_mut(|d| d.insert_temp(key.with("slices"), slices));
        ui.data_mut(|d| d.insert_temp(key, (start, end, curve, beats)));
        if create {
            app.patch = slice_kit(&mut app.p, id, start, end, slices);
            app.history.mark_assets("분할 악기 추가");
            app.dirty = true;
            return;
        }
        let Some(action) = op else { return };
        let sample = app.p.samples[app.p.patches[id].sample].clone();
        app.read_file(
            "파형 처리 중".into(),
            move || apply(sample, start, end, action),
            move |app, result| {
                match result {
                    Err(err) => {
                        app.status = Status::Error(err.to_string());
                        return;
                    }
                    Ok(Change::Tempo(bpm)) => {
                        app.status = Status::Message(format!("추정 템포 · {bpm:.1} BPM"));
                        return;
                    }
                    Ok(Change::Cuts(cuts)) => {
                        app.patch = kit(&mut app.p, id, &cuts);
                    }
                    Ok(Change::New(s)) => {
                        let p = &app.p.patches[id];
                        app.patch =
                            app.p
                                .add_sample(&format!("{} · 변환", p.name), s, p.root, p.family);
                        app.p.patches[app.patch].mode = PlayMode::OneShot;
                    }
                    Ok(Change::Pitch(note, hz)) => {
                        app.status = Status::Message(format!(
                            "추정 기준음 {} · MIDI {note} · {hz:.1} Hz",
                            note_name(note)
                        ));
                        return;
                    }
                    Ok(Change::Loop(x, y)) => {
                        let patch = &mut app.p.patches[id];
                        patch.points = [start, x, y, end];
                        patch.mode = PlayMode::Loop;
                        patch.crossfade =
                            (app.p.samples[patch.sample].rate as usize / 200).min((y - x) / 2);
                    }
                    Ok(Change::Pcm(sample)) => {
                        let old = app.p.patches[id].clone();
                        app.p.replace_sample(id, sample);
                        let patch = &mut app.p.patches[id];
                        if !matches!(action, Operation::Trim) {
                            patch.points = old.points;
                            patch.crossfade = old.crossfade;
                            patch.sample_loops = old.sample_loops;
                        } else if old.points[1] > start
                            && old.points[2] < end
                            && old.points[1] < old.points[2]
                        {
                            patch.points =
                                [0, old.points[1] - start, old.points[2] - start, end - start];
                            patch.crossfade = old.crossfade;
                        } else if old.mode == PlayMode::Loop {
                            patch.mode = PlayMode::Gate;
                        }
                    }
                }
                app.history.mark_assets("파형 처리");
                app.dirty = true;
                app.status = "파형 처리 완료".into();
            },
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sliced_keys_share_one_sample_and_cover_selected_range() {
        let mut p = crate::project::Project::studio();
        let old = p.samples.len();
        let id = slice_kit(&mut p, 0, 110, 2111, 8);
        assert_eq!(p.samples.len(), old);
        let mut end = 110;
        for (i, r) in p.patches[id].regions.iter().enumerate() {
            assert_eq!(r.keys, [60 + i as u8; 2]);
            let part = &p.patches[r.target];
            assert_eq!(part.sample, p.patches[0].sample);
            assert_eq!(part.points[0], end);
            end = part.points[3];
        }
        assert_eq!(end, 2111);
        p.validate().unwrap();
    }
    #[test]
    fn selection_keeps_stereo_pairs_and_shared_pcm() {
        let mut s = Sample::from_i16(44100, (1..=16).collect());
        s.channels = 2;
        let Change::Pcm(r) = apply(s.clone(), 2, 6, Operation::Reverse).unwrap() else {
            panic!()
        };
        assert_eq!(&r.pcm[4..6], &s.pcm[10..12]);
        assert_eq!(&r.pcm[12..], &s.pcm[12..]);
        let Change::Pcm(f) =
            apply(s.clone(), 2, 6, Operation::Fade(false, Easing::EaseIn)).unwrap()
        else {
            panic!()
        };
        assert_eq!(f.pcm[4], s.pcm[4]);
        assert_eq!(f.pcm[10], 0.);
        assert!(s.pcm[10] > 0.);
    }
    #[test]
    fn finds_a4_and_phase_matched_loop_but_rejects_silence() {
        let s = Sample::from_i16(
            44000,
            (0..44000)
                .map(|i| ((i as f32 * std::f32::consts::TAU / 100.).sin() * 16000.) as i16)
                .collect(),
        );
        let Change::Pitch(k, hz) = apply(s.clone(), 0, 44000, Operation::Pitch).unwrap() else {
            panic!()
        };
        assert_eq!(k, 69);
        assert!((hz - 440.).abs() < 1.);
        let Change::Loop(a, b) = apply(s, 0, 44000, Operation::Loop).unwrap() else {
            panic!()
        };
        assert_eq!((b - a) % 100, 0);
        assert!(
            apply(
                Sample::from_i16(44100, vec![0; 1024]),
                0,
                1024,
                Operation::Loop
            )
            .is_err()
        );
    }
}
