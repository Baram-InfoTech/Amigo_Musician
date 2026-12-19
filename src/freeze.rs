//! 원본을 음소거한 채 보존하고, 보통의 스테레오 음원과 트랙으로 결과를 만든다.
use crate::{
    app::{Status, Studio},
    project::{Action, Family, Note, PlayMode, Project, Sample},
};
use eframe::egui::Ui;
fn attach(p: &mut Project, source: usize, s: Sample, end: f64) -> usize {
    let name = format!("{} · 고정", p.tracks[source].name);
    let patch = p.add_sample(&name, s, 60, Family::Keys);
    let a = &mut p.patches[patch];
    a.mode = PlayMode::OneShot;
    a.attack = 0.;
    a.fade_on_release = Some(false);
    let dest = p.track(&name, patch);
    p.tracks[dest].notes.push(Note {
        at: 0.,
        len: end,
        key: 60,
        strength: 1.,
        pitch_curve: None,
        articulation: None,
        patch: None,
    });
    p.tracks[source].mute = true;
    p.tracks[dest].solo = p.tracks[source].solo;
    p.tracks[source].solo = false;
    // 스템에 포함되지 않은 그룹과 센드만 복원한다.
    let setup = &mut p.song_info.console;
    if let Some(mut route) = setup.tracks.get(source).cloned() {
        route.inserts.clear();
        route.curves.clear();
        route.sidechain = None;
        setup.tracks.resize(dest, Default::default());
        setup.tracks.push(route);
    }
    if setup.tracks.len() <= source {
        setup.tracks.resize(source + 1, Default::default());
    }
    setup.tracks[source].frozen_to = Some(dest);
    dest
}
fn thaw(p: &mut Project, source: usize, dest: usize) {
    p.song_info.console.tracks[source].frozen_to = None;
    p.tracks[source].mute = false;
    p.tracks[source].solo = p.tracks[dest].solo;
    p.tracks[dest].solo = false;
    p.tracks[dest].mute = true;
}
pub fn show(app: &mut Studio, ui: &mut Ui) {
    ui.collapsing(crate::i18n::tr("채널 고정 렌더링"), |ui| {
        controls(app, ui)
    });
}

fn controls(app: &mut Studio, ui: &mut Ui) {
    let track = app.track;
    let c = &app.p.song_info.console;
    if let Some((source, dest)) = c.tracks.iter().enumerate().find_map(|(i, r)| {
        let dest = r.frozen_to?;
        (i == track || dest == track).then_some((i, dest))
    }) {
        ui.weak(format!(
            "원본 채널 {:02} → 고정 채널 {:02}",
            source + 1,
            dest + 1
        ));
        if ui
            .add_enabled(
                app.idle(),
                eframe::egui::Button::new(crate::i18n::tr("고정 해제 · 원본으로 전환")),
            )
            .on_hover_text(crate::i18n::tr("고정한 소리는 음소거된 트랙에 남습니다."))
            .clicked()
        {
            thaw(&mut app.p, source, dest);
            activate(app, source);
            app.history.mark("고정 해제", None);
            app.status = "채널 고정 해제 · 원본으로 전환".into();
        }
        return;
    }
    crate::plugin::show(app, ui);
    if app.p.tracks[track].notes.is_empty() {
        ui.weak(crate::i18n::tr("음표가 있는 채널을 선택하세요."));
        return;
    }
    if app
        .p
        .control_events()
        .any(|(_, a)| matches!(a, Action::Jump { .. }))
        || app
            .p
            .song_info
            .console
            .tracks
            .iter()
            .enumerate()
            .any(|(i, r)| r.sidechain == Some(track) || i == track && r.sidechain.is_some())
    {
        ui.weak(crate::i18n::paragraph(
            ui,
            "점프나 해당 채널의 사이드체인 연결이 있는 곡은 고정할 수 없습니다.",
        ));
        return;
    }
    ui.weak(crate::i18n::paragraph(
        ui,
        "원본을 음소거하고 스테레오 트랙을 추가합니다. 고정을 해제하면 원본으로 돌아갑니다.",
    ));
    let session = app.audio.plugin.as_ref().filter(|s| s.track == track);
    let mut plugin = None;
    let mut plain = false;
    ui.add_enabled_ui(app.idle(), |ui| {
        ui.horizontal_wrapped(|ui| {
            plain = ui
                .button(crate::i18n::tr("이 채널 고정"))
                .on_hover_text(crate::i18n::tr("CLAP을 제외한 원래 채널을 고정합니다."))
                .clicked();
            if let Some(s) = session
                && ui.button(crate::i18n::tr("CLAP 설정으로 고정")).clicked()
            {
                plugin = Some((s.rate, s.renderer()));
            }
        })
    });
    if !plain && plugin.is_none() {
        return;
    }
    let p = app.p.clone();
    let end = p.end();
    let stop = p.playback_end();
    app.read_file(
        "채널 고정 중".into(),
        move || {
            if let Some((rate, render)) = plugin {
                let clock = amm_runtime::SongTime::new(&p, rate);
                let sample = render(p)?;
                let seconds = sample.frames() as f64 / sample.rate as f64;
                // 마지막 템포로 잔향을 박 길이에 반영한다. 프레임 반올림은 잔향으로 세지 않는다.
                let extra = seconds - clock.seconds(stop);
                let duration = if extra > 0.5 / rate as f64 {
                    stop + extra / (clock.seconds(stop + 1.) - clock.seconds(stop))
                } else {
                    end
                };
                Ok((sample, duration))
            } else {
                crate::audio_export::sample_range(p, track, [0., stop]).map(|s| (s, end))
            }
        },
        move |app, result| match result {
            Ok((s, end)) => {
                if app.audio.plugin.as_ref().is_some_and(|s| s.track == track) {
                    app.audio.detach_plugin();
                }
                let dest = attach(&mut app.p, track, s, end);
                activate(app, dest);
                app.history.mark_assets("채널 고정");
                app.status = "채널 고정 완료".into();
            }
            Err(e) => app.status = Status::Error(e.to_string()),
        },
    );
}
fn activate(app: &mut Studio, track: usize) {
    app.select_track(track);
    app.patch = app.p.tracks[track].patch;
    app.audio.sync_channels(&app.p);
    app.audio.sync_effects(&app.p);
    app.dirty = true;
}
#[test]
fn frozen_track_reopens_without_plugins() {
    let mut p = Project::studio();
    let note = Note {
        at: 0.,
        len: 1.,
        key: 60,
        strength: 1.,
        patch: None,
        pitch_curve: None,
        articulation: None,
    };
    p.tracks[0].notes.push(note);
    let render = |p: Project, t| crate::audio_export::sample_range(p, t, [0., 2.]).unwrap();
    let s = render(p.clone(), 0);
    let dest = attach(&mut p, 0, s.clone(), 2.);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.amm");
    p.save(&path).unwrap();
    let q = Project::open(&path).unwrap();
    assert!(q.tracks[0].mute);
    assert_eq!(q.song_info.console.tracks[0].frozen_to, Some(dest));
    let mut copy = q.clone();
    copy.remove_track(dest);
    assert!(!copy.tracks[0].mute);
    assert!(copy.validate().is_ok());
    let mut original = q.clone();
    thaw(&mut original, 0, dest);
    assert!(original.tracks[dest].mute && !original.tracks[0].mute);
    let out = render(q, dest);
    let diff = out
        .pcm
        .iter()
        .zip(s.pcm.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0., f32::max);
    assert!(
        s.pcm.iter().any(|v| v.abs() > 0.01) && diff < 0.001,
        "max {diff}"
    );
}
