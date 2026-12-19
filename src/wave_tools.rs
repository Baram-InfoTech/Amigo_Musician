//! 음원 편집은 다른 악기가 참조하는 PCM을 수정하지 않는다. 변경된 악기만 새
//! 버퍼를 참조하고, 이력은 처음 버퍼를 공유하므로 실행 취소로 원음을 복원할 수 있다.
use crate::{
    app::{Status, Studio},
    project::{Pcm, PcmFormat, PlayMode, Sample, note_name},
};
use amm_runtime::spatial::Easing;
use anyhow::{Context, Result, ensure};
mod editor;
mod filter;
mod plot;
mod splice;
#[cfg(feature = "ace-lego")]
pub(crate) use editor::preview;
pub(crate) use editor::{Editor, open};
use filter::Filter;
pub(crate) use plot::{paint_marker_labels, paint_peaks};
pub(crate) use splice::Clip;
use std::sync::Arc;

#[derive(Clone, Copy)]
enum Operation {
    Attacks(bool),
    Stretch(f64, f64),
    Resize(f64, f64),
    Filter(Filter, f32),
    Paste,
    Cut,
    Normalize,
    Silence,
    Gain(f32),
    Delete,
    Mono,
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

// 원래 경계를 기준으로 양쪽 256프레임 안에서 가장 가까운 부호 전환을 찾는다.
// 복수 채널도 프레임 단위로 함께 옮기며, 판정은 첫 채널을 기준으로 한다.
pub(crate) fn crossing(s: &Sample, at: usize, lo: usize, hi: usize) -> Option<usize> {
    let channels = usize::from(s.channels);
    let range = at.saturating_sub(256).max(lo).max(1)
        ..=at
            .saturating_add(256)
            .min(hi)
            .min(s.frames().saturating_sub(1));
    range
        .filter(|&i| {
            s.pcm[(i - 1) * channels].is_sign_positive() != s.pcm[i * channels].is_sign_positive()
        })
        .min_by_key(|i| i.abs_diff(at))
}

fn apply(mut s: Sample, start: usize, end: usize, op: Operation) -> Result<Change> {
    ensure!(
        end <= s.frames() && start < end,
        "먼저 파형을 드래그해 구간을 선택하세요."
    );
    let ch = s.channels as usize;
    let n = end - start;
    let section = &s.pcm[start * ch..end * ch];
    if n < 4
        && !matches!(
            op,
            Operation::Gain(_)
                | Operation::Silence
                | Operation::Delete
                | Operation::Cut
                | Operation::Filter(..)
        )
    {
        anyhow::bail!("네 프레임 이상 선택하세요.");
    }
    if matches!(op, Operation::Mono) {
        ensure!(
            ch > 1 && n == s.frames(),
            "모노 변환은 다채널 음원 전체에 적용합니다."
        );
        let mono = section
            .chunks_exact(ch)
            .map(|frame| frame.iter().sum::<f32>() / ch as f32)
            .collect();
        s.pcm = Arc::new(Pcm::from_values(mono));
        s.channels = 1;
        s.format = PcmFormat::F32;
        return Ok(Change::Pcm(s));
    }
    if matches!(op, Operation::Cut | Operation::Delete) {
        // 악기에 빈 음원을 둘 수 없어 전체 잘라내기 후에는 교체 가능한 최소 무음 구간을 둔다.
        if n == s.frames() && matches!(op, Operation::Cut) {
            return Ok(Change::Pcm(splice::splice(
                s,
                start,
                end,
                &vec![0.; 4 * ch],
            )?));
        }
        ensure!(s.frames() - n >= 4, "삭제 후 네 프레임 이상 남아야 합니다.");
        return Ok(Change::Pcm(splice::splice(s, start, end, &[])?));
    }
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
    if let Operation::Stretch(length, key) | Operation::Resize(length, key) = op {
        let data = crate::stretch::stretch(section, ch, s.rate as usize, length, key)?;
        if matches!(op, Operation::Resize(..)) {
            return Ok(Change::Pcm(splice::splice(s, start, end, &data)?));
        }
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
            Operation::Silence => area.fill(0.),
            Operation::Filter(filter, hz) => {
                filter.apply(area, ch, s.rate, hz)?;
                s.format = PcmFormat::F32;
            }
            Operation::Gain(db) => {
                let gain = 10f32.powf(db / 20.);
                for v in area {
                    *v = (*v * gain).clamp(-1., 1.);
                }
                s.format = PcmFormat::F32;
            }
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

// 구간을 잘라낸 뒤에도 살아 있는 경계는 같은 PCM 프레임을 가리켜야 한다.
// 반복이 완전히 사라진 경우에만 키 유지 재생으로 전환한다.
fn replace(
    p: &mut crate::project::Project,
    id: usize,
    sample: Sample,
    op: Operation,
    start: usize,
    end: usize,
) {
    let old = &p.patches[id];
    let splice = matches!(
        op,
        Operation::Cut
            | Operation::Delete
            | Operation::Paste
            | Operation::Resize(..)
            | Operation::Trim
    );
    let insert = if splice && !matches!(op, Operation::Trim) {
        sample.frames() - (p.samples[old.sample].frames() - (end - start))
    } else {
        end - start
    };
    let at = |x, right| splice::remap(x, right, start, end, insert, op);
    let [a, b, c, d] = old.points;
    let points = [at(a, false), at(b, false), at(c, true), at(d, true)];
    let mut loops = old.sample_loops;
    if let Some(settings) = &mut loops
        && let Some([a, b]) = settings.sustain
    {
        let (a, b) = (at(a, false), at(b, true));
        settings.sustain = (a < b).then_some([a, b]);
    }
    let crossfade = old.crossfade;
    p.replace_sample(id, sample);
    let patch = &mut p.patches[id];
    if points[0] < points[3] {
        patch.points = points;
        patch.crossfade = crossfade.min((points[2] - points[1]) / 2);
    }
    if matches!(op, Operation::Trim) {
        patch.points[0] = 0;
        patch.points[3] = end - start;
    }
    if splice && points[1] == points[2] && patch.mode == PlayMode::Loop {
        patch.mode = PlayMode::Gate;
    }
    patch.sample_loops = loops;
}

fn process(app: &mut Studio, view_id: u64, id: usize, start: usize, end: usize, action: Operation) {
    let sample = app.p.samples[app.p.patches[id].sample].clone();
    let old_len = sample.frames();
    let clip = app.wave_clipboard.clone();
    app.read_file(
        "파형 처리 중".into(),
        move || {
            if matches!(action, Operation::Paste) {
                clip.context("먼저 파형을 복사하세요.")?
                    .paste(sample, start, end)
                    .map(Change::Pcm)
            } else {
                apply(sample, start, end, action)
            }
        },
        move |app, result| {
            let label = match result {
                Err(err) => {
                    app.status = Status::Error(err.to_string());
                    return;
                }
                Ok(Change::Tempo(bpm)) => {
                    app.status = Status::Message(format!("추정 템포 · {bpm:.1} BPM"));
                    return;
                }
                Ok(Change::Pitch(note, hz)) => {
                    if let Some(editor) = app.wave_editor_mut(view_id) {
                        editor.pitch = Some(note);
                    }
                    app.status = Status::Message(format!(
                        "추정 기준음 {} · MIDI {note} · {hz:.1} Hz",
                        note_name(note)
                    ));
                    return;
                }
                Ok(Change::Cuts(cuts)) => {
                    app.patch = kit(&mut app.p, id, &cuts);
                    "타격점 분할 악기 추가"
                }
                Ok(Change::New(s)) => {
                    let p = &app.p.patches[id];
                    app.patch =
                        app.p
                            .add_sample(&format!("{} · 변환", p.name), s, p.root, p.family);
                    app.p.patches[app.patch].mode = PlayMode::OneShot;
                    "변환 악기 추가"
                }
                Ok(Change::Loop(x, y)) => {
                    let patch = &mut app.p.patches[id];
                    patch.points = [start, x, y, end];
                    patch.mode = PlayMode::Loop;
                    patch.crossfade =
                        (app.p.samples[patch.sample].rate as usize / 200).min((y - x) / 2);
                    "반복점 찾기"
                }
                Ok(Change::Pcm(sample)) => {
                    let frames = sample.frames();
                    replace(&mut app.p, id, sample, action, start, end);
                    if let Some(editor) = app.wave_editor_mut(view_id) {
                        let selection = match action {
                            Operation::Trim => 0..frames,
                            Operation::Cut if end - start == old_len => 0..frames,
                            Operation::Cut | Operation::Delete => start..start,
                            Operation::Paste | Operation::Resize(..) => {
                                start..frames - (old_len - end)
                            }
                            _ => start..end,
                        };
                        editor.after_edit(frames, selection);
                    }

                    match action {
                        Operation::Cut => "파형 잘라내기",
                        Operation::Paste => "파형 붙여넣기",
                        Operation::Resize(..) => "구간 길이·음높이 변경",
                        Operation::Filter(f, _) => f.label(),
                        Operation::Trim => "구간만 남기기",
                        Operation::Delete => "선택 구간 삭제",
                        Operation::Silence => "선택 구간 무음",
                        Operation::Mono => "모노 변환",
                        Operation::Gain(_) => "구간 음량 변경",
                        Operation::Normalize => "정규화",
                        Operation::Reverse => "역재생",
                        Operation::Fade(true, _) => "페이드 인",
                        Operation::Fade(false, _) => "페이드 아웃",
                        _ => unreachable!(),
                    }
                }
            };
            app.history.mark_assets(label);
            app.dirty = true;
            app.status = Status::Message(format!("{label} 완료"));
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edited(s: &Sample, start: usize, end: usize, op: Operation) -> Sample {
        let Change::Pcm(out) = apply(s.clone(), start, end, op).unwrap() else {
            panic!("PCM 편집 결과가 필요합니다.")
        };
        out
    }

    #[test]
    fn cut_and_insert_restore_pcm_and_paste_can_replace_another_instrument() {
        let source = Sample::from_i16(44100, (0..16).collect());
        let clip = Clip::new(&source, 2..6);
        let cut = edited(&source, 2, 6, Operation::Cut);
        let restored = clip.paste(cut, 2, 2).unwrap();
        assert_eq!(&restored.pcm[..], &source.pcm[..]);
        let target = Sample::from_i16(44100, (50..60).collect());
        let out = clip.paste(target.clone(), 1, 8).unwrap();
        assert_eq!(&out.pcm[..1], &target.pcm[..1]);
        assert_eq!(&out.pcm[1..5], &source.pcm[2..6]);
        assert_eq!(&out.pcm[5..], &target.pcm[8..]);
        let empty = edited(&source, 0, 16, Operation::Cut);
        assert_eq!(&empty.pcm[..], &[0.; 4]);
        assert_eq!(&clip.paste(empty, 0, 4).unwrap().pcm[..], &source.pcm[2..6]);
    }

    #[test]
    fn clipboard_converts_rate_and_channels_without_changing_pitch_or_duration() {
        let wave = |i: usize| (std::f32::consts::TAU * i as f32 / 64.).sin();
        let source = Sample::from_i16(
            22050,
            (0..512).map(|i| (wave(i * 2) * 16000.) as i16).collect(),
        );
        let mut target = Sample::from_i16(44100, vec![0; 16]);
        target.channels = 2;
        let out = Clip::new(&source, 0..512).paste(target, 4, 4).unwrap();
        assert_eq!(out.frames(), 1032);
        for i in 32..992 {
            let j = 2 * (i + 4);
            assert_eq!(out.pcm[j], out.pcm[j + 1]);
            assert!((out.pcm[j] - wave(i) * 16000. / 32768.).abs() < 0.001);
        }
        let mut pair = Sample::from_i16(22050, [1000, -1000].repeat(4));
        pair.channels = 2;
        let mono = Clip::new(&pair, 0..4).paste(source, 0, 4).unwrap();
        assert_eq!(&mono.pcm[..4], &[0.; 4]);
    }

    #[test]
    fn resize_updates_loop_and_sustain_and_only_replaces_selected_samples() {
        let mut project = crate::project::Project::studio();
        let p = &mut project.patches[0];
        p.points = [0, 1100, 3200, 4100];
        p.sample_loops = Some(amm_runtime::tracker::SampleLoops {
            sustain: Some([1300, 1800]),
            ..Default::default()
        });
        let s = project.samples[p.sample].clone();
        for (factor, size) in [(0.5, 1000), (1.5, 3000)] {
            let op = Operation::Resize(factor, 0.);
            let out = edited(&s, 1000, 3000, op);
            assert_eq!(&out.pcm[..1000], &s.pcm[..1000]);
            assert_eq!(&out.pcm[1000 + size..], &s.pcm[3000..]);
            let mut p = project.clone();
            replace(&mut p, 0, out, op, 1000, 3000);
            p.validate().unwrap();
            assert_eq!(
                p.patches[0].points,
                [0, 1000 + size / 20, 1200 + size, 2100 + size]
            );
            assert_eq!(
                p.patches[0].sample_loops.unwrap().sustain,
                Some([1000 + size * 3 / 20, 1000 + size * 2 / 5])
            );
        }
    }

    #[test]
    fn gain_and_static_filters_leave_the_surrounding_audio_intact() {
        let mut s = Sample::from_i16(44100, vec![10, 20, 100, -100, 300, -500, 80, 90]);
        s.channels = 2;
        for (op, m) in [
            (Operation::Gain(-6.), 10f32.powf(-0.3)),
            (Operation::Gain(6.), 10f32.powf(0.3)),
            (Operation::Filter(Filter::Invert, 0.), -1.),
        ] {
            let out = edited(&s, 1, 3, op);
            assert_eq!(&out.pcm[..2], &s.pcm[..2]);
            assert_eq!(&out.pcm[6..], &s.pcm[6..]);
            for i in 2..6 {
                assert!((out.pcm[i] - s.pcm[i] * m).abs() < 1e-6);
            }
        }
        let centered = edited(&s, 1, 3, Operation::Filter(Filter::Dc, 0.));
        for i in 2..4 {
            assert_eq!(centered.pcm[i], -centered.pcm[i + 2]);
        }
    }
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

    #[test]
    fn crossing_respects_selection_and_exclusive_end() {
        let s = Sample::from_i16(44100, vec![-1, -2, 1, 2, -2, -3, 1, 1]);
        assert_eq!(crossing(&s, 0, 0, 8), Some(2));
        assert_eq!(crossing(&s, 8, 0, 8), Some(6));
        assert_eq!(crossing(&s, 3, 3, 3), None);
    }

    #[test]
    fn delete_is_frame_aligned_and_mono_is_explicit() {
        let mut s = Sample::from_i16(44100, (0..20).collect());
        s.channels = 2;
        let Change::Pcm(cut) = apply(s.clone(), 2, 5, Operation::Delete).unwrap() else {
            panic!()
        };
        assert_eq!(cut.frames(), 7);
        assert_eq!(&cut.pcm[..4], &s.pcm[..4]);
        assert_eq!(&cut.pcm[4..], &s.pcm[10..]);
        assert!(apply(s.clone(), 0, 10, Operation::Delete).is_err());
        assert!(apply(s.clone(), 1, 10, Operation::Mono).is_err());
        let Change::Pcm(mono) = apply(s.clone(), 0, 10, Operation::Mono).unwrap() else {
            panic!()
        };
        assert_eq!(mono.channels, 1);
        for (i, &v) in mono.pcm.iter().enumerate() {
            assert_eq!(v, (s.pcm[2 * i] + s.pcm[2 * i + 1]) / 2.);
        }
    }

    #[test]
    fn edits_detach_only_the_target_and_undo_redo_restore_loop_and_audio() {
        let mut p = crate::project::Project::studio();
        let id = slice_kit(&mut p, 0, 1000, 5000, 4);
        let target = p.patches[id].regions[0].target;
        p.patches[target].mode = PlayMode::Loop;
        p.patches[target].points = [1000, 1200, 1700, 2000];
        p.patches[target].crossfade = 150;
        let before = p.samples[p.patches[0].sample].clone();
        let mut history = crate::edit_history::History::new(&p);
        let Change::Pcm(next) = apply(before.clone(), 1300, 1600, Operation::Delete).unwrap()
        else {
            panic!()
        };
        replace(&mut p, target, next, Operation::Delete, 1300, 1600);
        history.mark_assets("구간 삭제");
        history.finish(&p);
        let verify = |p: &crate::project::Project| {
            p.validate().unwrap();
            assert_eq!(p.patches[target].points, [1000, 1200, 1400, 1700]);
            assert_eq!(p.patches[target].crossfade, 100);
            assert!(Arc::ptr_eq(
                &before.pcm,
                &p.samples[p.patches[0].sample].pcm
            ));
            assert_eq!(
                p.samples[p.patches[target].sample].frames(),
                before.frames() - 300
            );
        };
        verify(&p);
        let original = history.restore(history.target(false).unwrap()).unwrap();
        assert_eq!(original.patches[target].points, [1000, 1200, 1700, 2000]);
        assert_eq!(original.patches[target].sample, original.patches[0].sample);
        verify(&history.restore(history.target(true).unwrap()).unwrap());
    }
}
