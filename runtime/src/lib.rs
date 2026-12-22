//! 뮤지션·플레이어·게임 엔진이 함께 사용하는 장치 독립 AMM 재생기.
#[path = "../../src/archive.rs"]
pub mod archive;
#[path = "../../src/bank.rs"]
pub mod bank;
pub mod checkpoint;
pub mod ensemble;
mod ffi;
pub mod fx;
pub mod limiter;
pub mod linked;
pub mod lookahead;
pub mod lyrics;
pub mod metronome;
pub mod midi;
pub mod mixer;
pub mod monitor;
pub mod pcm;
pub mod performance;
pub mod pitch;
pub mod progress;
mod resample;
mod song_time;
pub use song_time::SongTime;
pub mod spatial;
pub mod stage;
pub mod synth;
pub mod tone;
pub mod tracker;
use spatial::Layout;
#[path = "../../src/project.rs"]
pub mod project;
#[path = "../../src/transport.rs"]
pub mod transport;
use anyhow::{Result, ensure};
use mixer::{Mixer, Sound};
use project::Project;
use std::{
    io::Cursor,
    sync::mpsc::{self, Receiver, Sender},
};
use transport::{NoteIndex, Transport};

pub struct Player {
    stage: stage::Stage,
    checkpoints: Option<checkpoint::Session>,
    cache_config: Option<(checkpoint::Cache, bool)>,
    volume_percent: u8,
    monitored: bool,
    project: Project,
    lyrics: std::sync::Arc<lyrics::Lyrics>,
    initial_controls_json: std::sync::OnceLock<String>,
    transport: Transport,
    clock: std::sync::Arc<SongTime>,
    elapsed: f64,
    tail_frames: usize,
    duration: f64,
    mixer: Mixer,
    rate: u32,
    layout: Layout,
    notes: NoteIndex,
    paused: bool,
    ended: bool,
    end: f64,
    tx: Sender<Sound>,
    rx: Receiver<Sound>,
}

impl Player {
    pub fn decode(data: &[u8], rate: u32) -> Result<Self> {
        Self::decode_for_output(data, rate, Layout::Stereo)
    }
    pub fn decode_for_output(data: &[u8], rate: u32, layout: Layout) -> Result<Self> {
        if data.starts_with(b"MThd") {
            ensure!((8000..=384000).contains(&rate), "지원하지 않는 출력 주파수");
            let sequence = midi::read(data, false)?;
            Self::from_sequence(sequence.project, sequence.end, rate, layout)
        } else {
            Self::read_amm(Cursor::new(data), rate, layout)
        }
    }

    pub fn read_amm(
        reader: impl std::io::Read + std::io::Seek,
        rate: u32,
        layout: Layout,
    ) -> Result<Self> {
        ensure!((8000..=384000).contains(&rate), "지원하지 않는 출력 주파수");
        let project = linked::Library::default().read(reader)?;
        Self::from_project(project, rate, layout)
    }

    pub fn from_project(project: Project, rate: u32, layout: Layout) -> Result<Self> {
        ensure!((8000..=384000).contains(&rate), "지원하지 않는 출력 주파수");
        let end = project.playback_end();
        Self::from_sequence(project, end, rate, layout)
    }

    /// 같은 곡 길이와 제어 순서를 유지하고, 한 트랙의 마스터 처리 전 신호를 추출한다.
    pub fn from_stem(project: Project, track: usize, rate: u32) -> Result<Self> {
        Self::stem_with_layout(project, track, rate, Layout::Stereo)
    }
    pub fn stem_with_layout(
        mut project: Project,
        track: usize,
        rate: u32,
        layout: Layout,
    ) -> Result<Self> {
        ensure!(
            (8000..=384000).contains(&rate) && track < project.tracks.len(),
            "잘못된 스템 설정"
        );
        let end = project.playback_end();
        project.mute_all_channels = false;
        project.song_info.master_effects = Default::default();
        let console = &mut project.song_info.console;
        console.master_curves.clear();
        console.return_curves = Default::default();
        console.master.clear();
        console.groups.clear();
        console.aux.clear();
        console.extra = Default::default();
        console.impulse = None;
        for route in &mut console.tracks {
            route.group = None;
            route.send = 0.;
            route.sends = [0.; 3];
            route.sidechain = None;
        }
        for (i, channel) in project.tracks.iter_mut().enumerate() {
            channel.mute = false;
            channel.solo = false;
            if i != track {
                channel.notes.clear();
                channel.effects = Default::default();
            }
        }
        let mut player = Self::from_sequence(project, end, rate, layout)?;
        player.mixer.pre_master = true;
        Ok(player)
    }

    fn from_sequence(mut project: Project, end: f64, rate: u32, layout: Layout) -> Result<Self> {
        project.validate()?;
        for track in &mut project.tracks {
            track.notes.sort_by(|a, b| a.at.total_cmp(&b.at));
        }
        let mut notes = NoteIndex::new(&project);
        // 스템은 다른 트랙이 끝날 때까지 같은 시간축을 유지한다.
        if notes.boundaries.last().is_none_or(|&last| last < end) {
            notes.boundaries.push(end);
        }
        let mut mixer = Mixer::with_output(rate, layout);
        mixer.configure(layout, project.tracks.iter().map(|t| t.position).collect());
        mixer.set_effects_for_layout(&project, layout);
        mixer.apply([Sound::ChannelLevels(project.channel_levels())]);
        let (tx, rx) = mpsc::channel();
        let clock = song_time::SongTime::new(&project, rate);
        let duration = clock.remaining(0., end);
        let mut transport = Transport::default();
        transport.prepare_spatial(&project);
        Ok(Self {
            stage: Default::default(),
            checkpoints: None,
            cache_config: None,
            volume_percent: 100,
            monitored: false,
            lyrics: std::sync::Arc::new(lyrics::Lyrics::parse(&project.song_info.lyrics)),
            initial_controls_json: Default::default(),
            clock: std::sync::Arc::new(clock),
            duration,
            elapsed: 0.,
            tail_frames: 0,
            project,
            transport,
            mixer,
            rate,
            layout,
            notes,
            paused: true,
            ended: false,
            end,
            tx,
            rx,
        })
    }
    pub fn set_voice_policy(&mut self, policy: mixer::VoicePolicy) {
        self.checkpoints = None;
        self.mixer.set_voice_policy(policy);
    }
    pub fn voice_stats(&self) -> mixer::VoiceStats {
        self.mixer.voice_stats()
    }
    pub fn set_render_mode(&mut self, mode: mixer::RenderMode) {
        self.checkpoints = None;
        self.mixer.render_mode = mode;
    }
    pub fn output_layout(&self) -> Layout {
        self.layout
    }
    /// 샘플레이트가 바뀌면 이전 프레임 수로 계산한 이펙트와 탐색 캐시를 버린다.
    /// 호출자는 선행 렌더링 위치 대신 실제로 들리던 박으로 다시 탐색한다.
    pub fn configure_output(&mut self, rate: u32, layout: Layout) -> Result<()> {
        ensure!((8000..=384000).contains(&rate), "지원하지 않는 출력 주파수");
        if self.rate == rate {
            self.set_output_layout(layout);
            return Ok(());
        }
        self.stop();
        self.checkpoints = None;
        self.rate = rate;
        self.layout = layout;
        self.clock = std::sync::Arc::new(SongTime::new(&self.project, rate));
        self.duration = self.clock.remaining(0., self.end);
        self.mixer.reconfigure(&self.project, rate, layout);
        self.mixer.initial_volume(self.volume_percent);
        Ok(())
    }
    pub fn set_output_layout(&mut self, layout: Layout) {
        if self.layout == layout {
            return;
        }
        self.checkpoints = None;
        self.layout = layout;
        self.mixer.set_effects_for_layout(&self.project, layout);
        self.mixer.configure(
            layout,
            self.project.tracks.iter().map(|t| t.position).collect(),
        );
    }
    pub fn project(&self) -> &Project {
        &self.project
    }
    pub fn set_position(&mut self, track: usize, position: Option<[f32; 3]>) {
        if position.is_some_and(|p| p.iter().any(|v| !(-1.0..=1.0).contains(v))) {
            return;
        }
        if let Some(t) = self.project.tracks.get_mut(track) {
            self.checkpoints = None;
            t.position = position;
            self.mixer.set_position(track, position);
        }
    }
    pub fn has_position_automation(&self, track: usize) -> bool {
        self.transport.spatial.has_track(track)
    }
    pub fn channel_position_at(&self, track: usize, beat: f64) -> Option<[f32; 3]> {
        self.position_override(track)
            .or_else(|| self.transport.spatial.at(&self.project, track, beat))
    }
    pub fn position_override(&self, track: usize) -> Option<[f32; 3]> {
        self.mixer.position_override(track)
    }
    pub fn set_position_override(&mut self, track: usize, position: Option<[f32; 3]>) {
        if self.has_position_automation(track)
            && position.is_none_or(|xyz| xyz.iter().all(|v| (-1. ..=1.).contains(v)))
        {
            self.transport.update_spatial(&self.project, &self.tx);
            self.mixer.apply(self.rx.try_iter());
            self.checkpoints = None;
            self.mixer.set_position_override(track, position);
        }
    }
    pub fn title(&self) -> &str {
        &self.project.title
    }
    pub fn position(&self) -> f64 {
        if self.stage.active {
            self.transport.beat
        } else {
            self.transport.beat.min(self.end)
        }
    }
    pub fn end(&self) -> f64 {
        self.end
    }
    pub fn elapsed_seconds(&self) -> f64 {
        self.elapsed.min(self.duration)
    }
    /// 반복이나 점프 후에도 같은 악보 위치의 LRC 가사를 다시 찾는다.
    pub fn score_seconds(&self, beat: f64) -> f64 {
        self.clock.seconds(beat)
    }
    /// 위치를 복원하는 중에도 UI에서 템포 변화를 반영한 시각을 계산한다.
    pub fn score_clock(&self) -> std::sync::Arc<SongTime> {
        self.clock.clone()
    }
    pub fn lyrics(&self) -> &std::sync::Arc<lyrics::Lyrics> {
        &self.lyrics
    }
    pub fn lyrics_at(&self, score_seconds: f64) -> Option<lyrics::LyricFrame<'_>> {
        self.lyrics
            .frame(score_seconds, self.score_seconds(self.end))
    }
    pub fn output_rate(&self) -> u32 {
        self.rate
    }
    pub fn duration_seconds(&self) -> f64 {
        self.duration
    }
    pub fn playing(&self) -> bool {
        !self.paused && !self.ended
    }
    pub fn play(&mut self) {
        if self.ended {
            self.stop();
        }
        if !self.transport.playing && !self.mixer.has_voices() {
            self.transport.set_output_rate(self.rate);
            self.transport.start_with_end(
                &self.project,
                false,
                Default::default(),
                self.end,
                &self.tx,
            );
        }
        self.paused = false;
    }
    pub fn pause(&mut self) {
        self.warm_cache(false);
        self.paused = true;
    }
    pub fn stop(&mut self) {
        self.warm_cache(false);
        self.reset_stage();
        self.transport.stop(&mut self.project, &self.tx);
        self.mixer.apply(self.rx.try_iter());
        self.transport.beat = 0.;
        self.elapsed = 0.;
        self.tail_frames = 0;
        self.duration = self.clock.remaining(0., self.end);
        self.paused = true;
        self.ended = false;
    }
    pub fn seek(&mut self, beat: f64) {
        self.seek_interruptible(beat, || false);
    }

    /// 새 탐색 요청이 도착하면 이전 구간의 오디오 복원을 블록 경계에서 멈춘다.
    pub fn seek_interruptible(&mut self, beat: f64, cancelled: impl Fn() -> bool) -> bool {
        if !beat.is_finite() {
            return false;
        }
        let resume = self.playing();
        self.stop();
        let beat = beat.clamp(0., self.end);
        // 진행 중인 트래커와 음높이 곡선은 앞서 읽은 샘플 위치와 엔벌로프를 함께 복원한다.
        if beat > 0. && beat < self.end && self.notes.needs_replay(beat) {
            if cancelled() {
                return false;
            }
            self.prepare_cache();
            let mut cache = self.checkpoints.take();
            let complete = self.replay_to(beat, &cancelled, cache.as_mut());
            self.checkpoints = cache;
            if !complete {
                self.stop();
                return false;
            }
            self.paused = !resume;
            return true;
        }
        self.transport.beat = beat;
        self.elapsed = self.clock.seconds(self.transport.beat);
        self.duration = self.elapsed + self.clock.remaining(self.transport.beat, self.end);
        self.transport.update_spatial(&self.project, &self.tx);
        self.mixer.apply(self.rx.try_iter());
        if resume {
            self.play();
        }
        true
    }
    fn replay_to(
        &mut self,
        beat: f64,
        cancelled: &impl Fn() -> bool,
        cache: Option<&mut checkpoint::Session>,
    ) -> bool {
        self.play();
        let target = (self.clock.seconds(beat) * f64::from(self.rate)).round() as u64;
        let mut frame = 0;
        let mut cache = cache;
        if let Some(session) = cache.as_deref_mut() {
            frame = session.restore(self, target, cancelled);
            if frame != 0 {
                self.rx.try_iter().for_each(drop);
            }
        }
        let start = frame;
        while frame < target && self.transport.playing {
            if cancelled() {
                return false;
            }
            progress::report(frame - start, target - start);
            let natural = self.next_block(65536);
            let frames = natural.min((target - frame).min(65536) as usize);
            self.advance_block(frames);
            self.mixer.apply(self.rx.try_iter());
            self.mixer.skip_frames(frames);
            let old = frame;
            frame += frames as u64;
            // 목표 위치에서 임의로 잘린 블록은 다른 탐색의 출발점으로 사용하지 않는다.
            if let Some(session) = &cache
                && frames == natural
                && old / session.period != frame / session.period
            {
                session.save(self, frame);
            }
        }
        true
    }
    pub fn volume(&mut self, percent: u8) {
        let percent = percent.min(project::MAX_VOLUME);
        if percent != self.volume_percent {
            self.checkpoints = None;
            self.volume_percent = percent;
        }
        // 재생 전 지정한 출력 레벨은 첫 프레임부터 반영하고, 연주 중에는 기존 램프를 유지한다.
        if self.paused && self.elapsed == 0. && !self.mixer.has_voices() {
            self.mixer.initial_volume(percent);
        } else {
            self.mixer.apply([Sound::MasterVolume(percent)]);
        }
    }
    // 노트·제어·루프 경계 가까이에서는 한 프레임씩 진행해 같은 샘플 위치에 이벤트를 적용한다.
    fn next_block(&self, available: usize) -> usize {
        if !self.transport.playing {
            return available;
        }
        // 긴 렌더 호출에서도 움직이는 채널의 게인을 5ms 이하 간격으로 갱신한다.
        let available = if self.transport.spatial.is_empty() && self.transport.motion.is_empty() {
            available
        } else {
            available.min(self.rate as usize / 200)
        };
        let beat = self.transport.beat;
        let next = self.notes.boundaries.partition_point(|&t| t < beat);
        self.notes.boundaries.get(next).map_or(available, |&t| {
            let distance = (t - beat) * 60. * f64::from(self.rate) / self.transport.tempo();
            (distance as usize).saturating_sub(1).clamp(1, available)
        })
    }
    fn advance_block(&mut self, frames: usize) {
        self.elapsed += frames as f64 / self.rate as f64;
        if self.stage.active {
            self.transport.beat += frames as f64 * self.stage_bpm() / (60. * self.rate as f64);
            return;
        }
        self.transport.advance_indexed(
            &self.project,
            &self.notes,
            frames as f64 / self.rate as f64,
            &self.tx,
        );
    }
    /// 편집기에서만 채널 미터를 연결한다.
    pub fn monitor(&mut self, meters: fx::Meters) {
        self.monitored = meters.enabled();
        self.checkpoints = None;
        let rack = fx::Rack::monitored(&self.project, self.rate, self.layout, meters);
        self.mixer.apply([Sound::Effects(Box::new(rack))]);
    }
    /// 편집기가 이미 연 오디오 장치의 믹서에 곡의 재생 상태를 넘긴다.
    pub fn attach_to_mixer(&mut self, mixer: &mut Mixer) {
        self.play();
        self.mixer.apply(self.rx.try_iter());
        mixer.take_song_state(&mut self.mixer);
        mixer.apply([Sound::AlignMetronome(self.transport.beat, Vec::new())]);
    }
    /// 실시간 입력과 녹음된 노트가 같은 장치 믹서와 메인 볼륨을 거친다.
    pub fn render_editor(
        &mut self,
        mixer: &mut Mixer,
        frames: usize,
        mut emit: impl FnMut(usize, &[f32]),
    ) -> bool {
        self.warm_cache(true);
        let mut at = 0;
        while at < frames {
            let count = self.stage_block(frames - at);
            self.advance_block(count);
            mixer.apply(self.rx.try_iter());
            mixer.render_output(count, |i, samples| emit(at + i, samples));
            at += count;
        }
        self.transport.playing
    }
    /// 선택한 스피커 순서대로 프레임을 쓴다. 일시정지하면 곡의 시간과 엔벌로프도 멈춘다.
    pub fn render(&mut self, output: &mut [f32]) {
        self.render_with_tail_limit(output, None);
    }
    /// 재생 목록에서는 악보가 끝난 뒤 최대 2초의 잔음을 남긴다.
    pub fn render_for_playlist(&mut self, output: &mut [f32]) {
        self.render_with_tail_limit(output, Some(self.rate as usize * 2));
    }
    fn render_with_tail_limit(&mut self, mut output: &mut [f32], tail_limit: Option<usize>) {
        if !self.playing() {
            output.fill(0.);
            return;
        }
        self.warm_cache(true);
        let channels = self.layout.channels();
        #[cfg(not(target_family = "wasm"))]
        let timing = (self.mixer.adaptive() && output.len() / channels >= 64)
            .then(|| (std::time::Instant::now(), output.len() / channels));
        while output.len() >= channels {
            let frames = self.stage_block(output.len() / channels);
            let tail_limit = tail_limit.filter(|_| !self.transport.playing);
            let frames = tail_limit.map_or(frames, |limit| frames.min(limit - self.tail_frames));
            let (block, rest) = output.split_at_mut(frames * channels);
            output = rest;
            self.advance_block(frames);
            self.mixer.apply(self.rx.try_iter());
            self.mixer.render_output(frames, |i, frame| {
                block[channels * i..channels * (i + 1)].copy_from_slice(frame)
            });
            let tail_finished = tail_limit.is_some_and(|limit| {
                self.fade_playlist_tail(block, channels, limit);
                self.tail_frames += frames;
                self.tail_frames == limit
            });
            if tail_finished || (!self.transport.playing && !self.mixer.has_voices()) {
                self.warm_cache(false);
                self.ended = true;
                self.elapsed = self.duration;
                break;
            }
        }
        #[cfg(not(target_family = "wasm"))]
        if let Some((start, frames)) = timing {
            self.mixer.observe_render(start.elapsed(), frames);
        }
        // 믹서가 쓴 프레임은 이미 채워졌다. 곡이 끝난 뒤의 공간과 불완전한 마지막 프레임만 비운다.
        output.fill(0.);
    }
    fn fade_playlist_tail(&self, block: &mut [f32], channels: usize, limit: usize) {
        // 콜백 크기와 관계없이 마지막 250ms를 서서히 줄여 0에서 끝낸다.
        let fade_frames = self.rate as usize / 4;
        let fade_offset = (limit - fade_frames).saturating_sub(self.tail_frames);
        for (i, frame) in block
            .chunks_exact_mut(channels)
            .enumerate()
            .skip(fade_offset)
        {
            let gain = (limit - self.tail_frames - i - 1) as f32 / fade_frames as f32;
            for value in frame {
                *value *= gain;
            }
        }
    }
}

#[cfg(test)]
mod playback_tests {
    use super::*;
    const SONG: &[u8] = include_bytes!("../../examples/first-light.amm");

    #[test]
    fn mix_curve_changes_a_sounding_note_and_old_commands_stay_discrete() -> Result<()> {
        use project::{Action, Control, Family, MixParameter, Note, PlayMode};
        use spatial::Easing;
        let mut p = Project::empty();
        p.bpm = 120.;
        let patch = p.add("tone", 8000, vec![3000; 128], 60, Family::Keys);
        p.patches[patch].mode = PlayMode::Loop;
        p.patches[patch].points = [0, 0, 128, 128];
        p.track("lead", patch);
        p.tracks[0].notes.push(Note {
            pitch_curve: None,
            articulation: None,
            at: 0.,
            len: 4.,
            key: 60,
            strength: 1.,
            patch: None,
        });
        let discrete: Action =
            serde_json::from_str(r#"{"Mix":{"tracks":[0],"parameter":"Volume","percent":0}}"#)?;
        assert!(matches!(
            discrete,
            Action::Mix {
                easing: Easing::Jump,
                ..
            }
        ));
        let play = |action| -> Result<Vec<f32>> {
            let mut song = p.clone();
            song.controls.push(Control { beat: 2., action });
            let mut player = Player::from_project(song, 8000, Layout::Mono)?;
            let mut samples = vec![0.; 12000];
            player.play();
            player.render(&mut samples);
            Ok(samples)
        };
        let stepped = play(discrete)?;
        let eased = play(Action::Mix {
            tracks: vec![0],
            parameter: MixParameter::Volume,
            percent: 0.,
            easing: Easing::EaseIn,
        })?;
        assert!(stepped[4000].abs() > 0.01);
        assert!((0.70..0.80).contains(&(eased[4000] / stepped[4000])));
        assert!(eased[9200].abs() < 1e-6 && stepped[9200].abs() < 1e-6);
        Ok(())
    }

    #[test]
    fn playlist_finishes_and_fades_a_long_release_after_the_score_ends() -> Result<()> {
        use project::{Family, Note, PlayMode};
        const RATE: u32 = 8000;
        const BLOCK: usize = 257;
        let mut project = Project::empty();
        project.bpm = 120.;
        let patch = project.add("sustained sample", RATE, vec![8000; 128], 60, Family::Keys);
        project.patches[patch].mode = PlayMode::Loop;
        project.patches[patch].points = [0, 0, 128, 128];
        project.patches[patch].fade_on_release = Some(true);
        project.patches[patch].release = 10.;
        project.track("track", patch);
        project.tracks[0].notes.push(Note {
            pitch_curve: None,
            articulation: None,
            at: 0.,
            len: 4.,
            key: 60,
            strength: 1.,
            patch: None,
        });

        let mut playlist = Player::from_project(project.clone(), RATE, Layout::Stereo)?;
        let mut reference = Player::from_project(project, RATE, Layout::Stereo)?;
        playlist.play();
        reference.play();
        let score_frames = (playlist.duration_seconds() * f64::from(RATE)).round() as usize;
        let deadline = score_frames + 2 * RATE as usize;
        let mut pcm = Vec::new();
        let mut natural = Vec::new();
        while playlist.playing() && pcm.len() / 2 <= deadline + BLOCK {
            let mut block = [0.; BLOCK * 2];
            playlist.render_for_playlist(&mut block);
            pcm.extend(block);
            reference.render(&mut block);
            natural.extend(block);
        }
        assert!(!playlist.playing());
        assert!(reference.playing());
        // The musical passage and the part of the release before the final fade match.
        let fade_start = score_frames + 17 * RATE as usize / 10;
        assert_eq!(pcm[..fade_start * 2], natural[..fade_start * 2]);
        let near_end = (deadline - RATE as usize / 10) * 2;
        assert!(pcm[near_end].abs() < natural[near_end].abs() * 0.5);
        let last = pcm.iter().rposition(|&sample| sample != 0.).unwrap() / 2;
        assert!(
            last.abs_diff(deadline) <= 2,
            "last audible frame {last}, deadline {deadline}"
        );
        assert!(pcm[last * 2].abs() < 0.001);

        playlist.play();
        assert_eq!(playlist.position(), 0.);
        assert_eq!(playlist.tail_frames, 0);
        Ok(())
    }

    #[test]
    fn editor_seek_restores_a_sounding_tracker_voice_and_preserves_master_mute() {
        use project::{Family, Note, PlayMode};
        let mut p = Project::empty();
        p.bpm = 120.;
        p.tracker_end = Some(4.);
        let wave = (0..128)
            .map(|i| ((i as f32 * std::f32::consts::TAU / 128.).sin() * 12000.) as i16)
            .collect();
        let id = p.add("loop", 8000, wave, 60, Family::Keys);
        let patch = &mut p.patches[id];
        patch.tracker = Some(Default::default());
        patch.mode = PlayMode::Loop;
        patch.points = [0, 0, 128, 128];
        p.track("track", id);
        p.tracks[0].notes.push(Note {
            pitch_curve: None,
            articulation: Some(Default::default()),
            at: 0.,
            len: 3.,
            key: 60,
            strength: 1.,
            patch: Some(id),
        });
        let mut reference = Player::from_project(p.clone(), 8000, Layout::Stereo).unwrap();
        reference.play();
        let mut block = vec![0.; 24 * 166 * 2]; // IT truncates 166.66 output frames per tick.
        reference.render(&mut block);
        let mut expected = [0.; 256];
        reference.render(&mut expected);
        let mut editor = Player::from_project(p, 8000, Layout::Stereo).unwrap();
        // 중단된 복원 결과가 다음 탐색의 PCM이나 음소거 상태에 섞이지 않아야 한다.
        let blocks = std::cell::Cell::new(0);
        assert!(!editor.seek_interruptible(2., || {
            blocks.set(blocks.get() + 1);
            blocks.get() > 1
        }));
        assert!(!editor.playing());
        assert_eq!(editor.position(), 0.);
        editor.seek(1.);
        assert!(!editor.playing());
        let mut mixer = Mixer::with_output(8000, Layout::Stereo);
        editor.attach_to_mixer(&mut mixer);
        let mut actual = [0.; 256];
        editor.render_editor(&mut mixer, 128, |i, s| {
            actual[i * 2..i * 2 + 2].copy_from_slice(s)
        });
        assert!(expected.iter().any(|s| s.abs() > 0.05));
        assert!(
            actual
                .iter()
                .zip(expected)
                .all(|(a, b)| (a - b).abs() < 0.001)
        );
        mixer.apply([Sound::MasterVolume(0)]);
        editor.render_editor(&mut mixer, 128, |i, s| {
            if i >= 40 {
                assert_eq!(s, &[0., 0.])
            }
        });
    }
    #[test]
    fn surround_buffers_clear_partial_frames_and_silence_after_song_end() {
        let mut player = Player::decode_for_output(SONG, 8000, Layout::Surround71).unwrap();
        player.play();
        let mut partial = [f32::NAN; 19];
        player.render(&mut partial);
        assert!(partial[..16].iter().all(|sample| sample.is_finite()));
        assert_eq!(&partial[16..], &[0.; 3]);

        let mut rest = vec![f32::NAN; 8000 * 8 * 8 + 3];
        player.render(&mut rest);
        assert!(!player.playing());
        assert!(rest.iter().all(|sample| sample.is_finite()));
        assert!(rest[rest.len() - 8000..].iter().all(|&sample| sample == 0.));
    }

    #[test]
    fn tempo_pause_seek_volume_and_end_work_across_callback_sizes() {
        let mut p = Player::decode(SONG, 48000).unwrap();
        assert!(!p.playing());
        assert!(Player::decode(b"invalid", 48000).is_err());
        p.play();
        let mut first = vec![0.; 96000];
        p.render(&mut first);
        assert!(first.iter().any(|v| v.abs() > 0.01));
        assert!((p.position() - 2.).abs() < 1e-8);
        p.pause();
        p.render(&mut first);
        assert!(first.iter().all(|v| *v == 0.));
        assert!((p.position() - 2.).abs() < 1e-8);
        p.seek(2.);
        p.play();
        p.render(&mut first[..57600]);
        assert!((p.position() - 3.).abs() < 1e-8);
        p.volume(0);
        p.render(&mut first);
        assert!(first[1000..].iter().all(|&v| v == 0.));
        p.render(&mut first);
        assert!(!p.playing());
        p.play();
        assert_eq!(p.position(), 0.);
        p.stop();
        assert_eq!(p.position(), 0.);
        assert!(!p.playing());
    }
}
