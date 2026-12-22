//! AMM 런타임과 트래커 디코더를 플레이어의 공통 재생 동작에 연결한다.
//! 탐색할 때는 표시 시간과 엔진의 재생 단위가 서로 다르므로 곡별 변환을 거친다.

use super::{Lane, Overview, openmpt::Module};
use amm_runtime::{Player, project::SongInfo, spatial::Layout};
use anyhow::{Result, ensure};
use std::path::Path;

pub(super) enum Playback {
    Sequence(Box<Player>),
    Tracker(Tracker),
}
pub(super) struct Tracker {
    module: Module,
    rate: u32,
    layout: Layout,
    end: f64,
    playing: bool,
    ended: bool,
    gain: f32,
    limiter: amm_runtime::limiter::PeakLimiter,
    row_cursor: (i32, i32),
    row_start: f64,
}

// 데스크톱과 Android의 곡 정보 창에 쓰는 항목만 복사한다. 라이브 장면·믹서 그래프·
// 구절까지 복제하면 다음 곡을 미리 읽을 때 메모리와 Android 전송량이 함께 늘어난다.
fn display_info(info: &SongInfo) -> SongInfo {
    SongInfo {
        composer: info.composer.clone(),
        description: info.description.clone(),
        lyrics: info.lyrics.clone(),
        cover_png: info.cover_png.clone(),
        initial_controls: info.initial_controls.clone(),
        ..Default::default()
    }
}

impl Playback {
    #[cfg(not(target_os = "android"))]
    pub fn open(path: &Path, rate: u32, layout: Layout) -> Result<(Self, Overview)> {
        Self::open_list_entry(path, rate, layout, true)
    }
    #[cfg(not(target_os = "android"))]
    pub fn open_list_entry(
        path: &Path,
        rate: u32,
        layout: Layout,
        interactive: bool,
    ) -> Result<(Self, Overview)> {
        use std::io::{BufRead, BufReader};
        if amm_runtime::project::is_project_path(path) {
            let mut file = BufReader::new(std::fs::File::open(path)?);
            if !file.fill_buf()?.starts_with(b"MThd") {
                return Ok(Self::sequence(
                    Player::from_project(
                        if interactive {
                            crate::reconnect::open(path)?
                        } else {
                            amm_runtime::linked::open_path(path, |_, _| Ok(None))?
                        },
                        rate,
                        layout,
                    )?,
                    path,
                    false,
                ));
            }
        }
        Self::decode(&std::fs::read(path)?, path, rate, layout)
    }

    pub(crate) fn sequence(p: Player, path: &Path, midi: bool) -> (Self, Overview) {
        let proj = p.project();
        let mut overview = Overview {
            info: display_info(&proj.song_info),
            lyrics: p.lyrics().clone(),
            title: if midi && (p.title().trim().is_empty() || p.title() == "새 세션") {
                path.file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            } else {
                p.title().to_owned()
            },
            midi,
            end: p.end(),
            span: 8.,
            lanes: proj
                .tracks
                .iter()
                .map(|t| Lane {
                    name: t.name.clone(),
                    color: super::overview::instrument_color(
                        &proj.patches[t.patch].name,
                        Some(proj.patches[t.patch].family),
                        t.patch,
                    ),
                    latest_end: Vec::with_capacity(t.notes.len()),
                    patch: proj.patches[t.patch].name.clone(),
                    notes: t
                        .notes
                        .iter()
                        .map(|n| (n.at, n.at + n.len, n.key))
                        .collect(),
                })
                .collect(),
            ..Default::default()
        };
        for lane in &mut overview.lanes {
            lane.index_notes();
        }
        if overview.title.trim().is_empty() {
            overview.title = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
        }
        (Self::Sequence(Box::new(p)), overview)
    }

    pub fn decode(
        bytes: &[u8],
        path: &Path,
        rate: u32,
        layout: Layout,
    ) -> Result<(Self, Overview)> {
        let named_project = amm_runtime::project::is_project_path(path);
        let midi = bytes.starts_with(b"MThd");
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("mid") || ext.eq_ignore_ascii_case("midi"))
        {
            ensure!(midi, "표준 MIDI 파일 헤더를 찾을 수 없습니다");
        }
        if midi
            || named_project
            || (bytes.starts_with(b"PK\x03\x04")
                && zip::ZipArchive::new(std::io::Cursor::new(bytes)).is_ok_and(|z| {
                    z.index_for_name("song.json").is_some()
                        || z.index_for_name("performance.json").is_some()
                }))
        {
            let p = Player::decode_for_output(bytes, rate, layout)?;
            return Ok(Self::sequence(p, path, midi));
        }
        let module = Module::open(bytes)?;
        let end = module.duration();
        ensure!(end > 0., "재생 가능한 모듈 길이를 찾을 수 없습니다");
        let mut title = module.metadata(c"title");
        if title.trim().is_empty() {
            title = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
        }
        let overview = Overview {
            title,
            info: SongInfo {
                composer: module.metadata(c"artist"),
                description: module.metadata(c"message_raw"),
                ..Default::default()
            },
            end,
            format: Some(module.metadata(c"type").to_uppercase()),
            lanes: (0..module.channels())
                .map(|i| {
                    let name = module.channel_name(i);
                    Lane {
                        name: if name.trim().is_empty() {
                            format!("채널 {:02}", i + 1)
                        } else {
                            name.clone()
                        },
                        color: super::overview::instrument_color(&name, None, i as usize),
                        patch: String::new(),
                        latest_end: Vec::new(),
                        notes: Vec::new(),
                    }
                })
                .collect(),
            ..Default::default()
        };
        Ok((
            Self::Tracker(Tracker {
                module,
                rate,
                layout,
                end,
                playing: false,
                ended: false,
                gain: 1.,
                limiter: amm_runtime::limiter::PeakLimiter::new(rate),
                row_cursor: (0, 0),
                row_start: 0.,
            }),
            overview,
        ))
    }

    pub fn seconds(&self) -> (f64, f64) {
        match self {
            Self::Sequence(p) => (p.elapsed_seconds(), p.duration_seconds()),
            Self::Tracker(t) => (self.position(), t.end),
        }
    }
    pub fn score_seconds(&self, position: f64) -> f64 {
        match self {
            Self::Sequence(p) => p.score_seconds(position),
            Self::Tracker(_) => position,
        }
    }

    // Rows are local to the current pattern. A small cache straddles order boundaries.
    pub fn timeline_position(&self, view: &mut Overview) -> f64 {
        let Self::Tracker(t) = self else {
            return self.position();
        };
        let m = &t.module;
        let (pattern, row) = m.cursor();
        let order = m.order();
        let block = row.div_euclid(16) * 16;
        let span = (8. * m.rows_per_beat()).clamp(8., 128.);
        if view.window != Some((order, block)) || (view.span - span).abs() > 0.5 {
            view.window = Some((order, block));
            view.span = span;
            let pad = (span / 2.).ceil() as i32 + 1;
            for lane in &mut view.lanes {
                lane.notes.clear();
            }
            let mut order_index = order;
            let mut first = 0;
            while first > block - pad && order_index > 0 {
                order_index -= 1;
                first -= m.rows(m.pattern(order_index)).max(0);
            }
            while order_index < m.orders() && first <= block + 16 + pad {
                let pat = if order_index == order {
                    pattern
                } else {
                    m.pattern(order_index)
                };
                let rows = m.rows(pat).max(0);
                for r in (block - pad - first).max(0)..(block + 16 + pad - first).min(rows) {
                    for (ch, lane) in view.lanes.iter_mut().enumerate() {
                        if let Some(key) = m.note(pat, r, ch as i32) {
                            let at = f64::from(first + r);
                            lane.notes.push((at, at + 1., key));
                            if lane.patch.is_empty()
                                && let Some((id, name)) = m.instrument(pat, r, ch as i32)
                            {
                                lane.color = super::overview::instrument_color(&name, None, id);
                                lane.patch = if name.is_empty() {
                                    format!("악기 {id}")
                                } else {
                                    name
                                };
                            }
                        }
                    }
                }
                first += rows;
                order_index += 1;
            }
            for lane in &mut view.lanes {
                lane.index_notes();
            }
        }
        let frac = ((self.position() - t.row_start) / m.row_seconds()).clamp(0., 0.999);
        f64::from(row) + frac
    }
    pub fn output_layout(&self) -> Layout {
        match self {
            Self::Sequence(p) => p.output_layout(),
            Self::Tracker(t) => t.layout,
        }
    }
    pub fn output_rate(&self) -> u32 {
        match self {
            Self::Sequence(p) => p.output_rate(),
            Self::Tracker(t) => t.rate,
        }
    }
    pub fn configure_output(&mut self, rate: u32, layout: Layout) -> Result<()> {
        match self {
            Self::Sequence(p) => p.configure_output(rate, layout)?,
            Self::Tracker(t) => {
                if t.rate != rate {
                    t.rate = rate;
                    t.limiter = amm_runtime::limiter::PeakLimiter::new(rate);
                }
                t.layout = layout;
            }
        }
        Ok(())
    }
    pub fn set_output_layout(&mut self, layout: Layout) {
        match self {
            Self::Sequence(p) => p.set_output_layout(layout),
            Self::Tracker(t) => t.layout = layout,
        }
    }
    pub fn position(&self) -> f64 {
        match self {
            Self::Sequence(p) => p.position(),
            Self::Tracker(t) if t.ended && t.end.is_finite() => t.end,
            Self::Tracker(t) => t.module.position().min(t.end),
        }
    }
    pub fn playing(&self) -> bool {
        match self {
            Self::Sequence(p) => p.playing(),
            Self::Tracker(t) => t.playing,
        }
    }
    pub fn play(&mut self) {
        match self {
            Self::Sequence(p) => p.play(),
            Self::Tracker(t) => {
                if t.ended {
                    t.module.seek(0.);
                    t.reset_row();
                    t.ended = false;
                }
                t.playing = true;
            }
        }
    }
    pub fn pause(&mut self) {
        match self {
            Self::Sequence(p) => p.pause(),
            Self::Tracker(t) => t.playing = false,
        }
    }
    #[cfg(test)]
    pub fn stop(&mut self) {
        match self {
            Self::Sequence(p) => p.stop(),
            Self::Tracker(t) => {
                t.module.seek(0.);
                t.reset_row();
                t.playing = false;
                t.ended = false;
            }
        }
    }
    pub fn seek(&mut self, pos: f64) {
        match self {
            Self::Sequence(p) => p.seek(pos),
            Self::Tracker(t) => {
                if pos.is_finite() {
                    t.ended = pos >= t.end;
                    if t.ended {
                        t.playing = false;
                    }
                    t.module.seek(pos.clamp(0., t.end));
                    t.reset_row();
                }
            }
        }
    }
    pub fn volume(&mut self, percent: u8) {
        match self {
            Self::Sequence(p) => p.volume(percent),
            Self::Tracker(t) => {
                t.gain = f32::from(percent.min(amm_runtime::project::MAX_VOLUME)) / 100.
            }
        }
    }
    pub fn render(&mut self, out: &mut [f32], repeat: bool) {
        let restart_on_end = repeat && self.playing();
        match self {
            Self::Sequence(p) => p.render_for_playlist(out),
            Self::Tracker(t) => t.render(out),
        }
        if restart_on_end && !self.playing() {
            self.play();
        }
    }
}
impl Tracker {
    fn reset_row(&mut self) {
        self.row_cursor = (self.module.order(), self.module.cursor().1);
        self.row_start = self.module.position();
    }
    fn render(&mut self, out: &mut [f32]) {
        out.fill(0.);
        if !self.playing {
            return;
        }
        let channels = self.layout.channels();
        let native_channels = channels.min(4);
        let mut pcm = [0.; 4 * 1024];
        for chunk in out.chunks_mut(channels * 1024) {
            let frames = chunk.len() / channels;
            if frames == 0 {
                break;
            }
            let read = self.module.render(
                self.rate,
                native_channels,
                &mut pcm[..native_channels * frames],
            );
            if self.row_cursor != (self.module.order(), self.module.cursor().1) {
                self.reset_row();
            }
            for (frame, src) in chunk
                .chunks_exact_mut(channels)
                .zip(pcm[..native_channels * read].chunks_exact(native_channels))
            {
                if channels == native_channels {
                    frame.copy_from_slice(src);
                } else {
                    // Place OpenMPT's rear stereo pair in the WAVE back-left/right slots.
                    frame[..2].copy_from_slice(&src[..2]);
                    frame[4..6].copy_from_slice(&src[2..4]);
                }
                for sample in &mut *frame {
                    *sample *= self.gain;
                }
                self.limiter.process(frame);
            }
            if read < frames {
                self.playing = false;
                self.ended = true;
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_info_keeps_visible_fields_without_copying_scenes() {
        let mut info = SongInfo {
            composer: "작곡가".into(),
            description: "설명".into(),
            lyrics: "[00:00]가사".into(),
            cover_png: "cover".into(),
            initial_controls: vec![amm_runtime::project::Action::Tempo(90.)],
            ..Default::default()
        };
        info.scenes
            .push(amm_runtime::stage::Scene::new("Intro".into()));
        let shown = display_info(&info);
        assert!(
            !serde_json::to_value(&shown)
                .unwrap()
                .as_object()
                .unwrap()
                .contains_key("scenes")
        );
        info.scenes.clear();
        assert_eq!(shown, info);
    }

    #[test]
    fn midi_uses_gm_instruments_and_the_beat_timeline() {
        let midi = include_bytes!("../../examples/gm-sequence.mid");
        for name in ["song.mid", "song.MIDI", "song"] {
            let (mut song, mut view) =
                Playback::decode(midi, Path::new(name), 8000, Layout::Stereo).unwrap();
            assert!(view.midi && view.format.is_none());
            assert_eq!(view.title, "song");
            assert_eq!(view.end, 16.);
            assert_eq!(view.lanes.len(), 2);
            assert_eq!(view.lanes[0].notes[0], (0., 0.75, 60));
            assert_eq!(view.lanes[1].notes[0].2, 36);
            let Playback::Sequence(p) = &song else {
                panic!("MIDI sequencer expected");
            };
            let project = p.project();
            let patch_name = |lane: usize, note: usize| {
                &project.patches[project.tracks[lane].notes[note].patch.unwrap()].name
            };
            assert_eq!(patch_name(0, 0), "GM p0");
            assert_eq!(patch_name(0, 4), "GM p48");
            assert_eq!(patch_name(1, 0), "GM d36");
            assert_eq!(patch_name(1, 1), "GM d38");
            let mut audio = vec![0.; 2 * 8000 * 2];
            song.play();
            song.render(&mut audio, false);
            assert!(audio.iter().any(|x| x.abs() > 0.01));
            assert!((song.timeline_position(&mut view) - 3.).abs() < 0.002);
            song.pause();
            song.render(&mut audio, false);
            assert!(audio.iter().all(|x| *x == 0.));
            song.seek(15.);
            song.play();
            song.render(&mut audio, false);
            assert_eq!(song.position(), 16.);
            assert!(!song.playing());
            song.play();
            assert_eq!(song.position(), 0.);
            song.stop();
        }
    }

    #[test]
    fn midi_type_zero_and_invalid_headers() {
        let mut midi =
            b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk\0\0\0\x0c\0\x90\x3c\x7f\x60\x80\x3c\0\0\xff\x2f\0"
                .to_vec();
        let (_, view) =
            Playback::decode(&midi, Path::new("type0.mid"), 48000, Layout::Stereo).unwrap();
        assert_eq!(view.end, 1.);
        assert_eq!(view.lanes[0].notes, [(0., 1., 60)]);
        midi[9] = 2;
        assert!(Playback::decode(&midi, Path::new("type2.mid"), 48000, Layout::Stereo).is_err());
        for bad in [b"MThd".as_slice(), b"broken"] {
            assert!(Playback::decode(bad, Path::new("bad.mid"), 48000, Layout::Stereo).is_err());
        }
    }

    // Four-channel ProTracker song with a single looping square-wave sample.
    fn protracker() -> Vec<u8> {
        let mut data = vec![0; 1084 + 1024 + 32];
        data[42..44].copy_from_slice(&16u16.to_be_bytes());
        data[45] = 64;
        data[48..50].copy_from_slice(&16u16.to_be_bytes());
        data[950] = 1;
        data[1080..1084].copy_from_slice(b"M.K.");
        data[1084..1088].copy_from_slice(&[0x01, 0xac, 0x10, 0]);
        data[2108..2124].fill(96);
        data[2124..].fill(160);
        data
    }

    #[test]
    fn repeat_restarts_only_on_natural_end_for_each_decoder() {
        let tracker = protracker();
        for (name, data) in [
            ("demo.mod", tracker.as_slice()),
            (
                "demo.mid",
                include_bytes!("../../examples/gm-sequence.mid").as_slice(),
            ),
            (
                "demo.amm",
                include_bytes!("../../examples/first-light.amm").as_slice(),
            ),
        ] {
            let (mut player, view) =
                Playback::decode(data, Path::new(name), 8000, Layout::Stereo).unwrap();
            let mut buffer = [0.; 1024];
            for repeat in [true, false] {
                player.play();
                player.seek(view.end - 0.25);
                for _ in 0..160 {
                    player.render(&mut buffer, repeat);
                    if !player.playing() || player.position() < 0.5 {
                        break;
                    }
                }
                assert_eq!(player.playing(), repeat, "{name}");
                if repeat {
                    assert!(player.position() < 0.5, "{name} did not wrap");
                    player.pause();
                    let at = player.position();
                    player.render(&mut buffer, true);
                    assert_eq!(player.position(), at);
                    assert!(!player.playing());
                }
            }
            player.stop();
            player.render(&mut buffer, true);
            assert!(!player.playing());
        }
    }

    #[test]
    fn module_transport_and_pattern_follow_the_decoder() {
        let (mut p, mut view) = Playback::decode(
            &protracker(),
            Path::new("mod.square"),
            8000,
            Layout::Surround71,
        )
        .unwrap();
        assert_eq!(view.format.as_deref(), Some("MOD"));
        assert_eq!(view.title, "mod.square");
        assert_eq!(view.lanes.len(), 4);
        assert_eq!(p.timeline_position(&mut view), 0.);
        assert_eq!(view.lanes[0].notes.len(), 1);
        let mut out = [1.; 2048];
        p.play();
        p.render(&mut out, false);
        let (frames, tail) = out.as_chunks::<8>();
        assert!(tail.is_empty());
        assert!(frames.iter().any(|f| f[0].abs() + f[1].abs() > 0.01));
        assert!(frames.iter().all(|f| f[2..].iter().all(|&s| s == 0.)));
        p.pause();
        let at = p.position();
        p.render(&mut out, false);
        assert_eq!(p.position(), at);
        assert!(out.iter().all(|&v| v == 0.));
        p.seek(2.);
        assert!((p.position() - 2.).abs() < 0.2);
        assert!(p.timeline_position(&mut view) > 0.);
        p.volume(0);
        p.play();
        p.render(&mut out, false);
        assert!(out.iter().all(|&v| v == 0.));
        p.set_output_layout(Layout::Mono);
        for _ in 0..64 {
            p.render(&mut out, false);
        }
        assert!(!p.playing());
        assert_eq!(p.position(), view.end);
        p.play();
        assert!(p.position() < 0.2);
        p.stop();
        assert!(!p.playing());
        assert_eq!(p.position(), 0.);
    }

    #[test]
    fn s3m_surround_uses_the_rear_speakers() {
        // One order, one unsigned looping PCM sample and one C-4 note with S91.
        let mut bytes = vec![0u8; 352];
        bytes[28..30].copy_from_slice(&[0x1a, 0x10]);
        bytes[32..44].copy_from_slice(&[1, 0, 1, 0, 1, 0, 0, 0, 0x14, 0x32, 2, 0]);
        bytes[44..48].copy_from_slice(b"SCRM");
        bytes[48..52].copy_from_slice(&[64, 6, 125, 0xc0]);
        bytes[65..96].fill(0xff);
        bytes[97..101].copy_from_slice(&[7, 0, 13, 0]); // sample and pattern paragraphs
        let sample = &mut bytes[112..192];
        sample[0] = 1;
        sample[14] = 20; // PCM starts at 320
        sample[16] = 32;
        sample[24] = 32;
        sample[28] = 64;
        sample[31] = 1;
        sample[32..36].copy_from_slice(&8363u32.to_le_bytes());
        sample[76..80].copy_from_slice(b"SCRS");
        bytes[208..215].copy_from_slice(&[69, 0, 0xa0, 0x40, 1, 19, 0x91]);
        bytes[320..336].fill(32);
        bytes[336..].fill(224);
        for layout in [Layout::Quad, Layout::Surround51, Layout::Surround71] {
            let (mut p, _) =
                Playback::decode(&bytes, Path::new("rear.s3m"), 48000, layout).unwrap();
            let mut pcm = [0.; 8192];
            p.play();
            p.render(&mut pcm, false);
            let rear = if layout == Layout::Quad { 2 } else { 4 };
            assert!(
                pcm.chunks_exact(layout.channels())
                    .any(|f| f[rear].abs() > 0.01 && f[rear + 1].abs() > 0.01),
                "{layout:?}"
            );
        }
    }

    #[test]
    fn changing_rate_and_layout_matches_a_fresh_decoder() -> Result<()> {
        // 공유 테스트는 데스크톱과 android/native에서 각각 실행된다.
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        let path = manifest.join(if manifest.ends_with("android/native") {
            "../../examples/first-light.amm"
        } else {
            "examples/first-light.amm"
        });
        let (mut switched, _) = Playback::open_list_entry(&path, 48000, Layout::Stereo, false)?;
        switched.play();
        switched.render(&mut [0.; 2048], false);
        switched.pause();
        switched.configure_output(44100, Layout::Surround51)?;
        let (mut fresh, _) = Playback::open_list_entry(&path, 44100, Layout::Surround51, false)?;
        let render = |p: &mut Playback| {
            p.volume(77);
            p.seek(1.);
            p.play();
            let mut pcm = vec![0.; 6 * 4410];
            p.render(&mut pcm, false);
            pcm
        };
        let result = render(&mut switched);
        assert!(result.iter().any(|v| v.abs() > 0.00001));
        assert_eq!(result, render(&mut fresh));
        assert_eq!(switched.position(), fresh.position());
        Ok(())
    }

    #[test]
    fn opens_existing_projects_and_rejects_invalid_modules() {
        let bytes = include_bytes!("../../examples/first-light.amm");
        for name in ["song.amm", "song.AMM", "unnamed"] {
            let (p, view) =
                Playback::decode(bytes, Path::new(name), 48000, Layout::Stereo).unwrap();
            assert!(matches!(p, Playback::Sequence(_)));
            assert!(view.format.is_none());
        }
        assert!(
            Playback::decode(b"not a song", Path::new("bad.xm"), 48000, Layout::Stereo).is_err()
        );
    }

    #[test]
    #[ignore = "set AMIGO_TEST_MODULES to a path list of playable tracker files"]
    fn render_module_corpus() {
        let paths = std::env::var_os("AMIGO_TEST_MODULES").expect("AMIGO_TEST_MODULES");
        for path in std::env::split_paths(&paths) {
            let (mut p, mut view) =
                Playback::decode(&std::fs::read(&path).unwrap(), &path, 48000, Layout::Stereo)
                    .unwrap_or_else(|e| panic!("{}: {e:#}", path.display()));
            let format = view.format.as_deref().unwrap();
            eprintln!(
                "{}: {format}, {} channels, {:.2}s",
                path.display(),
                view.lanes.len(),
                view.end
            );
            p.play();
            let mut buffer = [0.; 2048];
            let mut audible = false;
            let mut notes = false;
            for _ in 0..500 {
                p.render(&mut buffer, false);
                p.timeline_position(&mut view);
                audible |= buffer.iter().any(|s| s.abs() > 0.0001);
                notes |= view.lanes.iter().any(|lane| !lane.notes.is_empty());
                assert!(buffer.iter().all(|s| s.is_finite()));
                if audible && notes {
                    break;
                }
            }
            assert!(audible && notes, "{}", path.display());
        }
    }
}
