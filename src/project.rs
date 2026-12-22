//! 뮤지션과 런타임이 함께 읽는 악보·악기 모델과 저장 형식이다.
//! 같은 음원을 여러 영역에서 참조하므로 편집용 사본을 만들 때도 PCM은 Arc로 공유한다.

pub use crate::pcm::Pcm;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::{Cursor, Read},
    path::Path,
    sync::Arc,
};
use zip::ZipArchive;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sample {
    pub rate: u32,
    pub channels: u16,
    pub format: PcmFormat,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
    #[serde(skip)]
    pub pcm: Arc<Pcm>,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum PcmFormat {
    I16,
    F32,
}
impl Sample {
    pub fn frames(&self) -> usize {
        self.pcm.len() / usize::from(self.channels.max(1))
    }
    /// 연주 엔진과 같은 스테레오 다운믹스·sinc 필터를 사용한다. 경계의 필터 탭은
    /// 선택 안쪽에 고정해서 옆 음이 새지 않게 하고 긴 녹음도 변환본을 통째로 만들지 않는다.
    pub fn stereo_frames(
        &self,
        range: std::ops::Range<usize>,
        rate: u32,
    ) -> Result<impl ExactSizeIterator<Item = [f32; 2]> + '_> {
        ensure!(
            self.rate > 0
                && rate > 0
                && (1..=32).contains(&self.channels)
                && !range.is_empty()
                && range.end <= self.frames(),
            "잘못된 음원 구간"
        );
        let step = f64::from(self.rate) / f64::from(rate);
        let len = ((range.len() as u128 * u128::from(rate) + u128::from(self.rate / 2))
            / u128::from(self.rate))
        .max(1);
        let reader = crate::resample::Reader::new(step);
        let ch = usize::from(self.channels);
        let pcm = &self.pcm[range.start * ch..range.end * ch];
        Ok((0..usize::try_from(len)?)
            .map(move |i| reader.frame(pcm, ch, i as f64 * step, 0, range.len())))
    }

    pub fn bytes_per_value(&self) -> usize {
        if self.format == PcmFormat::I16 { 2 } else { 4 }
    }
    pub fn from_i16(rate: u32, pcm: Vec<i16>) -> Self {
        Self {
            rate,
            channels: 1,
            format: PcmFormat::I16,
            source: String::new(),
            pcm: Arc::new(Pcm::from_values(
                pcm.into_iter().map(|v| f32::from(v) / 32768.).collect(),
            )),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum PlayMode {
    OneShot,
    Gate,
    Loop,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Family {
    Keys,
    Drums,
    Strings,
    Wind,
}
impl Family {
    pub fn label(self) -> &'static str {
        match self {
            Self::Keys => "건반",
            Self::Drums => "타악기",
            Self::Strings => "현악기",
            Self::Wind => "관악기",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Trigger {
    #[default]
    Attack,
    First,
    Legato,
    Release,
}
impl Trigger {
    pub fn label(self) -> &'static str {
        match self {
            Self::Attack => "누를 때",
            Self::First => "첫 음",
            Self::Legato => "레가토",
            Self::Release => "놓을 때",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Region {
    pub target: usize,
    pub keys: [u8; 2],
    pub strength: [f32; 2],
    pub technique: u8,
    pub sequence: [u16; 2],
    pub trigger: Trigger,
    pub interval: Option<i16>,
    pub gain: f32,
    pub dynamic: Option<[f32; 3]>,
}
impl Region {
    pub fn new(target: usize) -> Self {
        Self {
            target,
            keys: [0, 127],
            strength: [0., 1.],
            technique: 0,
            sequence: [1, 1],
            trigger: Trigger::Attack,
            interval: None,
            gain: 1.,
            dynamic: None,
        }
    }
    pub fn matches(&self, key: u8, v: f32, technique: u8, count: usize, prev: Option<u8>) -> bool {
        (self.keys[0]..=self.keys[1]).contains(&key)
            && (self.strength[0]..=self.strength[1]).contains(&v)
            && self.technique == technique
            && count % usize::from(self.sequence[1].max(1)) + 1 == usize::from(self.sequence[0])
            && match self.trigger {
                Trigger::Legato => prev.is_some_and(|k| {
                    self.interval
                        .is_none_or(|d| i16::from(key) - i16::from(k) == d)
                }),
                Trigger::First => prev.is_none(),
                _ => true,
            }
    }
}
/// 오디오 클립은 원본 샘플과 잘라 쓸 프레임 범위를 공유한다. 페이드는
/// 원본 프레임 단위로 기록해 다른 출력 샘플레이트에서도 같은 구간을 사용한다.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClipEnvelope {
    pub take_group: u64,
    pub fade_in: usize,
    pub fade_out: usize,
    pub in_curve: crate::spatial::Easing,
    pub out_curve: crate::spatial::Easing,
}
impl ClipEnvelope {
    pub fn level(self, offset: f64, frames: usize) -> f32 {
        let progress = |x: f64, len: usize, curve: crate::spatial::Easing| {
            if x < 0. {
                0.
            } else if len <= 1 || x >= (len - 1) as f64 {
                1.
            } else {
                curve.amount((x / (len - 1) as f64) as f32).clamp(0., 1.)
            }
        };
        // 겹치는 두 클립은 같은 진행률에서 g와 1-g를 적용해 동일 신호의 음량을 유지한다.
        let head = progress(offset, self.fade_in, self.in_curve);
        let tail = if self.fade_out == 0 {
            1.
        } else {
            1. - progress(
                offset - frames.saturating_sub(self.fade_out) as f64,
                self.fade_out,
                self.out_curve,
            )
        };
        head * tail
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Patch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub synth: Option<crate::synth::Synth>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<ClipEnvelope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ensemble: Option<crate::ensemble::Settings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub macro_fx: Option<crate::tone::MacroFx>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soundfont: Option<crate::tone::SoundFontVoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keyboard_q_octave: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sample_loops: Option<crate::tracker::SampleLoops>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tracker: Option<crate::tracker::Instrument>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tone: Option<crate::tone::Tone>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub regions: Vec<Region>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub switches: BTreeMap<u8, u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub techniques: Vec<String>,
    #[serde(default)]
    pub crossfade: usize,
    #[serde(skip)]
    pub dynamic: Option<[f32; 3]>,
    pub name: String,
    pub family: Family,
    pub sample: usize,
    pub root: u8,
    pub mode: PlayMode,
    pub points: [usize; 4],
    pub gain: f32,
    pub attack: f32,
    pub release: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade_on_release: Option<bool>,
    #[serde(default = "unity")]
    pub default_level: f32,
    #[serde(default)]
    pub auxiliary: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub note_map: BTreeMap<u8, u8>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub keymap: BTreeMap<u8, usize>,
}
impl Patch {
    pub fn technique(&self, requested: u8) -> u8 {
        if usize::from(requested) < self.techniques.len() {
            requested
        } else {
            0
        }
    }
    pub fn fades_on_release(&self) -> bool {
        self.fade_on_release.unwrap_or(self.mode == PlayMode::Gate)
    }
}
pub fn bend_value(raw: u16) -> f32 {
    if raw <= 8192 {
        f32::from(raw) / 16384.
    } else {
        0.5 + f32::from(raw - 8192) / 16382.
    }
}
pub const DIGITAL_STRENGTH: f32 = 0.8;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Note {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch_curve: Option<crate::pitch::Curve>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub articulation: Option<crate::tracker::Articulation>,
    pub at: f64,
    pub len: f64,
    pub key: u8,
    pub strength: f32,
    pub patch: Option<usize>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ensemble: Option<crate::ensemble::Settings>,
    #[serde(default, skip_serializing_if = "crate::fx::Chain::is_default")]
    pub effects: crate::fx::Chain,
    pub name: String,
    pub patch: usize,
    pub notes: Vec<Note>,
    pub mute: bool,
    #[serde(default = "full_volume")]
    pub volume: u8,
    #[serde(default)]
    pub solo: bool,
    #[serde(default)]
    pub use_channel_patch: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<[f32; 3]>,
}

fn unity() -> f32 {
    1.
}

pub const MAX_VOLUME: u8 = 200;
fn full_volume() -> u8 {
    100
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub enum MixParameter {
    Volume,
    NoteVolume,
    Pan,
    Dynamics,
    Expression,
    Pedal,
    Technique,
    Wheel,
    Brightness,
    Bend,
    Pressure,
    MidiCc(u8),
    KeyPressure(u8),
}
impl MixParameter {
    pub fn continuous(self) -> bool {
        !matches!(self, Self::Pedal | Self::Technique | Self::MidiCc(64..=69 | 96..=101))
    }
    pub fn max_percent(self) -> f32 {
        if self == Self::Volume {
            f32::from(MAX_VOLUME)
        } else {
            100.
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::MidiCc(_) => "MIDI CC",
            Self::KeyPressure(_) => "키 압력",
            Self::Pressure => "채널 압력",
            Self::Wheel => "모듈레이션 휠",
            Self::Brightness => "필터 밝기",
            Self::Bend => "피치 벤드",
            Self::Volume => "채널 볼륨",
            Self::NoteVolume => "음 볼륨",
            Self::Pan => "패닝",
            Self::Dynamics => "음색 강약",
            Self::Expression => "표현 음량",
            Self::Pedal => "서스테인",
            Self::Technique => "주법 번호",
        }
    }
    pub fn from_cc(cc: u8) -> Option<Self> {
        Some(match cc {
            1 => Self::Wheel,
            2 => Self::Dynamics,
            74 => Self::Brightness,
            11 => Self::Expression,
            64 => Self::Pedal,
            7 => Self::Volume,
            10 => Self::Pan,
            0..=119 => Self::MidiCc(cc),
            _ => return None,
        })
    }
    pub fn performance(self) -> bool {
        matches!(
            self,
            Self::MidiCc(_)
                | Self::KeyPressure(_)
                | Self::Pressure
                | Self::Wheel
                | Self::Brightness
                | Self::Bend
                | Self::Dynamics
                | Self::Expression
                | Self::Pedal
                | Self::Technique
        )
    }
    pub fn initial(self) -> f32 {
        match self {
            Self::Pan | Self::Bend | Self::Brightness => 50.,
            Self::MidiCc(_)
            | Self::KeyPressure(_)
            | Self::Pressure
            | Self::Wheel
            | Self::Technique
            | Self::Pedal => 0.,
            Self::Dynamics => 80.,
            _ => 100.,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Action {
    Tempo(f64),
    Jump {
        target: f64,
        times: u16,
    },
    Mix {
        #[serde(
            default = "crate::fx::jump",
            skip_serializing_if = "crate::fx::is_jump"
        )]
        easing: crate::spatial::Easing,
        tracks: Vec<usize>,
        parameter: MixParameter,
        percent: f32,
    },
    Equalizer {
        tracks: Vec<usize>,
        eq: crate::fx::Equalizer,
        #[serde(default = "crate::fx::jump")]
        easing: crate::spatial::Easing,
    },
    Compressor {
        tracks: Vec<usize>,
        compressor: crate::fx::Compressor,
        #[serde(default = "crate::fx::jump")]
        easing: crate::spatial::Easing,
    },
    Delay {
        tracks: Vec<usize>,
        delay: crate::fx::Delay,
        #[serde(default = "crate::fx::jump")]
        easing: crate::spatial::Easing,
    },
    Ensemble {
        tracks: Vec<usize>,
        settings: crate::ensemble::Settings,
        easing: crate::spatial::Easing,
    },
    Position {
        tracks: Vec<usize>,
        position: crate::spatial::Position,
        easing: crate::spatial::Easing,
    },
}
impl Action {
    pub fn is_effect(&self) -> bool {
        matches!(
            self,
            Self::Equalizer { .. } | Self::Compressor { .. } | Self::Delay { .. }
        )
    }
    pub fn targets(&self) -> Option<&[usize]> {
        match self {
            Self::Mix { tracks, .. }
            | Self::Equalizer { tracks, .. }
            | Self::Compressor { tracks, .. }
            | Self::Delay { tracks, .. }
            | Self::Position { tracks, .. }
            | Self::Ensemble { tracks, .. } => Some(tracks),
            _ => None,
        }
    }
    pub fn targets_mut(&mut self) -> Option<&mut Vec<usize>> {
        match self {
            Self::Mix { tracks, .. }
            | Self::Equalizer { tracks, .. }
            | Self::Compressor { tracks, .. }
            | Self::Delay { tracks, .. }
            | Self::Position { tracks, .. }
            | Self::Ensemble { tracks, .. } => Some(tracks),
            _ => None,
        }
    }
    pub fn valid(&self, track_count: usize) -> bool {
        if self
            .targets()
            .is_some_and(|tracks| tracks.is_empty() || tracks.iter().any(|&id| id >= track_count))
        {
            return false;
        }
        match self {
            Self::Tempo(bpm) => (10.0..=999.).contains(bpm),
            Self::Jump { target, .. } => target.is_finite() && *target >= 0.,
            Self::Mix {
                parameter,
                percent,
                easing,
                ..
            } => {
                (*easing == crate::spatial::Easing::Jump || parameter.continuous())
                    && (0.0..=parameter.max_percent()).contains(percent)
                    && !matches!(
                        parameter,
                        MixParameter::MidiCc(128..) | MixParameter::KeyPressure(128..)
                    )
            }
            Self::Ensemble { settings, .. } => settings.valid(),
            Self::Position { position, .. } => position.valid(),
            Self::Equalizer { eq, .. } => eq.valid(),
            Self::Compressor { compressor, .. } => compressor.valid(),
            Self::Delay { delay, .. } => delay.valid(),
        }
    }
}

#[path = "input_zones.rs"]
pub mod input_zones;
#[path = "phrases.rs"]
pub mod phrases;

/// 앨범 정보는 내장형·외부 AMI 연결형 AMM에서 같은 구조를 사용한다.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SongInfo {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub phrases: Vec<phrases::Phrase>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub scenes: Vec<crate::stage::Scene>,
    #[serde(skip_serializing_if = "crate::fx::Console::empty")]
    pub console: crate::fx::Console,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub input_zones: Vec<input_zones::Zone>,
    #[serde(skip_serializing_if = "crate::fx::Chain::is_default")]
    pub master_effects: crate::fx::Chain,
    pub composer: String,
    pub description: String,
    pub lyrics: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub cover_png: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub initial_controls: Vec<Action>,
}
impl SongInfo {
    pub fn input_patches(&mut self) -> impl Iterator<Item = &mut usize> {
        self.input_zones
            .iter_mut()
            .flat_map(|z| &mut z.targets)
            .filter_map(|t| match t {
                input_zones::Target::Patch(id) => Some(id),
                _ => None,
            })
            .chain(self.console.impulse.iter_mut())
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Control {
    pub beat: f64,
    pub action: Action,
}
/// 저장된 샘플과 재생할 샘플은 같은 곡 구조를 쓴다. 디스크의 코덱 정보는 읽을 때만 필요하다.
pub type Project = ProjectData<Sample>;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProjectData<S> {
    #[serde(deserialize_with = "crate::archive::read_version")]
    pub version: u32,
    pub title: String,
    #[serde(default)]
    pub song_info: SongInfo,
    pub bpm: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tracker_end: Option<f64>,
    #[serde(default)]
    pub mute_all_channels: bool,
    pub samples: Vec<S>,
    pub patches: Vec<Patch>,
    pub tracks: Vec<Track>,
    pub controls: Vec<Control>,
    pub details: serde_json::Value,
    #[serde(skip)]
    pub linked_banks: Vec<std::path::PathBuf>,
}
pub fn is_project_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("amm"))
}
/// FluidR3의 p73.wav는 도입부가 지난 뒤에야 호흡과 배음이 안정된다.
/// 녹음 후반의 같은 위상끼리 반복시키되 짧게 누른 음이 긴 도입부에 갇히지 않게 한다.
fn prepare_wood_flute(pcm: &mut Vec<i16>, rate: u32) -> Result<[usize; 2]> {
    const ATTACK_END: usize = 5710;
    const SUSTAIN_START: usize = 16958;
    const SUSTAIN_END: usize = 23094;
    const ATTACK_BLEND: usize = 1100;
    const TAIL: usize = 7056;
    ensure!(
        rate == 22050 && pcm.len() >= SUSTAIN_END + TAIL,
        "Wood Flute 원본 음원을 확인하세요"
    );

    // 첫 연결은 한 번만 들린다. 양 끝에서 기울기가 0인 가중치로 호흡을 지속음에 섞는다.
    for i in 0..ATTACK_BLEND {
        let attack = ATTACK_END - ATTACK_BLEND + i;
        let sustain = SUSTAIN_START - ATTACK_BLEND + i;
        let t = i as f32 / (ATTACK_BLEND - 1) as f32;
        let weight = t * t * (3. - 2. * t);
        let from = f32::from(pcm[attack]);
        pcm[attack] = (from + weight * (f32::from(pcm[sustain]) - from)).round() as i16;
    }
    let loop_end = ATTACK_END + (SUSTAIN_END - SUSTAIN_START);
    pcm.copy_within(SUSTAIN_START..SUSTAIN_END + TAIL, ATTACK_END);
    pcm.truncate(loop_end + TAIL);
    Ok([ATTACK_END, loop_end])
}

impl Project {
    /// 한 채널의 음표와 자동화를 함께 옮긴다. 시작 명령과 전역 템포·점프는 곡의 위치에 속한다.
    pub fn shift_track(
        &mut self,
        channel: usize,
        beats: f64,
        include_controls: bool,
    ) -> Result<bool> {
        let track = self
            .tracks
            .get(channel)
            .context("채널을 찾을 수 없습니다.")?;
        ensure!(beats.is_finite(), "이동할 박 수를 확인하세요.");
        let controls = if include_controls {
            self.controls.as_slice()
        } else {
            &[]
        };
        let applies = |c: &Control| {
            c.action
                .targets()
                .is_some_and(|tracks| tracks.contains(&channel))
        };
        let mut positions = track
            .notes
            .iter()
            .map(|n| n.at)
            .chain(controls.iter().filter(|c| applies(c)).map(|c| c.beat))
            .chain(
                self.song_info
                    .console
                    .tracks
                    .get(channel)
                    .filter(|_| include_controls)
                    .into_iter()
                    .flat_map(|r| r.curves.iter().flatten())
                    .map(|k| k.beat),
            );
        let Some(first) = positions.next() else {
            return Ok(false);
        };
        let (earliest, latest) =
            positions.fold((first, first), |(a, b), pos| (a.min(pos), b.max(pos)));
        ensure!((latest + beats).is_finite(), "이동할 위치가 너무 큽니다.");
        ensure!(
            earliest + beats >= 0.,
            "첫 이벤트가 {earliest}박에 있어 0박 앞으로 이동할 수 없습니다."
        );
        if beats == 0. {
            return Ok(false);
        }
        for slot in self
            .song_info
            .phrases
            .iter_mut()
            .flat_map(|g| &mut g.slots)
            .filter(|s| s.track == channel)
        {
            ensure!(slot.at + beats >= 0., "연결한 구절이 0박 앞으로 이동합니다");
        }
        for slot in self
            .song_info
            .phrases
            .iter_mut()
            .flat_map(|g| &mut g.slots)
            .filter(|s| s.track == channel)
        {
            slot.at += beats;
        }
        for note in &mut self.tracks[channel].notes {
            note.at += beats;
        }
        if !include_controls {
            return Ok(true);
        }
        if let Some(r) = self.song_info.console.tracks.get_mut(channel) {
            for k in r.curves.iter_mut().flatten() {
                k.beat += beats;
            }
        }
        let mut shifted = Vec::with_capacity(self.controls.len());
        for mut control in std::mem::take(&mut self.controls) {
            if applies(&control) {
                if control
                    .action
                    .targets()
                    .unwrap()
                    .iter()
                    .any(|&id| id != channel)
                {
                    let mut moved = control.clone();
                    control
                        .action
                        .targets_mut()
                        .unwrap()
                        .retain(|&id| id != channel);
                    *moved.action.targets_mut().unwrap() = vec![channel];
                    moved.beat += beats;
                    shifted.push(control);
                    shifted.push(moved);
                    continue;
                }
                control.beat += beats;
            }
            shifted.push(control);
        }
        self.controls = shifted;
        Ok(true)
    }
    /// 변환이 끝난 뒤에만 실행한다. 같은 박의 순서와 직접 만든 타임라인 명령을 보존한다.
    pub fn collect_imported_start(&mut self) {
        let mut later = Vec::new();
        for control in std::mem::take(&mut self.controls) {
            if control.beat == 0. {
                self.song_info.initial_controls.push(control.action);
            } else {
                later.push(control);
            }
        }
        self.controls = later;
    }

    pub fn control_events(&self) -> impl Iterator<Item = (f64, &Action)> {
        self.song_info
            .initial_controls
            .iter()
            .map(|action| (0., action))
            .chain(
                self.controls
                    .iter()
                    .map(|control| (control.beat, &control.action)),
            )
    }

    pub fn channel_levels(&self) -> Vec<f32> {
        if self.mute_all_channels {
            return vec![0.; self.tracks.len()];
        }
        let soloing = self.tracks.iter().any(|track| track.solo);
        self.tracks
            .iter()
            .map(|track| {
                if track.mute || (soloing && !track.solo) {
                    0.
                } else {
                    f32::from(track.volume) / 100.
                }
            })
            .collect()
    }

    pub fn empty() -> Self {
        Self {
            song_info: SongInfo::default(),
            tracker_end: None,
            linked_banks: vec![],
            version: crate::archive::FORMAT_VERSION,
            title: "새 세션".into(),
            bpm: 112.,
            mute_all_channels: false,
            samples: vec![],
            patches: vec![],
            tracks: vec![],
            controls: vec![],
            details: serde_json::Value::Null,
        }
    }
    pub fn studio() -> Self {
        let mut p = Self::empty();
        p.title = "새 곡".into();
        for (name, asset, key, family) in [
            ("Studio Piano", "p0", 60, Family::Keys),
            ("Finger Bass", "p33", 60, Family::Strings),
            ("Wood Flute", "p73", 60, Family::Wind),
            ("Studio Kit", "d36", 36, Family::Drums),
        ] {
            let id = p.factory(asset, name, key, family).expect("bundled sample");
            p.track(name, id);
        }
        for (key, name) in [(38, "Snare"), (42, "Hi-hat"), (45, "Tom")] {
            let id = p
                .factory(&format!("d{key}"), name, key, Family::Drums)
                .unwrap();
            p.patches[3].keymap.insert(key, id);
        }
        p
    }
    pub fn track(&mut self, name: &str, patch: usize) -> usize {
        self.tracks.push(Track {
            ensemble: None,
            effects: Default::default(),
            name: name.into(),
            patch,
            notes: vec![],
            mute: false,
            volume: full_volume(),
            solo: false,
            use_channel_patch: false,
            position: None,
        });
        self.tracks.len() - 1
    }
    pub fn factory(&mut self, asset: &str, name: &str, key: u8, family: Family) -> Result<usize> {
        let mut pack = ZipArchive::new(Cursor::new(
            include_bytes!("../assets/factory.zip").as_slice(),
        ))?;
        let mut bytes = vec![];
        pack.by_name(&format!("{asset}.wav"))?
            .read_to_end(&mut bytes)?;
        let (rate, mut pcm) = factory_pcm(&bytes)?;
        // The bundled FluidR3 renders have substantial headroom. Adjust only factory
        // samples, so recorded WAVs and saved projects retain their intended levels.
        let peak = pcm.iter().map(|x| x.unsigned_abs()).max().unwrap_or(0);
        if peak > 0 {
            let gain = (16384.0 / f32::from(peak)).clamp(1.0, 12.0);
            for value in &mut pcm {
                *value = (f32::from(*value) * gain).round() as i16;
            }
        }
        // 22.05 kHz 내장 렌더의 실제 파형을 기준으로 고른 프레임이다.
        // 베이스는 후반 감쇠가 평탄해지는 위치부터, 플루트는 반복 끝부터 끝음을 정리한다.
        let flute_loop = if asset == "p73" && family == Family::Wind {
            Some(prepare_wood_flute(&mut pcm, rate)?)
        } else {
            None
        };
        let fade_start = if asset == "p33" && family == Family::Strings {
            Some(26460)
        } else {
            flute_loop.map(|[_, end]| end)
        };
        if let Some(start) = fade_start {
            let tail = pcm
                .get_mut(start..)
                .context("내장 음원의 끝음 구간을 확인하세요")?;
            ensure!(
                tail.len() >= 2 && rate == 22050,
                "내장 음원의 길이와 샘플레이트를 확인하세요"
            );
            let last = (tail.len() - 1) as f32;
            for (i, value) in tail.iter_mut().enumerate() {
                let t = i as f32 / last;
                // 양 끝의 기울기가 0인 감쇠로 원래 파형의 연결과 마지막 무음을 보장한다.
                let gain = (1. - t).powi(2) * (1. + 2. * t);
                *value = (f32::from(*value) * gain).round() as i16;
            }
        }
        let id = self.add(name, rate, pcm, key, family);
        if let Some(points) = flute_loop {
            let patch = &mut self.patches[id];
            patch.points[1..3].copy_from_slice(&points);
            patch.crossfade = 168; // 교차 구간을 제외한 실제 반복 주기는 원본에서 측정한 5968프레임이다.
        }
        Ok(id)
    }
    pub fn add(&mut self, name: &str, rate: u32, pcm: Vec<i16>, root: u8, family: Family) -> usize {
        self.add_sample(name, Sample::from_i16(rate, pcm), root, family)
    }
    pub fn add_sample(&mut self, name: &str, sample: Sample, root: u8, family: Family) -> usize {
        let id = self.samples.len();
        self.samples.push(sample);
        self.add_sample_patch(name, id, root, family)
    }
    pub fn add_sample_patch(&mut self, name: &str, id: usize, root: u8, family: Family) -> usize {
        let len = self.samples[id].frames();
        self.patches.push(Patch {
            synth: None,
            clip: None,
            ensemble: None,
            macro_fx: None,
            soundfont: None,
            keyboard_q_octave: None,
            sample_loops: None,
            tracker: None,
            tone: None,
            regions: Vec::new(),
            switches: BTreeMap::new(),
            techniques: Vec::new(),
            crossfade: 0,
            dynamic: None,
            name: name.into(),
            family,
            sample: id,
            root,
            points: [0, len / 3, 2 * len / 3, len],
            gain: 1.,
            default_level: 1.,
            attack: 0.002,
            release: 0.07,
            fade_on_release: None,
            mode: match family {
                Family::Drums => PlayMode::OneShot,
                Family::Wind => PlayMode::Loop,
                _ => PlayMode::Gate,
            },
            auxiliary: false,
            note_map: BTreeMap::new(),
            keymap: BTreeMap::new(),
        });
        self.patches.len() - 1
    }
    pub fn replace_sample(&mut self, id: usize, sample: Sample) {
        let patch = &mut self.patches[id];
        let old = patch.sample;
        let len = sample.frames();
        patch.synth = None;
        patch.sample = self.samples.len();
        patch.points = [0, len / 3, 2 * len / 3, len];
        patch.crossfade = 0;
        patch.sample_loops = None;
        self.samples.push(sample);
        self.remove_unused_sample(old);
    }

    fn remove_unused_sample(&mut self, id: usize) {
        if self.patches.iter().any(|p| p.sample == id) {
            return;
        }
        self.samples.remove(id);
        for p in &mut self.patches {
            if p.sample > id {
                p.sample -= 1;
            }
        }
    }

    pub fn remove_track(&mut self, id: usize) {
        for (i, r) in self.song_info.console.tracks.iter().enumerate() {
            if r.frozen_to == Some(id) {
                self.tracks[i].mute = false;
                self.tracks[i].solo |= self.tracks[id].solo;
            }
        }
        let removed = self.tracks.remove(id);
        self.song_info.console.remove(id);
        for s in &mut self.song_info.scenes {
            s.clips.retain_mut(|c| {
                if c.track == id {
                    return false;
                }
                if c.track > id {
                    c.track -= 1
                }
                true
            });
        }
        self.song_info.phrases.retain_mut(|g| {
            g.slots.retain_mut(|s| {
                if s.track == id {
                    return false;
                }
                if s.track > id {
                    s.track -= 1;
                }
                true
            });
            !g.slots.is_empty()
        });
        for target in self
            .song_info
            .input_zones
            .iter_mut()
            .flat_map(|z| &mut z.targets)
        {
            if let input_zones::Target::Track(i) = target {
                if *i == id {
                    *target = input_zones::Target::Patch(removed.patch);
                } else if *i > id {
                    *i -= 1;
                }
            }
        }
        let remap = |action: &mut Action| {
            if let Some(tracks) = action.targets_mut() {
                tracks.retain(|&track| track != id);
                for track in tracks.iter_mut().filter(|track| **track > id) {
                    *track -= 1;
                }
                !tracks.is_empty()
            } else {
                true
            }
        };
        self.song_info.initial_controls.retain_mut(remap);
        self.controls.retain_mut(|c| remap(&mut c.action));
    }
    pub fn remove_patch(&mut self, id: usize, replacement: usize) {
        assert!(id != replacement && replacement < self.patches.len());
        let sample = self.patches.remove(id).sample;
        let remap = |index: &mut usize| {
            if *index == id {
                *index = replacement;
            }
            if *index > id {
                *index -= 1;
            }
        };
        if self.song_info.console.impulse == Some(id) {
            self.song_info.console.impulse = None;
        } else if let Some(slot) = &mut self.song_info.console.impulse {
            remap(slot);
        }
        for target in self
            .song_info
            .input_zones
            .iter_mut()
            .flat_map(|z| &mut z.targets)
        {
            if let input_zones::Target::Patch(i) = target {
                remap(i);
            }
        }
        for track in &mut self.tracks {
            remap(&mut track.patch);
            for note in &mut track.notes {
                if let Some(patch) = &mut note.patch {
                    remap(patch);
                }
            }
        }
        for patch in &mut self.patches {
            for mapped in patch
                .keymap
                .values_mut()
                .chain(patch.regions.iter_mut().map(|r| &mut r.target))
            {
                remap(mapped);
            }
        }
        self.remove_unused_sample(sample);
    }

    pub fn played_key(&self, id: usize, key: u8) -> u8 {
        self.patches[id].note_map.get(&key).copied().unwrap_or(key)
    }
    pub fn voice(&self, id: usize, key: u8) -> (usize, &Patch, &Sample) {
        let id = *self.patches[id].keymap.get(&key).unwrap_or(&id);
        let p = &self.patches[id];
        (id, p, &self.samples[p.sample])
    }
    pub fn playback_voice(&self, instrument: usize, key: u8) -> (usize, Patch, Sample) {
        let (id, patch, sample) = self.voice(instrument, key);
        let mut played = patch.clone();
        let parent = &self.patches[instrument];
        played.macro_fx = parent.macro_fx.or(played.macro_fx);
        if id != instrument && parent.tracker.is_some() {
            played.tracker = parent.tracker.clone();
        }
        if id != instrument && parent.fade_on_release.is_some() {
            played.fade_on_release = parent.fade_on_release;
            played.release = parent.release;
        }
        (id, played, sample.clone())
    }
    pub fn end(&self) -> f64 {
        self.tracks
            .iter()
            .flat_map(|t| &t.notes)
            .map(|n| n.at + n.len)
            .fold(4., f64::max)
    }
    pub fn has_ensemble(&self) -> bool {
        self.patches.iter().any(|p| p.ensemble.is_some())
            || self.tracks.iter().any(|t| t.ensemble.is_some())
            || self
                .control_events()
                .any(|(_, a)| matches!(a, Action::Ensemble { .. }))
    }
    pub fn clip_patch(&self, track: &Track, n: &Note) -> Option<usize> {
        let id = if track.use_channel_patch {
            track.patch
        } else {
            n.patch.unwrap_or(track.patch)
        };
        self.patches.get(id)?.clip.map(|_| id)
    }
    pub fn playback_end(&self) -> f64 {
        // 템포 편집 후에도 고정 길이 녹음의 끝이 잘리지 않게 현재 박으로 환산한다.
        let mut clock = None;
        // 원샷은 건반을 놓은 뒤에도 도착점까지 소리가 이어질 수 있다.
        let notes = self
            .tracks
            .iter()
            .flat_map(|t| t.notes.iter().map(move |n| (t, n)))
            .map(|(track, n)| {
                if let Some(id) = self.clip_patch(track, n) {
                    let q = &self.patches[id];
                    if let Some(sample) = self.samples.get(q.sample) {
                        let time = clock.get_or_insert_with(|| crate::SongTime::new(self, 0));
                        let secs = q.points[3].saturating_sub(q.points[0]) as f64
                            / sample.rate.max(1) as f64;
                        return time.beat_at_seconds(time.seconds(n.at) + secs);
                    }
                }
                let last = n
                    .pitch_curve
                    .as_ref()
                    .and_then(|c| c.last())
                    .map_or(0., |p| p.beat);
                n.at + n.len.max(last)
            })
            .fold(0., f64::max);
        let end = self
            .tracker_end
            .map_or(notes.max(4.) + 1., |end| end.max(notes));
        self.controls.iter().map(|c| c.beat).fold(end, f64::max)
    }
    pub fn playback_tempo(&self, bpm: f64, rate: u32) -> f64 {
        if self.tracker_end.is_some() && rate > 0 {
            let scale = f64::from(rate) * 2.5;
            scale / (scale / bpm).floor().max(1.)
        } else {
            bpm
        }
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.tracker_end.is_none_or(|v| v.is_finite() && v >= 0.),
            "잘못된 트래커 종료 위치"
        );
        ensure!(
            self.version == crate::archive::FORMAT_VERSION && (10.0..=999.).contains(&self.bpm),
            "지원하지 않는 프로젝트 또는 템포"
        );
        ensure!(
            !self.patches.is_empty() && !self.tracks.is_empty(),
            "악기 또는 트랙 없음"
        );
        validate_patches(&self.patches, &self.samples)?;
        ensure!(
            self.tracks
                .iter()
                .all(|t| t.ensemble.is_none_or(|e| e.valid())),
            "잘못된 채널 앙상블"
        );
        ensure!(
            self.song_info
                .input_zones
                .iter()
                .all(|z| z.valid(self.tracks.len(), self.patches.len())),
            "잘못된 입력 영역"
        );
        for t in &self.tracks {
            ensure!(
                t.position
                    .is_none_or(|xyz| xyz.iter().all(|v| (-1.0..=1.0).contains(v)))
                    && t.volume <= MAX_VOLUME
                    && t.patch < self.patches.len()
                    && t.notes.iter().all(|n| n
                        .pitch_curve
                        .as_ref()
                        .is_none_or(|c| crate::pitch::valid(c))
                        && n.articulation.as_ref().is_none_or(|a| a.valid())
                        && n.at.is_finite()
                        && n.at >= 0.
                        && n.len.is_finite()
                        && n.len > 0.
                        && n.key < 128
                        && (0.0..=1.).contains(&n.strength)
                        && n.patch.is_none_or(|id| id < self.patches.len())),
                "잘못된 트랙"
            );
        }
        ensure!(
            crate::stage::valid(&self.song_info.scenes, self.tracks.len()),
            "잘못된 라이브 장면"
        );
        ensure!(
            phrases::valid(&self.song_info.phrases, self.tracks.len()),
            "구절 연결 확인"
        );
        ensure!(
            self.song_info.console.valid(self.tracks.len())
                && self
                    .song_info
                    .console
                    .impulse
                    .is_none_or(|id| id < self.patches.len()),
            "믹서 경로 또는 효과 범위를 확인하세요"
        );
        ensure!(
            self.song_info.master_effects.valid() && self.tracks.iter().all(|t| t.effects.valid()),
            "잘못된 이펙트 설정"
        );
        ensure!(
            self.song_info.cover_png.len() <= 2 * 1024 * 1024,
            "표지 이미지 데이터가 너무 큽니다"
        );
        for (beat, action) in self.control_events() {
            ensure!(
                beat.is_finite() && beat >= 0. && action.valid(self.tracks.len()),
                "잘못된 제어 명령"
            );
        }
        Ok(())
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        self.validate()?;
        if !self.linked_banks.is_empty() {
            return crate::linked::save(self, path, &self.linked_banks);
        }
        // 디스크에만 존재하는 샘플 메타데이터를 제외하면 모든 필드를 빌려 쓴다.
        // 새 필드가 생길 때 저장 누락을 컴파일 단계에서 찾도록 전체 패턴을 사용한다.
        #[derive(Serialize)]
        struct Song<'a> {
            version: u32,
            title: &'a str,
            song_info: &'a SongInfo,
            bpm: f64,
            #[serde(skip_serializing_if = "Option::is_none")]
            tracker_end: Option<f64>,
            mute_all_channels: bool,
            samples: Vec<crate::archive::DiskSample<&'a Sample>>,
            patches: &'a [Patch],
            tracks: &'a [Track],
            controls: &'a [Control],
            details: &'a serde_json::Value,
        }
        let Self {
            version: _,
            title,
            song_info,
            bpm,
            tracker_end,
            mute_all_channels,
            samples,
            patches,
            tracks,
            controls,
            details,
            linked_banks: _,
        } = self;
        crate::archive::save_with_codecs(path, "song.json", samples, |samples| {
            Ok(Song {
                version: crate::archive::FORMAT_VERSION,
                title,
                song_info,
                bpm: *bpm,
                tracker_end: *tracker_end,
                mute_all_channels: *mute_all_channels,
                samples,
                patches,
                tracks,
                controls,
                details,
            })
        })
    }
    pub fn open(path: &Path) -> Result<Self> {
        crate::linked::open_path(path, |_, _| Ok(None))
    }
}
pub fn validate_patches(patches: &[Patch], samples: &[Sample]) -> Result<()> {
    ensure!(
        samples.iter().all(|s| s.rate > 0
            && (1..=32).contains(&s.channels)
            && s.pcm.len() % usize::from(s.channels) == 0),
        "잘못된 샘플"
    );
    for p in patches {
        ensure!(
            p.keyboard_q_octave.is_none_or(|o| (2..=8).contains(&o)),
            "잘못된 키보드 기준 도"
        );
        ensure!(
            p.tracker.as_ref().is_none_or(|t| t.valid()),
            "잘못된 트래커 악기"
        );
        ensure!(
            p.soundfont
                .as_ref()
                .is_none_or(|s| s.chorus <= 1000 && s.reverb <= 1000 && s.exclusive_class <= 127),
            "잘못된 사운드폰트 효과 값"
        );
        ensure!(p.ensemble.is_none_or(|e| e.valid()), "잘못된 악기 앙상블");
        ensure!(p.macro_fx.is_none_or(|m| m.valid()), "잘못된 악기 매크로");
        ensure!(
            p.tone.is_none_or(|tone| tone.valid()),
            "잘못된 엔벌로프 또는 필터"
        );
        ensure!(
            p.techniques.len() <= 101
                && p.switches
                    .iter()
                    .all(|(k, v)| *k < 128 && usize::from(*v) < p.techniques.len().max(1))
                && p.regions.iter().all(|r| r.target < patches.len()
                    && r.keys[0] <= r.keys[1]
                    && r.keys[1] < 128
                    && r.strength[0] >= 0.
                    && r.strength[1] <= 1.
                    && r.strength[0] <= r.strength[1]
                    && r.sequence[0] >= 1
                    && r.sequence[0] <= r.sequence[1]
                    && r.gain.is_finite()
                    && r.gain >= 0.
                    && usize::from(r.technique) < p.techniques.len().max(1)
                    && r.dynamic
                        .is_none_or(|d| d[0] >= 0. && d[0] <= d[1] && d[1] <= d[2] && d[2] <= 1.)),
            "잘못된 샘플 매핑"
        );
        let s = samples.get(p.sample).context("잘못된 샘플 참조")?;
        ensure!(
            p.sample_loops
                .and_then(|l| l.sustain)
                .is_none_or(|[a, b]| a < b && b <= s.frames()),
            "잘못된 샘플 서스테인 루프"
        );
        ensure!(
            p.synth.is_none_or(|v| v.valid()
                && p.clip.is_none()
                && s.frames() >= 8
                && s.frames().is_multiple_of(4))
                && p.points[3] <= s.frames()
                && p.points[0] < p.points[3]
                && p.points.is_sorted()
                && (0.0..=1.).contains(&p.default_level)
                && p.gain.is_finite()
                && p.attack.is_finite()
                && p.attack >= 0.
                && p.release.is_finite()
                && p.release >= 0.
                && p.root < 128
                && p.note_map.iter().all(|(k, v)| *k < 128 && *v < 128)
                && p.keymap.iter().all(|(k, i)| *k < 128 && *i < patches.len()),
            "잘못된 악기 구간"
        );
    }
    Ok(())
}
// 공장 음원 전용으로, 고정된 44바이트 헤더의 모노 16비트 PCM만 읽는다.
// 사용자 WAV는 다양한 청크와 비트 깊이를 처리하는 sample_import에서 읽는다.
fn factory_pcm(bytes: &[u8]) -> Result<(u32, Vec<i16>)> {
    let Some((header, data)) = bytes.split_at_checked(44) else {
        anyhow::bail!("내장 WAV 헤더 누락");
    };
    let field = |i: usize| u32::from_le_bytes(header[i..i + 4].try_into().unwrap());
    let rate = field(24);
    ensure!(
        &header[..4] == b"RIFF"
            && field(4) as usize == bytes.len() - 8
            && &header[8..16] == b"WAVEfmt "
            && field(16) == 16
            && header[20..24] == [1, 0, 1, 0]
            && rate > 0
            && rate.checked_mul(2) == Some(field(28))
            && header[32..36] == [2, 0, 16, 0]
            && &header[36..40] == b"data"
            && field(40) as usize == data.len()
            && data.len() >= 8
            && data.len().is_multiple_of(2),
        "내장 WAV는 모노 16비트 PCM이어야 합니다"
    );
    // 기존 정규화 순서와 절삭을 그대로 보존한다.
    let pcm = data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| (i16::from_le_bytes(*pair) as f32 / 32768. * 32767.) as i16)
        .collect();
    Ok((rate, pcm))
}
pub fn note_name(k: u8) -> String {
    format!(
        "{}{}",
        [
            "C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"
        ][(k % 12) as usize],
        k as i16 / 12 - 1
    )
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_pcm_matches_reference() {
        use sha2::{Digest, Sha256};
        let mut pack = ZipArchive::new(Cursor::new(
            include_bytes!("../assets/factory.zip").as_slice(),
        ))
        .unwrap();
        let mut names: Vec<_> = pack
            .file_names()
            .map(|name| name.unwrap().into_owned())
            .filter(|n| n.ends_with(".wav"))
            .collect();
        names.sort();
        assert_eq!(names.len(), 175);
        let mut hash = Sha256::new();
        for name in names {
            let mut bytes = vec![];
            pack.by_name(&name)
                .unwrap()
                .read_to_end(&mut bytes)
                .unwrap();
            let (rate, pcm) = factory_pcm(&bytes).unwrap();
            assert_eq!(rate, 22050);
            for sample in pcm {
                hash.update(sample.to_le_bytes());
            }
            assert!(factory_pcm(&bytes[..43]).is_err());
            bytes[22] = 2;
            assert!(factory_pcm(&bytes).is_err());
        }
        assert_eq!(
            format!("{:x}", hash.finalize()),
            "de30413f4ca832a4ac88972c2484162d0bd3b9c80c17b17367cd101b1bbcd675"
        );
    }

    #[test]
    fn new_song_starts_with_playable_channels_and_no_music() {
        let song = Project::studio();
        song.validate().unwrap();
        assert_eq!(song.title, "새 곡");
        assert_eq!(song.tracks.len(), 4);
        assert!(song.tracks.iter().all(|track| track.notes.is_empty()));
        assert!(song.controls.is_empty());
        assert!(song.linked_banks.is_empty());
    }

    #[test]
    fn wood_flute_sustain_and_early_release_join_matching_waveforms() {
        let mut p = Project::empty();
        let id = p.factory("p73", "Wood Flute", 60, Family::Wind).unwrap();
        let patch = &p.patches[id];
        let sample = &p.samples[patch.sample];
        let [_, a, b, end] = patch.points;
        let overlap = patch.crossfade;
        // 믹서가 실제로 겹치는 두 창과, 일찍 키를 놓아 꼬리로 갈 때 겹치는 두 창을 검사한다.
        let head = &sample.pcm[a..a + overlap];
        let energy: f32 = head.iter().map(|x| x * x).sum();
        for join in [b - overlap, b] {
            let error: f32 = head
                .iter()
                .zip(&sample.pcm[join..join + overlap])
                .map(|(x, y)| (x - y).powi(2))
                .sum();
            assert!((error / energy).sqrt() < 0.15);
        }
        assert_eq!(end - b, 7056);
        assert_eq!(sample.pcm[end - 1], 0.);
    }

    #[test]
    fn channel_shift_option_splits_shared_commands_only_when_requested() {
        let mut p = Project::studio();
        let note = |at| Note {
            at,
            len: 0.75,
            key: 64,
            strength: 0.8,
            pitch_curve: None,
            articulation: None,
            patch: None,
        };
        p.tracks[0].notes = vec![note(3.)];
        p.tracks[1].notes = vec![note(4.)];
        let pan = |tracks: Vec<usize>| Action::Mix {
            easing: crate::spatial::Easing::Jump,
            tracks,
            parameter: MixParameter::Pan,
            percent: 40.,
        };
        p.controls = vec![
            Control {
                beat: 0.5,
                action: pan(vec![0, 1]),
            },
            Control {
                beat: 2.,
                action: pan(vec![0]),
            },
            Control {
                beat: 2.,
                action: Action::Tempo(100.),
            },
            Control {
                beat: 6.,
                action: Action::Jump {
                    target: 2.,
                    times: 2,
                },
            },
        ];
        p.song_info.initial_controls = vec![pan(vec![0])];
        assert!(p.shift_track(0, -1., true).is_err());
        assert_eq!(p.tracks[0].notes[0].at, 3.);
        assert_eq!(p.controls.len(), 4);
        assert!(p.shift_track(0, -1., false).unwrap());
        assert_eq!(p.tracks[0].notes[0].at, 2.);
        assert_eq!(p.controls[0].action, pan(vec![0, 1]));
        assert_eq!(p.controls[0].beat, 0.5);
        assert!(p.shift_track(0, 1.5, true).unwrap());
        assert_eq!(
            (p.tracks[0].notes[0].at, p.tracks[0].notes[0].len),
            (3.5, 0.75)
        );
        assert_eq!(p.tracks[1].notes[0].at, 4.);
        assert_eq!(
            p.controls
                .iter()
                .map(|c| (c.beat, &c.action))
                .collect::<Vec<_>>(),
            [
                (0.5, &pan(vec![1])),
                (2., &pan(vec![0])),
                (3.5, &pan(vec![0])),
                (2., &Action::Tempo(100.)),
                (
                    6.,
                    &Action::Jump {
                        target: 2.,
                        times: 2
                    }
                ),
            ]
        );
        assert_eq!(p.song_info.initial_controls, [pan(vec![0])]);
        p.tracks[0].notes.clear();
        assert!(!p.shift_track(0, 2., false).unwrap());
        assert!(p.shift_track(0, -2., true).unwrap());
        assert_eq!(p.controls[1].beat, 0.);
    }

    #[test]
    fn mix_targets_round_trip_and_follow_channel_deletions() {
        let mut p = Project::studio();
        let legacy = serde_json::json!({"Mix":{"track":1,"parameter":"Pan","percent":25.}});
        assert!(serde_json::from_value::<Action>(legacy).is_err());
        let current = serde_json::json!({"Mix":{"tracks":[1],"parameter":"Pan","percent":25.}});
        let single: Action = serde_json::from_value(current.clone()).unwrap();
        assert_eq!(serde_json::to_value(&single).unwrap(), current);
        p.controls.push(Control {
            beat: 0.,
            action: single,
        });
        p.controls.push(Control {
            beat: 1.,
            action: Action::Mix {
                easing: crate::spatial::Easing::Jump,
                tracks: vec![0, 1, 3],
                parameter: MixParameter::Volume,
                percent: 175.,
            },
        });
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("group.amm");
        p.patches[0].keyboard_q_octave = Some(6);
        p.save(&path).unwrap();
        let mut loaded = Project::open(&path).unwrap();
        assert_eq!(loaded.patches[0].keyboard_q_octave, Some(6));
        assert_eq!(
            serde_json::to_value(&loaded.controls).unwrap(),
            serde_json::to_value(&p.controls).unwrap()
        );
        loaded.remove_track(1);
        assert_eq!(loaded.controls.len(), 1);
        assert!(
            matches!(loaded.controls[0].action, Action::Mix { ref tracks, .. } if tracks == &[0, 2])
        );
        loaded.remove_track(0);
        loaded.remove_track(1);
        assert!(loaded.controls.is_empty());
        for tracks in [vec![], vec![0, 8]] {
            loaded.controls = vec![Control {
                beat: 1.,
                action: Action::Mix {
                    easing: crate::spatial::Easing::Jump,
                    tracks,
                    parameter: MixParameter::Pan,
                    percent: 50.,
                },
            }];
            assert!(loaded.validate().is_err());
        }
    }

    #[test]
    fn channel_mix_defaults_and_solo_mute_precedence_survive_save() {
        let legacy: Track =
            serde_json::from_str(r#"{"name":"Legacy","patch":0,"notes":[],"mute":true}"#).unwrap();
        assert_eq!(
            (legacy.volume, legacy.solo, legacy.mute),
            (100, false, true)
        );
        let mut project = Project::empty();
        let patch = project.add("A", 8000, vec![0; 8], 60, Family::Keys);
        project.tracks.push(legacy);
        project.track("B", patch);
        project.track("C", patch);
        project.tracks[1].volume = 200;
        assert_eq!(project.channel_levels(), [0., 2., 1.]);
        project.tracks[0].solo = true;
        assert_eq!(project.channel_levels(), [0., 0., 0.]);
        project.tracks[1].solo = true;
        project.tracks[0].mute = false;
        assert_eq!(project.channel_levels(), [1., 2., 0.]);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mix.amm");
        project.mute_all_channels = true;
        project.save(&path).unwrap();
        let mut loaded = Project::open(&path).unwrap();
        assert_eq!(loaded.channel_levels(), [0.; 3]);
        loaded.mute_all_channels = false;
        assert_eq!(loaded.channel_levels(), [1., 2., 0.]);
        assert_eq!(loaded.tracks[1].volume, 200);
    }

    #[test]
    fn deleting_an_instrument_preserves_shared_samples_channels_and_note_overrides() {
        let mut p = Project::empty();
        let a = p.add("A", 22050, vec![100; 10], 60, Family::Keys);
        let b = p.add("B", 22050, vec![200; 10], 60, Family::Keys);
        let c = p.add("C", 22050, vec![300; 10], 60, Family::Keys);
        let mut shared = p.patches[b].clone();
        shared.name = "Shared".into();
        p.patches.push(shared);
        p.patches[a].keymap.insert(63, b);
        for id in [b, c, b] {
            p.track("Part", id);
        }
        p.tracks[1].notes.push(Note {
            pitch_curve: None,
            articulation: None,
            at: 0.,
            len: 1.,
            key: 60,
            strength: 90. / 127.,
            patch: Some(b),
        });
        p.remove_patch(b, c);
        assert!(p.tracks.iter().all(|t| t.patch == 1));
        assert_eq!(p.tracks[1].notes[0].patch, Some(1));
        assert_eq!(p.voice(a, 63).2.pcm[0], 300. / 32768.);
        assert_eq!(p.samples[p.patches[2].sample].pcm[0], 200. / 32768.);
        p.replace_sample(2, Sample::from_i16(44100, vec![400; 17]));
        assert_eq!(p.samples.len(), 3);
        assert_eq!(p.patches[2].points, [0, 5, 11, 17]);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("shared.amm");
        p.save(&path).unwrap();
        let saved = Project::open(&path).unwrap();
        assert_eq!(saved.voice(2, 60).2.pcm[0], 400. / 32768.);
        assert_eq!(
            saved.voice(saved.tracks[0].patch, 60).2.pcm[0],
            300. / 32768.
        );
        assert_eq!(saved.tracks[1].notes[0].patch, Some(1));
    }
}

#[cfg(test)]
mod strength_tests {
    use super::*;
    #[test]
    fn strength_is_required_and_preserves_fractional_values() {
        let mut n = serde_json::json!({"at":0,"len":1,"key":60,"vel":1});
        assert!(serde_json::from_value::<Note>(n.clone()).is_err());
        for value in [0., 0.800123, 1.] {
            n["strength"] = serde_json::json!(value);
            assert_eq!(
                serde_json::from_value::<Note>(n.clone()).unwrap().strength,
                value
            );
        }
    }
}
