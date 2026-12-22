//! 발음 중인 보이스의 위치와 엔벌로프를 유지하며 출력 프레임을 만든다.
//! 같은 채널의 보이스끼리도 시작·해제 시각이 다르다. 보이스별 처리를 마친 뒤 채널 효과를 적용한다.

use crate::project::{MixParameter, Patch, PlayMode, Sample};
use crate::spatial::{Layout, gains};
use std::sync::Arc;
mod section;
mod soundfont;
use soundfont::{Effects, Modulation};
pub const MASTER_HEADROOM: f32 = 0.85;
/// 1개의 발음에 필요한 데이터는 크다. 발음 명령만 따로 할당해
/// 고빈도 제어·해제 명령과 앙상블 큐가 악기 크기만큼 공간을 차지하지 않게 한다.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct NoteOn {
    pub member: Option<Box<crate::ensemble::Member>>,
    pub identity: (usize, u8),
    pub articulation: Option<crate::tracker::Articulation>,
    pub pitch_curve: Option<crate::pitch::Curve>,
    pub id: u64,
    pub channel: Option<usize>,
    pub patch_id: usize,
    #[serde(with = "checkpoint::release_patch")]
    pub patch: Patch,
    pub sample: Sample,
    pub key: u8,
    pub velocity: f32,
}
#[test]
fn sound_queue_slots_stay_compact() {
    assert!(std::mem::size_of::<Sound>() <= 64);
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub enum Sound {
    Section(Vec<Sound>),
    #[serde(skip)]
    StageLevel(usize, [f32; 2]),
    #[serde(skip)]
    StageExit(usize, usize, crate::spatial::Easing, bool),
    #[serde(skip)]
    StageClock(usize, f64),
    On(Box<NoteOn>),
    Off(u64),
    Tempo(f64),
    Metronome(Option<crate::metronome::Meter>, f64),
    /// 첫 음의 모든 레이어와 첫 클릭을 같은 출력 프레임에서 시작한다.
    AlignMetronome(f64, Vec<Sound>),
    Clear,
    ClearScheduled,
    Effects(Box<Rack>),
    UpdateEffects(Box<Rack>),
    EffectClock(f64, f64),
    MasterVolume(u8),
    ChannelLevels(Vec<f32>),
    ChannelPositions(Vec<Option<[f32; 3]>>),
    AnimatedPosition {
        track: usize,
        position: [f32; 3],
    },
    ClearAnimatedPositions,
    MixState(Vec<ChannelMix>),
    // 매 보간 스텝마다 대상 한 개짜리 Vec을 새로 할당하지 않는다.
    Automated {
        track: usize,
        parameter: MixParameter,
        percent: f32,
    },
    Mix {
        tracks: Vec<usize>,
        parameter: MixParameter,
        percent: f32,
    },
    /// Preview only. Swap aligned PCM buffers on each forward loop boundary.
    #[serde(skip)]
    Alternate(Box<NoteOn>, Arc<crate::pcm::Pcm>),
    /// Preview an aligned sequence of takes, switching at absolute source frames.
    #[serde(skip)]
    Sequence(Box<NoteOn>, Vec<(usize, Arc<crate::pcm::Pcm>)>),
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChannelMix {
    #[serde(with = "wide")]
    cc: [u8; 128],
    #[serde(with = "wide")]
    key_pressure: [u8; 128],
    bend_range: f32,
    volume: f32,
    pressure: f32,
    wheel: f32,
    brightness: f32,
    bend: f32,
    expression: f32,
    dynamics: f32,
    note_volume: Option<f32>,
    pan: f32,
}
impl Default for ChannelMix {
    fn default() -> Self {
        Self {
            cc: {
                let mut cc = [0; 128];
                cc[100] = 127;
                cc[101] = 127;
                cc
            },
            key_pressure: [0; 128],
            bend_range: 2.,
            pressure: 0.,
            wheel: 0.,
            brightness: 0.5,
            bend: 0.5,
            volume: 1.,
            expression: 1.,
            dynamics: 0.8,
            note_volume: None,
            pan: 0.5,
        }
    }
}
impl ChannelMix {
    fn modulation(&self, source: crate::tone::ModSource, velocity: f32) -> f32 {
        use crate::tone::ModSource::*;
        match source {
            Wheel => self.wheel,
            Brightness => self.brightness,
            Dynamics => self.dynamics,
            Expression => self.expression,
            Pressure => self.pressure,
            Velocity => velocity,
        }
    }
    // 페이더 계산에는 MIDI CC·키별 압력 배열이 필요 없다. 새 음과 유지 중인
    // 음의 공통 경로에서 필요한 값만 읽어 오디오 스레드의 복사를 줄인다.
    fn fader(&self, soundfont: bool) -> Fader {
        Fader {
            expression: if soundfont { 1. } else { self.expression },
            volume: if soundfont {
                self.volume.max(1.)
            } else {
                self.volume
            },
            pan: if soundfont { 0.5 } else { self.pan },
            note_volume: self.note_volume,
        }
    }
    pub fn set(&mut self, parameter: MixParameter, percent: f32) {
        let value = percent / 100.;
        match parameter {
            MixParameter::Volume => self.volume = value,
            MixParameter::NoteVolume => self.note_volume = Some(value),
            MixParameter::Pressure => self.pressure = value,
            MixParameter::Bend => self.bend = value,
            MixParameter::Wheel => self.wheel = value,
            MixParameter::Brightness => self.brightness = value,
            MixParameter::Pan => self.pan = value,
            MixParameter::Expression => self.expression = value,
            MixParameter::Dynamics => self.dynamics = value,
            MixParameter::MidiCc(n) if n < 128 => {
                let byte = (value.clamp(0., 1.) * 127.).round() as u8;
                self.cc[n as usize] = byte;
                if self.cc[100] == 0 && self.cc[101] == 0 {
                    if n == 6 {
                        self.bend_range = f32::from(byte) + self.bend_range.fract();
                    }
                    if n == 38 {
                        self.bend_range = self.bend_range.floor() + f32::from(byte.min(99)) / 100.;
                    }
                }
            }
            MixParameter::KeyPressure(n) if n < 128 => {
                self.key_pressure[n as usize] = (value.clamp(0., 1.) * 127.).round() as u8
            }
            MixParameter::Pedal => self.cc[64] = (value.clamp(0., 1.) * 127.).round() as u8,
            _ => {}
        }
    }
}
// Progress is measured in output frames, including when the scheduler splits
// a callback at a note, controller, or tempo event.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(bound(
    serialize = "[f32; N]: serde::Serialize",
    deserialize = "[f32; N]: serde::Deserialize<'de>"
))]
struct GainRamp<const N: usize> {
    current: [f32; N],
    target: [f32; N],
    step: [f32; N],
    remaining: usize,
}
impl<const N: usize> GainRamp<N> {
    fn new(value: [f32; N]) -> Self {
        Self {
            current: value,
            target: value,
            step: [0.; N],
            remaining: 0,
        }
    }
    fn set(&mut self, target: [f32; N], frames: usize) {
        if self.target == target {
            return;
        }
        self.target = target;
        self.remaining = frames.max(1);
        self.step = std::array::from_fn(|i| (target[i] - self.current[i]) / self.remaining as f32);
    }
    fn advance(&mut self, frames: usize) -> [f32; N] {
        if self.remaining > 0 {
            if frames >= self.remaining {
                self.current = self.target;
                self.remaining = 0;
            } else {
                for (value, step) in self.current.iter_mut().zip(self.step) {
                    *value += step * frames as f32;
                }
                self.remaining -= frames;
            }
        }
        self.current
    }
}
fn tracker_ramp_frames(rate: f32, rising: bool) -> usize {
    (rate * if rising { 0.000363 } else { 0.000952 })
        .round()
        .max(1.) as usize
}

#[derive(serde::Serialize, serde::Deserialize)]
struct MixedVoice {
    identity: (usize, u8),
    sample_id: usize,
    voice: Voice,
    channel: Option<usize>,
    gain: GainRamp<8>,
    part: Option<Box<section::Part>>,
    #[serde(skip)]
    exit: Option<(usize, usize, crate::spatial::Easing, bool)>,
    finished: bool,
}

impl MixedVoice {
    fn check_duplicate(&mut self, input_key: u8, sample_id: usize) {
        use crate::tracker::Duplicate;
        if let Some(t) = &mut self.voice.tracker
            && let Some((kind, action)) = t.instrument.duplicate
        {
            let matches = match kind {
                Duplicate::Note => self.identity.1 == input_key,
                Duplicate::Sample => self.sample_id == sample_id,
                Duplicate::Instrument => true,
            };
            if matches {
                t.apply_end(action);
                if t.released && self.voice.sample_loops.is_some_and(|l| l.sustain.is_some()) {
                    self.voice.reverse = false;
                }
            }
        }
    }
}

// Faders and tracker registers are independent. Audition uses the sample default.
fn dynamic_gain(range: Option<[f32; 3]>, value: f32) -> f32 {
    let Some([low, peak, high]) = range else {
        return 1.;
    };
    if value == peak {
        return 1.;
    }
    if value <= low || value >= high {
        return 0.;
    }
    if value < peak {
        (value - low) / (peak - low)
    } else {
        (high - value) / (high - peak)
    }
}
struct Fader {
    expression: f32,
    volume: f32,
    pan: f32,
    note_volume: Option<f32>,
}

fn stage_balance(levels: &[[f32; 2]], channel: Option<usize>, input: [f32; 2]) -> [f32; 2] {
    if let Some(scale) = channel.and_then(|i| levels.get(i)) {
        [input[0] * scale[0], input[1] * scale[1]]
    } else {
        input
    }
}
fn channel_gain(
    levels: &[f32],
    channel: Option<usize>,
    state: Fader,
    default: f32,
    stereo: bool,
    linear_pan: bool,
) -> [f32; 2] {
    let fader = channel.and_then(|i| levels.get(i)).copied().unwrap_or(1.);
    let gain = fader * state.expression * state.volume * state.note_volume.unwrap_or(default);
    if !stereo {
        return [gain; 2];
    }
    if linear_pan {
        return [gain * (1. - state.pan), gain * state.pan];
    }
    [
        gain * (2. - 2. * state.pan).min(1.),
        gain * (2. * state.pan).min(1.),
    ]
}
/// 키를 놓는 순간 이미 섞이던 파형을 짧게 걷어 내어 재생 경로가 바뀌어도 연속성을 지킨다.
#[derive(serde::Serialize, serde::Deserialize)]
struct ExitBlend {
    start: f64,
    alternate: f64,
    length: f64,
    weight: f32,
}

struct Sequence {
    cues: Vec<(usize, Arc<crate::pcm::Pcm>)>,
    index: usize,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Voice {
    osc: Option<crate::synth::Oscillator>,
    clip: Option<crate::project::ClipEnvelope>,
    macro_fx: Option<crate::tone::MacroFx>,
    low: [f32; 2],
    low_alpha: f32,
    tracker: Option<crate::tracker::Voice>,
    tick_step: f64,
    detune: f32,
    pitch: Option<crate::pitch::Motion>,
    sample_loops: Option<crate::tracker::SampleLoops>,
    reverse: bool,
    wrapped: Option<crate::resample::LoopWindow>,
    tracker_gain: GainRamp<1>,
    tone: Option<crate::tone::Tone>,
    sf: Option<crate::tone::SoundFontVoice>,
    base_envelope: (f32, f32, Option<crate::tone::Tone>),
    sf_dirty: bool,
    sf_mod: Modulation,
    root: u8,
    choke: Option<(u32, u32)>,
    key: u8,
    sf_gain: [f32; 2],
    sends: [f32; 2],
    filter: crate::tone::LowPass,
    it_filter: crate::tracker::Filter,
    rate: f32,
    mix: ChannelMix,
    stride: f64,
    velocity: f32,
    default_level: f32,
    id: u64,
    patch: usize,
    frame: usize,
    #[serde(skip)]
    pcm: Arc<crate::pcm::Pcm>,
    #[serde(skip)]
    alternate: Option<Arc<crate::pcm::Pcm>>,
    #[serde(skip)]
    sequence: Option<Box<Sequence>>,
    dynamic: Option<[f32; 3]>,
    crossfade: usize,
    channels: usize,
    reader: crate::resample::Reader,
    points: [usize; 4],
    pos: f64,
    step: f64,
    gain: f32,
    mode: PlayMode,
    age: u32,
    attack: u32,
    fade: bool,
    release: u32,
    off: Option<u32>,
    exit_at: Option<usize>,
    exit_blend: Option<ExitBlend>,
}
impl Voice {
    fn start(id: u64, patch: usize, p: Patch, s: Sample, k: u8, v: f32, rate: f32) -> Self {
        let semitones = i16::from(k) - i16::from(p.root);
        let hz = match p.tracker.as_ref().and_then(|t| t.period_mode) {
            Some(mode) => mode.frequency(s.rate, mode.period(s.rate, semitones)),
            None => f64::from(s.rate) * 2f64.powf(f64::from(semitones) / 12.),
        };
        let step = hz / f64::from(rate);
        let fade = p.fades_on_release();
        let gain = if p.soundfont.is_some() {
            p.gain
        } else {
            v.clamp(0., 1.).sqrt() * p.gain
        };
        Self {
            osc: p
                .synth
                .map(|synth| crate::synth::Oscillator::new(synth, p.root, s.rate)),
            clip: p.clip,
            tracker: p.tracker.clone().map(crate::tracker::Voice::new),
            sample_loops: p.sample_loops,
            reverse: false,
            wrapped: None,
            tracker_gain: GainRamp::new([0.]),
            detune: 0.,
            tick_step: 48. / f64::from(rate),
            pitch: None,
            base_envelope: (p.attack, p.release, p.tone),
            choke: None,
            sf_dirty: true,
            sf_mod: Modulation::default(),
            root: p.root,
            sf: p.soundfont,
            key: k,
            sf_gain: [1.; 2],
            sends: [0.; 2],
            tone: p.tone,
            macro_fx: p.macro_fx,
            low: [0.; 2],
            low_alpha: 1. - (-std::f32::consts::TAU * 1800. / rate).exp(),
            filter: Default::default(),
            it_filter: Default::default(),
            rate,
            mix: Default::default(),
            stride: step,
            velocity: v,
            channels: usize::from(s.channels),
            reader: crate::resample::Reader::new(step),
            default_level: p.default_level,
            fade,
            id,
            patch,
            frame: p.points[0],
            pcm: s.pcm,
            alternate: None,
            sequence: None,
            dynamic: p.dynamic,
            crossfade: p.crossfade.min((p.points[2] - p.points[1]) / 2),
            points: p.points,
            pos: p.points[0] as f64,
            step,
            gain,
            mode: p.mode,
            age: 0,
            attack: (rate * p.attack) as u32,
            release: (rate * p.release) as u32,
            off: None,
            exit_at: None,
            exit_blend: None,
        }
    }
    fn off(&mut self) {
        if let Some(tracker) = &mut self.tracker {
            tracker.end();
            if tracker.released && self.sample_loops.is_some_and(|l| l.sustain.is_some()) {
                self.reverse = false;
            }
            return;
        }
        if self.off.is_some()
            || self.exit_at.is_some()
            || (self.mode == PlayMode::OneShot && !self.fade)
        {
            return;
        }
        let [_, a, b, end] = self.points;
        if self.mode == PlayMode::Loop && self.sf.is_none() && a < b && (b < end || !self.fade) {
            // 마지막으로 실제 출력한 프레임으로 판단한다. 음정에 따라 다음 위치는 경계를 넘을 수 있다.
            let before_loop = self.wrapped.is_none() && self.frame < a;
            self.exit_at = Some(if before_loop { a } else { b });
            let overlap_start = (b - self.crossfade) as f64;
            if !before_loop && self.crossfade > 0 && self.frame >= b - self.crossfade {
                let offset = self.pos - overlap_start;
                self.exit_blend = Some(ExitBlend {
                    start: self.pos,
                    alternate: a as f64 + offset,
                    length: self.crossfade as f64,
                    weight: (offset / self.crossfade as f64).clamp(0., 1.) as f32,
                });
            }
        } else {
            // 사운드폰트에서 가져온 릴리스와 꼬리 없는 페이드 루프는 기존 게이트 동작을 유지한다.
            if self.sf.is_some() && self.mode == PlayMode::Loop && (b < end || !self.fade) {
                self.pos = b as f64;
            }
            self.off = Some(0);
        }
    }
    fn enter_release_tail(&mut self) {
        let Some(boundary) = self.exit_at else { return };
        if self.pos < boundary as f64 {
            return;
        }
        let [_, a, b, _] = self.points;
        if boundary == a {
            // 반복 구간에 들어가기 전 놓은 음은 어택을 마친 뒤 꼬리로 건너간다.
            self.pos += (b - a) as f64;
            if self.crossfade > 0 {
                self.exit_blend = Some(ExitBlend {
                    start: b as f64,
                    alternate: a as f64,
                    length: self.crossfade as f64,
                    weight: 1.,
                });
            }
        }
        self.exit_at = None;
        self.off = Some(0);
    }
    fn update_modulation(&mut self) {
        let time = self.age as f32 / self.rate;
        let mut cents =
            (self.mix.bend - 0.5) * 400. + self.tracker.as_ref().map_or(0., |t| t.cents);
        let update_sf = self.sf_dirty || self.sf_mod.moving;
        if let Some(sf) = &self.sf
            && update_sf
        {
            self.sf_mod = Modulation::evaluate(
                sf,
                self.key,
                self.velocity,
                &self.mix,
                time,
                self.off.map(|n| n as f32 / self.rate),
            );
            self.sf_dirty = false;
        }
        let sf = self.sf.as_ref().map(|_| &self.sf_mod);
        if let Some(m) = sf.filter(|_| update_sf) {
            self.sends = m.sends;
            let e = m.envelope;
            if let Some(mut tone) = self.base_envelope.2 {
                let scale = |tc: f32| (tc.clamp(-16000., 16000.) / 1200.).exp2();
                tone.delay *= scale(e[0]);
                tone.hold *= scale(e[2] + e[6] * (60. - f32::from(self.key)));
                tone.decay *= scale(e[3] + e[7] * (60. - f32::from(self.key)));
                tone.sustain = (tone.sustain * 10f32.powf(-e[4] / 200.)).clamp(0., 1.);
                self.attack = (self.rate * self.base_envelope.0 * scale(e[1])) as u32;
                if self.off.is_none() {
                    self.release = (self.rate * self.base_envelope.1 * scale(e[5])) as u32;
                }
                self.tone = Some(tone);
            }
            let gain = 10f32.powf(-m.attenuation.clamp(0., 1440.) / 200.);
            let pan = (m.pan / 500.).clamp(-1., 1.);
            let (right, left) = ((pan + 1.) * std::f32::consts::FRAC_PI_4).sin_cos();
            self.sf_gain = [gain * left, gain * right];
        }
        if let Some(m) = sf {
            cents = (m.pitch + m.scale_delta * (f32::from(self.key) - f32::from(self.root)))
                .clamp(-16000., 16000.);
        }
        if let Some(t) = self.tone {
            let vibrato = t.vibrato_cents * self.mix.modulation(t.vibrato_source, self.velocity);
            if vibrato != 0. {
                cents += vibrato * (std::f32::consts::TAU * t.vibrato_hz * time).sin();
            }
            if t.cutoff_hz > 0. {
                let sweep = if t.sweep_seconds > 0. {
                    (1. - time / t.sweep_seconds).max(0.)
                } else {
                    0.
                };
                let octaves = t.sweep_octaves * sweep
                    + t.brightness_octaves
                        * (self.mix.modulation(t.brightness_source, self.velocity) * 2. - 1.);
                self.filter.tune(
                    t.cutoff_hz
                        * (octaves + sf.as_ref().map_or(0., |m| m.cutoff / 1200.))
                            .clamp(-16., 16.)
                            .exp2(),
                    (t.q * 10f32.powf(
                        sf.as_ref()
                            .map_or(0., |m| m.resonance.clamp(-960., 960.) / 200.),
                    ))
                    .clamp(
                        if sf.is_some() {
                            std::f32::consts::FRAC_1_SQRT_2
                        } else {
                            0.1
                        },
                        12.,
                    ),
                    self.rate,
                );
            }
        }
        // 기존 음원, 보이스, 포락선과 필터를 그대로 두고 재생 속도에만 더한다.
        if let Some(pitch) = &self.pitch {
            cents += pitch.cents();
        }
        cents += self.detune;
        let stride = if cents == 0. {
            self.step
        } else {
            self.step * (cents as f64 / 1200.).exp2()
        };
        if stride != self.stride {
            self.reader = crate::resample::Reader::new(stride);
            self.stride = stride;
        }
    }
    fn loop_window(&self) -> Option<crate::resample::LoopWindow> {
        use crate::resample::LoopWindow;
        let [start, a, b, end] = self.points;
        if let Some(loops) = self.sample_loops
            && self.tracker.as_ref().is_some_and(|t| !t.released)
            && let Some([lo, hi]) = loops.sustain_range(start, end)
        {
            return Some(LoopWindow {
                start: lo,
                end: hi,
                reflected: loops.sustain_ping_pong,
            });
        }
        let active = self.exit_at.is_none() && (self.off.is_none() || (self.fade && b == end));
        (self.mode == PlayMode::Loop && active && b > a).then(|| LoopWindow {
            start: a,
            end: b,
            reflected: self.sample_loops.is_some_and(|s| s.normal_ping_pong),
        })
    }
    fn wrap_loop(&mut self) -> Option<crate::resample::LoopWindow> {
        let window = self.loop_window();
        if self.wrapped != window {
            self.wrapped = None;
        }
        let w = window?;
        let (lo, hi) = (w.start, w.end);
        if w.reflected && hi - lo > 1 {
            let width = (hi - lo - 1) as f64;
            if self.pos > (hi - 1) as f64 || (self.reverse && self.pos < lo as f64) {
                let phase = (if self.reverse {
                    lo as f64 - self.pos
                } else {
                    self.pos - lo as f64
                })
                .rem_euclid(2. * width);
                self.reverse = phase >= width;
                self.pos = lo as f64
                    + if self.reverse {
                        2. * width - phase
                    } else {
                        phase
                    };
                self.wrapped = window;
            }
        } else if self.pos >= hi as f64 {
            if let Some(next) = &mut self.alternate {
                std::mem::swap(&mut self.pcm, next);
            }
            let head = lo
                + if self.sample_loops.is_none() {
                    self.crossfade
                } else {
                    0
                };
            self.pos = head as f64 + (self.pos - hi as f64) % (hi - head) as f64;
            self.wrapped = window;
        }
        window
    }
    fn advance_tracker_gain(&mut self, level: Option<f32>, frames: usize) -> Option<f32> {
        let target = level.unwrap_or(0.);
        if level.is_none() && self.tracker_gain.current == [0.] {
            return None;
        }
        if self.tracker_gain.target != [target] {
            let previous = self.tracker_gain.current[0];
            let length = if previous == 0. || target == 0. {
                tracker_ramp_frames(self.rate, target > previous)
            } else {
                (1. / self.tick_step).round().clamp(1., 4096.) as usize
            };
            self.tracker_gain.set([target], length);
        }
        Some(self.tracker_gain.advance(frames)[0])
    }
    fn skip(&mut self, mut frames: usize) -> bool {
        if self.osc.is_some()
            || self.pitch.is_some()
            || self.tone.is_some()
            || self.tracker.as_ref().is_none_or(|t| {
                !t.note.retrigger.is_empty()
                    || t.instrument.filter_env.is_some()
                    || t.instrument.filter.is_some()
            })
        {
            return (0..frames).all(|_| self.next().is_some());
        }
        // Between a tick and a modulation update, sample position is affine.
        while frames > 0 {
            self.wrap_loop();
            if self.pos >= self.points[3] as f64 {
                return false;
            }
            let tracker = self.tracker.as_mut().unwrap();
            let count = frames
                .min(16 - (self.age % 16) as usize)
                .min(tracker.frames_before_tick(self.tick_step).max(1));
            let level = tracker.advance(self.tick_step * count as f64);
            if self.advance_tracker_gain(level, count).is_none() {
                return false;
            }
            if self.age.is_multiple_of(16) {
                self.update_modulation();
            }
            self.frame = self.pos as usize;
            self.pos += if self.reverse {
                -self.stride
            } else {
                self.stride
            } * count as f64;
            self.age = self.age.saturating_add(count as u32);
            frames -= count;
        }
        true
    }
    fn next(&mut self) -> Option<[f32; 2]> {
        if self.age == 0 && self.sf.is_some() {
            self.update_modulation();
            let delta = self.sf_mod.offsets;
            let frames = (self.pcm.len() / self.channels) as i64;
            let shifted = |point: usize, offset: i32| {
                (point as i64 + i64::from(offset)).clamp(0, frames) as usize
            };
            let [start, a, b, end] = self.points;
            let start = shifted(start, delta[0]);
            let end = shifted(end, delta[3]);
            if start >= end {
                return None;
            }
            let a = shifted(a, delta[1]).clamp(start, end);
            let b = shifted(b, delta[2]).clamp(a, end);
            self.points = [start, a, b, end];
            self.pos = start as f64;
            self.crossfade = self.crossfade.min((b - a) / 2);
            if a == b && self.mode == PlayMode::Loop {
                self.mode = PlayMode::Gate;
            }
        }
        let [_, a, b, end] = self.points;
        if let Some(t) = &mut self.tracker
            && std::mem::take(&mut t.restart)
        {
            self.wrapped = None;
            self.pos = self.points[0] as f64;
            self.reverse = false;
        }
        self.enter_release_tail();
        let loop_active = self.wrap_loop();
        let i = self.pos as usize;
        if i >= end {
            return None;
        }
        if let Some(seq) = &mut self.sequence
            && (i < seq.cues[seq.index].0 || seq.cues.get(seq.index + 1).is_some_and(|c| i >= c.0))
        {
            // Handles both forward playback and jumping back to the loop start.
            seq.index = seq.cues.partition_point(|c| c.0 <= i) - 1;
            self.pcm = seq.cues[seq.index].1.clone();
        }
        let (tone, attack, rate) = (self.tone, self.attack, self.rate);
        let envelope = |age: u32| {
            tone.map_or_else(
                || (age as f32 / attack.max(1) as f32).min(1.),
                |tone| tone.amplitude(age as f32 / rate, attack as f32 / rate),
            )
        };
        let mut env = envelope(self.age);
        if let Some(t) = &mut self.tracker {
            let level = t.advance(self.tick_step);
            env *= self.advance_tracker_gain(level, 1)?;
        }
        if let Some(elapsed) = &mut self.off {
            if self.fade {
                if *elapsed >= self.release {
                    return None;
                }
                let age_at_release = self.age.saturating_sub(*elapsed);
                env = envelope(age_at_release) * (1. - *elapsed as f32 / self.release as f32);
            } else if self.mode == PlayMode::Gate {
                return None;
            }
            *elapsed = elapsed.saturating_add(1);
        }
        let mut value = if let Some(osc) = &mut self.osc {
            [osc.next(
                self.stride,
                self.age as f32 / self.rate,
                &self.pcm,
                self.channels,
            ); 2]
        } else if let Some(w) =
            loop_active.filter(|_| self.crossfade == 0 || self.sample_loops.is_some())
        {
            self.reader.loop_frame(
                &self.pcm,
                self.channels,
                self.pos,
                // A preview can begin inside its loop. After wrapping, the
                // initial seek position must not clamp earlier samples.
                self.points[0].min(w.start)..end,
                w,
                self.wrapped.is_some(),
            )
        } else {
            self.reader
                .frame(&self.pcm, self.channels, self.pos, self.points[0], end)
        };
        if self.sample_loops.is_none()
            && loop_active.is_some()
            && self.crossfade > 0
            && i >= b - self.crossfade
            && i < b
        {
            let delta = self.pos - (b - self.crossfade) as f64;
            let next = self.reader.frame(
                &self.pcm,
                self.channels,
                a as f64 + delta,
                self.points[0],
                end,
            );
            let t = (delta / self.crossfade as f64) as f32;
            for side in 0..2 {
                value[side] += t * (next[side] - value[side]);
            }
        }
        if let Some(blend) = &self.exit_blend {
            let offset = self.pos - blend.start;
            if offset < blend.length {
                let other = self.reader.frame(
                    &self.pcm,
                    self.channels,
                    blend.alternate + offset,
                    self.points[0],
                    end,
                );
                let weight = blend.weight * (1. - (offset / blend.length) as f32);
                for side in 0..2 {
                    value[side] += weight * (other[side] - value[side]);
                }
            } else {
                self.exit_blend = None;
            }
        }
        self.frame = i;
        // Control-rate coefficient updates avoid per-sample trigonometry.
        if self.age.is_multiple_of(16) && (self.age != 0 || self.sf.is_none()) {
            self.update_modulation();
        }
        if self.tone.is_some_and(|t| t.cutoff_hz > 0.) {
            value = self.filter.process(value);
        }
        if let Some(t) = &self.tracker
            && (t.instrument.filter_env.is_some() || t.instrument.filter.is_some())
        {
            let modifier = if t.instrument.filter_env.is_some() {
                t.filter_value
            } else {
                32.
            };
            value = self.it_filter.process(
                value,
                t.instrument.filter.unwrap_or([127, 0]),
                modifier,
                self.rate,
            );
        }
        if let Some(fx) = self.macro_fx {
            value = fx.process(
                value,
                &mut self.low,
                self.low_alpha,
                self.mix.modulation(fx.source, self.velocity),
            );
        }
        if let Some((remaining, total)) = &mut self.choke {
            if *remaining == 0 {
                return None;
            }
            env *= *remaining as f32 / *total as f32;
            *remaining -= 1;
        }
        if let Some(clip) = self.clip {
            env *= clip.level(
                self.pos - self.points[0] as f64,
                self.points[3] - self.points[0],
            );
        }
        self.pos += if self.reverse {
            -self.stride
        } else {
            self.stride
        };
        self.age = self.age.saturating_add(1);
        if let Some(pitch) = &mut self.pitch
            && pitch.advance(self.tick_step / 24.)
            && !self.age.is_multiple_of(16)
        {
            self.update_modulation();
        }
        Some([
            value[0] * env * self.gain * self.sf_gain[0],
            value[1] * env * self.gain * self.sf_gain[1],
        ])
    }
}
#[derive(Clone, Copy)]
pub struct Cursor {
    pub voice: u64,
    pub patch: usize,
    pub sample_identity: usize,
    pub frame: usize,
}

mod checkpoint;
mod parallel;
use checkpoint::wide;
pub(crate) use parallel::BLOCK;
pub use parallel::RenderMode;
mod budget;
use crate::fx::Rack;
pub use budget::{VoicePolicy, VoiceStats};

/// 뮤지션의 임시 미리듣기 슬롯. 플레이어·내보내기에는 연결하지 않는다.
/// 구현은 오디오 콜백에서 대기하거나 플러그인 코드를 직접 호출하지 않는다.
pub trait Preview: Send {
    fn track(&self) -> usize;
    fn on(&mut self, id: u64, key: u8, velocity: f32);
    fn off(&mut self, id: u64);
    fn reset(&mut self);
    fn frame(&mut self, stereo: &mut [f32], gain: f32);
}
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Mixer {
    #[serde(skip)]
    preview: Vec<Box<dyn Preview>>,
    #[serde(skip)]
    worker: parallel::Pool,
    #[serde(skip)]
    budget: budget::Budget,
    #[serde(skip, default = "Mixer::auto_mode")]
    pub render_mode: RenderMode,
    pub(crate) pre_master: bool,
    tempo: f64,
    #[serde(skip, default = "Mixer::silent_click")]
    metronome: crate::metronome::Metronome,
    rate: f32,
    channels: usize,
    layout: Layout,
    positions: Vec<Option<[f32; 3]>>,
    animated_positions: Vec<Option<[f32; 3]>>,
    position_overrides: Vec<Option<[f32; 3]>>,
    pub(crate) rack: Option<Box<Rack>>,
    effects: Effects,
    bass: f32,
    bass_alpha: f32,
    master: GainRamp<1>,
    limiter: crate::limiter::PeakLimiter,
    voices: Vec<MixedVoice>,
    levels: Vec<f32>,
    #[serde(skip)]
    pub(crate) stage_levels: Vec<[f32; 2]>,
    mix: Vec<ChannelMix>,
}
impl Mixer {
    pub fn preview(&mut self, preview: Option<Box<dyn Preview>>) {
        self.preview.clear();
        self.preview.extend(preview);
    }
    pub fn preview_slots(&mut self) -> &mut Vec<Box<dyn Preview>> {
        &mut self.preview
    }
    pub fn new(rate: u32, channels: usize) -> Self {
        crate::resample::prepare();
        Self {
            preview: Vec::new(),
            worker: parallel::Pool::new(),
            budget: Default::default(),
            render_mode: RenderMode::Auto,
            pre_master: false,
            rate: rate as f32,
            channels,
            tempo: 120.,
            metronome: crate::metronome::Metronome::new(rate),
            layout: Layout::Stereo,
            positions: vec![],
            animated_positions: vec![],
            position_overrides: vec![],
            rack: None,
            effects: Effects::new(rate),
            bass: 0.,
            bass_alpha: 1. - (-std::f32::consts::TAU * 120. / rate as f32).exp(),
            master: GainRamp::new([1.]),
            limiter: crate::limiter::PeakLimiter::new(rate),
            voices: Vec::new(),
            levels: vec![],
            stage_levels: Vec::new(),
            mix: vec![],
        }
    }
    pub(crate) fn set_effects_for_layout(
        &mut self,
        project: &crate::project::Project,
        layout: Layout,
    ) {
        let mut rack = Rack::new(project, self.rate as u32, layout);
        if let Some(old) = self.rack.as_ref() {
            rack.copy_automation(old);
        }
        self.rack = Some(Box::new(rack));
    }
    pub(crate) fn reconfigure(
        &mut self,
        project: &crate::project::Project,
        rate: u32,
        layout: Layout,
    ) {
        let mut next = Self::with_output(rate, layout);
        next.render_mode = self.render_mode;
        next.pre_master = self.pre_master;
        next.set_voice_policy(self.budget.policy);
        next.position_overrides = std::mem::take(&mut self.position_overrides);
        next.configure(layout, project.tracks.iter().map(|t| t.position).collect());
        let monitor = self
            .rack
            .as_ref()
            .map(|rack| rack.monitor.clone())
            .unwrap_or_default();
        next.rack = Some(Box::new(Rack::monitored(project, rate, layout, monitor)));
        next.apply([Sound::ChannelLevels(project.channel_levels())]);
        *self = next;
    }
    pub fn with_output(rate: u32, layout: Layout) -> Self {
        let mut mixer = Self::new(rate, layout.channels());
        mixer.layout = layout;
        mixer
    }
    pub(crate) fn configure(&mut self, layout: Layout, positions: Vec<Option<[f32; 3]>>) {
        self.layout = layout;
        self.channels = layout.channels();
        self.positions = positions;
        self.bass = 0.;
        self.update_gains();
    }
    pub(crate) fn set_position(&mut self, track: usize, position: Option<[f32; 3]>) {
        self.positions[track] = position;
        self.refresh_gains(false);
    }
    pub(crate) fn set_position_override(&mut self, track: usize, position: Option<[f32; 3]>) {
        if self.position_overrides.len() <= track {
            self.position_overrides.resize(track + 1, None);
        }
        self.position_overrides[track] = position;
        self.refresh_gains(false);
    }
    pub(crate) fn position_override(&self, track: usize) -> Option<[f32; 3]> {
        self.position_overrides.get(track).copied().flatten()
    }
    fn update_gains(&mut self) {
        self.refresh_gains(true);
    }
    fn refresh_gains(&mut self, refresh_mix: bool) {
        for v in &mut self.voices {
            if v.exit.is_some() {
                continue;
            }
            let mut state = v
                .channel
                .and_then(|i| self.mix.get(i))
                .copied()
                .unwrap_or_default();
            if v.voice.tracker.as_ref().is_some_and(|t| t.detached) {
                state.note_volume = v.voice.mix.note_volume;
                state.pan = v.voice.mix.pan;
            }
            if refresh_mix {
                v.voice.sf_dirty = true;
                v.voice.mix = state;
            }
            let stereo = channel_gain(
                &self.levels,
                v.channel,
                state.fader(v.voice.sf.is_some()),
                v.voice.default_level,
                self.channels >= 2,
                v.voice.tracker.is_some(),
            );
            let dynamic = dynamic_gain(v.voice.dynamic, state.dynamics);
            let stereo = stage_balance(&self.stage_levels, v.channel, stereo);
            let stereo = stereo.map(|s| s * dynamic);
            let center = position_for(
                v.channel,
                &self.position_overrides,
                &self.animated_positions,
                &self.positions,
            );
            let target = if let Some(part) = &mut v.part {
                part.place(self.layout, center, stereo)
            } else {
                gains(self.layout, center, stereo)
            };
            let frames = if v.voice.tracker.is_some() {
                tracker_ramp_frames(
                    self.rate,
                    target.iter().sum::<f32>() > v.gain.current.iter().sum(),
                )
            } else {
                (self.rate * 0.005).round() as usize
            };
            v.gain.set(target, frames);
        }
    }
    pub(crate) fn take_song_state(&mut self, song: &mut Mixer) {
        self.voices.retain(|v| v.voice.id < 1 << 60);
        for slot in &mut self.preview {
            for v in &song.voices {
                if v.part.as_ref().is_none_or(|p| p.seat() == 0) && v.channel == Some(slot.track())
                {
                    slot.on(v.voice.id, v.identity.1, v.voice.velocity);
                }
            }
        }
        self.voices.append(&mut song.voices);
        self.enforce_limit();
        std::mem::swap(&mut self.rack, &mut song.rack);
        std::mem::swap(&mut self.effects, &mut song.effects);
        std::mem::swap(&mut self.animated_positions, &mut song.animated_positions);
        self.stage_levels = std::mem::take(&mut song.stage_levels);
        self.mix = std::mem::take(&mut song.mix);
        self.tempo = song.tempo;
        self.metronome.set_tempo(self.tempo);
        self.update_gains();
    }
    pub(crate) fn initial_volume(&mut self, percent: u8) {
        self.master = GainRamp::new([f32::from(percent) / 100.]);
    }
    pub fn has_voices(&self) -> bool {
        !self.voices.is_empty()
            || self.effects.remaining > 0
            || self.rack.as_ref().is_some_and(|r| r.ringing())
    }
    pub fn metronome_pulse(&self) -> Option<(u8, f32)> {
        self.metronome.pulse()
    }

    pub fn cursors(&self) -> impl Iterator<Item = Cursor> + '_ {
        self.voices.iter().map(|v| Cursor {
            voice: v.voice.id,
            patch: v.voice.patch,
            sample_identity: Arc::as_ptr(&v.voice.pcm) as usize,
            frame: v.voice.frame,
        })
    }
    pub fn apply(&mut self, commands: impl IntoIterator<Item = Sound>) {
        let mut gains_changed = false;
        let mut placement_changed = false;
        for cmd in commands {
            match cmd {
                Sound::StageLevel(i, value) => {
                    if self.stage_levels.len() <= i {
                        self.stage_levels.resize(i + 1, [1.; 2]);
                    }
                    if self.stage_levels[i] != value {
                        self.stage_levels[i] = value;
                        placement_changed = true;
                    }
                }
                Sound::StageClock(i, beat) => {
                    if let Some(rack) = &mut self.rack {
                        rack.clip_clock(i, Some(beat));
                    }
                }
                Sound::StageExit(i, len, curve, equal) => {
                    if let Some(rack) = &mut self.rack {
                        rack.clip_clock(i, None);
                    }
                    for v in &mut self.voices {
                        if v.channel == Some(i) && v.voice.id >= 1 << 60 && v.exit.is_none() {
                            v.exit = Some((len.max(1), 0, curve, equal));
                        }
                    }
                }
                Sound::ChannelPositions(next) => {
                    self.positions = next;
                    placement_changed = true;
                }
                Sound::AnimatedPosition { track, position } => {
                    if self.animated_positions.len() <= track {
                        self.animated_positions.resize(track + 1, None);
                    }
                    self.animated_positions[track] = Some(position);
                    placement_changed |= self.position_override(track).is_none();
                }
                Sound::ClearAnimatedPositions => {
                    placement_changed |= !self.animated_positions.is_empty();
                    self.animated_positions.clear();
                }
                Sound::ChannelLevels(next) => {
                    self.levels = next;
                    gains_changed = true;
                }
                Sound::MixState(next) => {
                    self.mix = next;
                    gains_changed = true;
                }
                Sound::Automated {
                    track,
                    parameter,
                    percent,
                } => {
                    if let Some(state) = self.mix.get_mut(track) {
                        state.set(parameter, percent);
                        gains_changed = true;
                    }
                }
                Sound::Mix {
                    tracks,
                    parameter,
                    percent,
                } => {
                    for track in tracks {
                        if track >= self.mix.len() {
                            self.mix.resize(track + 1, ChannelMix::default());
                        }
                        if let Some(state) = self.mix.get_mut(track) {
                            state.set(parameter, percent);
                            gains_changed = true;
                        }
                    }
                }
                Sound::Metronome(meter, beat) => self.metronome.configure(meter, beat),
                Sound::AlignMetronome(beat, voices) => {
                    self.metronome.align(beat);
                    if !voices.is_empty() {
                        self.apply(voices);
                    }
                }
                Sound::Tempo(v) => {
                    self.tempo = v;
                    self.metronome.set_tempo(v);
                    for m in &mut self.voices {
                        m.voice.tick_step = v * 0.4 / f64::from(self.rate);
                    }
                }
                Sound::MasterVolume(percent) => self.master.set(
                    [f32::from(percent) / 100.],
                    (self.rate * 0.005).round() as usize,
                ),
                Sound::ClearScheduled => {
                    self.stage_levels.clear();
                    for slot in &mut self.preview {
                        slot.reset();
                    }
                    if let Some(rack) = &mut self.rack {
                        rack.clear();
                    }
                    self.effects.clear();
                    self.voices.retain(|v| v.voice.id < 1 << 60);
                }
                Sound::Effects(rack) => self.rack = Some(rack),
                Sound::UpdateEffects(mut rack) => {
                    if let Some(old) = &mut self.rack {
                        rack.inherit(old);
                    }
                    self.rack = Some(rack);
                }
                Sound::EffectClock(beat, tempo) => {
                    if let Some(rack) = &mut self.rack {
                        rack.set_clock(beat, tempo);
                    }
                }
                Sound::Clear => {
                    for slot in &mut self.preview {
                        slot.reset();
                    }
                    if let Some(rack) = &mut self.rack {
                        rack.clear();
                    }
                    self.voices.clear();
                    self.effects.clear();
                    self.stage_levels.clear();
                    self.animated_positions.clear();
                    self.bass = 0.;
                }
                Sound::Section(batch) => self.apply(batch),
                Sound::Off(id) => {
                    for slot in &mut self.preview {
                        slot.off(id);
                    }
                    for active in &mut self.voices {
                        if active.voice.id == id {
                            if active.part.as_mut().is_some_and(|p| p.defer_off()) {
                                continue;
                            }
                            active.voice.off();
                        }
                    }
                }
                Sound::On(_) | Sound::Alternate(..) | Sound::Sequence(..) => {
                    let (note, alternate, sequence) = match cmd {
                        Sound::On(note) => (note, None, None),
                        Sound::Alternate(note, other) => (note, Some(other), None),
                        Sound::Sequence(mut note, cues) => {
                            if !cues.first().is_some_and(|c| c.0 == 0)
                                || !cues.is_sorted_by_key(|c| c.0)
                                || cues.iter().any(|c| c.1.len() != note.sample.pcm.len())
                            {
                                continue;
                            }
                            note.sample.pcm = cues[0].1.clone();
                            (note, None, Some(Box::new(Sequence { cues, index: 0 })))
                        }
                        _ => unreachable!(),
                    };
                    let NoteOn {
                        member,
                        identity,
                        articulation,
                        pitch_curve,
                        id,
                        channel,
                        patch_id,
                        patch,
                        sample,
                        key,
                        velocity,
                    } = *note;
                    if member.as_ref().is_none_or(|m| m.seat == 0) {
                        for slot in self
                            .preview
                            .iter_mut()
                            .filter(|s| channel == Some(s.track()))
                        {
                            slot.on(id, identity.1, velocity);
                        }
                    }
                    let state = channel
                        .and_then(|i| self.mix.get(i))
                        .copied()
                        .unwrap_or_default();
                    let level = channel_gain(
                        &self.levels,
                        channel,
                        state.fader(patch.soundfont.is_some()),
                        patch.default_level,
                        self.channels >= 2,
                        patch.tracker.is_some(),
                    );
                    let dynamic = dynamic_gain(patch.dynamic, state.dynamics);
                    let level = stage_balance(&self.stage_levels, channel, level);
                    let level = level.map(|s| s * dynamic);
                    let mut part = member.map(|m| Box::new(section::Part::new(*m, self.rate)));
                    let center = position_for(
                        channel,
                        &self.position_overrides,
                        &self.animated_positions,
                        &self.positions,
                    );
                    let level = if let Some(p) = &mut part {
                        p.place(self.layout, center, level)
                    } else {
                        gains(self.layout, center, level)
                    };
                    let seat = part.as_ref().map_or(0, |p| p.seat());
                    if !self.budget.admit(&mut self.voices, seat, level == [0.; 8]) {
                        continue;
                    }
                    if let Some(group) = patch
                        .soundfont
                        .as_ref()
                        .map(|s| s.exclusive_class)
                        .filter(|g| *g != 0)
                    {
                        for v in &mut self.voices {
                            if v.channel == channel
                                && v.identity.0 == identity.0
                                && v.voice.id != id
                                && v.voice
                                    .sf
                                    .as_ref()
                                    .is_some_and(|s| s.exclusive_class == group)
                            {
                                let length = (self.rate * 0.01).round().max(1.) as u32;
                                v.voice.choke.get_or_insert((length, length));
                            }
                        }
                    }
                    let sample_id = patch.sample;
                    if patch.tracker.is_some() {
                        for previous in &mut self.voices {
                            if previous.channel == channel
                                && previous.identity.0 == identity.0
                                && previous.voice.id != id
                            {
                                previous.check_duplicate(identity.1, sample_id);
                            }
                        }
                    }
                    let mut voice =
                        Voice::start(id, patch_id, patch, sample, key, velocity, self.rate);
                    voice.sequence = sequence;
                    voice.alternate = alternate.filter(|pcm| pcm.len() == voice.pcm.len());
                    if let Some(current) = &mut voice.tracker
                        && let Some(previous) = self
                            .voices
                            .iter()
                            .rev()
                            .find(|v| v.channel == channel && v.voice.id != id)
                        && previous.identity.0 == identity.0
                        && let Some(t) = &previous.voice.tracker
                    {
                        current.inherit_envelopes(t);
                    }
                    if let (Some(note), Some(tracker)) = (articulation, &mut voice.tracker) {
                        voice.pos = voice.points[0].saturating_add(note.offset) as f64;
                        if voice.pos >= voice.points[3] as f64 {
                            continue;
                        }
                        if let Some(&(0, depth)) = note.vibrato.first() {
                            tracker.cents += depth * 100.;
                        }
                        tracker.note = note;
                    }
                    voice.pitch = pitch_curve.map(crate::pitch::Motion::new);
                    voice.tick_step = self.tempo * 0.4 / f64::from(self.rate);
                    voice.mix = state;
                    self.voices.push(MixedVoice {
                        identity,
                        sample_id,
                        part,
                        finished: false,
                        exit: None,
                        voice,
                        channel,
                        gain: GainRamp::new(level),
                    });
                }
            }
        }
        if gains_changed {
            self.update_gains();
        } else if placement_changed {
            self.refresh_gains(false);
        }
    }
    pub(crate) fn skip_frames(&mut self, frames: usize) {
        if self.rack.as_ref().is_some_and(|r| r.active())
            || self.effects.remaining > 0
            || self
                .voices
                .iter()
                .any(|v| v.voice.sf.is_some() || v.part.is_some())
        {
            self.render_output(frames, |_, _| {});
            return;
        }
        self.voices.retain_mut(|voice| {
            voice.gain.advance(frames);
            voice.voice.skip(frames)
        });
        self.master.advance(frames);
    }
    pub fn render(&mut self, frames: usize, mut emit: impl FnMut(usize, [f32; 2])) {
        self.render_output(frames, |i, frame| {
            emit(i, [frame[0], frame.get(1).copied().unwrap_or(frame[0])])
        });
    }
    pub fn render_output(&mut self, frames: usize, mut emit: impl FnMut(usize, &[f32])) {
        let channels = self.layout.channels();
        let mut scratch = [[0.; 10]; BLOCK];
        for offset in (0..frames).step_by(BLOCK) {
            let count = (frames - offset).min(BLOCK);
            let pcm = &mut scratch[..count];
            pcm.fill([0.; 10]);
            if let Some(rack) = self.rack.as_mut().filter(|r| r.routing()) {
                self.worker.mix(
                    self.render_mode,
                    &mut self.voices,
                    pcm,
                    channels,
                    Some(rack),
                );
                rack.sum_preview(pcm, channels, &mut self.preview, &self.levels);
            } else {
                self.worker
                    .mix(self.render_mode, &mut self.voices, pcm, channels, None);
            }
            for (index, sum) in pcm.iter_mut().enumerate() {
                let wet = self.effects.process(sum[8], sum[9]);
                if channels == 1 {
                    sum[0] += (wet[0] + wet[1]) * 0.5;
                } else {
                    sum[0] += wet[0];
                    sum[1] += wet[1];
                }
                if self.pre_master {
                    emit(offset + index, &sum[..channels]);
                    continue;
                }
                let master = self.master.advance(1)[0];
                if channels >= 6 {
                    let mains = sum[..channels].iter().sum::<f32>();
                    self.bass += self.bass_alpha * (mains - self.bass);
                    sum[3] = self.bass * 0.32;
                }
                if let Some(rack) = &mut self.rack {
                    rack.process_master(&mut sum[..channels], index);
                }
                let click = self.metronome.next_sample();
                if click != 0. {
                    for front in &mut sum[..channels.min(2)] {
                        *front += click;
                    }
                }
                for out in &mut sum[..channels] {
                    *out = (*out * MASTER_HEADROOM).tanh() * master;
                }
                self.limiter.process(&mut sum[..channels]);
                emit(offset + index, &sum[..channels]);
            }
            if let Some(rack) = &mut self.rack {
                rack.advance(count);
                rack.meter_output(pcm, channels);
            }
        }
    }
}

fn position_for(
    channel: Option<usize>,
    overrides: &[Option<[f32; 3]>],
    animated: &[Option<[f32; 3]>],
    base: &[Option<[f32; 3]>],
) -> Option<[f32; 3]> {
    let channel = channel?;
    [overrides, animated, base]
        .into_iter()
        .find_map(|positions| positions.get(channel).copied().flatten())
}

fn mix_routed(
    voices: &mut Vec<MixedVoice>,
    pcm: &mut [[f32; 10]],
    channels: usize,
    mut rack: Option<&mut Rack>,
) {
    for group in voices.chunk_by_mut(section::same_group) {
        let output = rack
            .as_deref_mut()
            .and_then(|r| r.input(group[0].channel, pcm.len()))
            .unwrap_or(&mut *pcm);
        mix_group(group, output, channels);
    }
    voices.retain(|v| !v.finished);
}

fn mix_group(group: &mut [MixedVoice], output: &mut [[f32; 10]], channels: usize) {
    if group[0].part.is_some() {
        section::mix(group, output, channels);
    } else {
        let voice = &mut group[0];
        for sum in output {
            if !mix_frame(voice, sum, channels) {
                voice.finished = true;
                break;
            }
        }
    }
}

#[inline]
fn mix_frame(v: &mut MixedVoice, sum: &mut [f32; 10], channels: usize) -> bool {
    let Some(mut value) = v.voice.next() else {
        return false;
    };
    if channels >= 2
        && let Some(t) = &v.voice.tracker
        && t.pan != 0.
    {
        let pan = v.voice.mix.pan;
        let shift = t.pan * pan.min(1. - pan);
        if pan < 1. {
            value[0] *= 1. - shift / (1. - pan);
        }
        if pan > 0. {
            value[1] *= 1. + shift / pan;
        }
    }
    if let Some((frames, index, curve, equal)) = &mut v.exit {
        if *index >= *frames {
            return false;
        }
        let fade = (1. - curve.amount(*index as f32 / *frames as f32)).clamp(0., 1.);
        let fade = if *equal { fade.sqrt() } else { fade };
        value[0] *= fade;
        value[1] *= fade;
        *index += 1;
    }
    let levels = v.gain.advance(1);
    if v.voice.sends != [0.; 2] {
        let send = if channels == 1 {
            (value[0] + value[1]) * 0.5 * levels[0]
        } else {
            let mut total = 0.;
            for i in 0..channels {
                if i != 3 {
                    total += value[i % 2] * levels[i];
                }
            }
            total * 0.5
        };
        sum[8] += send * v.voice.sends[0];
        sum[9] += send * v.voice.sends[1];
    }
    for (side, output) in sum[..channels].iter_mut().enumerate() {
        let level = levels[side];
        let signal = match (channels, side) {
            (1, _) | (6 | 8, 2 | 3) => (value[0] + value[1]) * 0.5,
            _ => value[side % 2],
        };
        *output += signal * level;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{Family, Project};

    #[test]
    fn exclusive_class_only_chokes_older_notes_of_one_channel_and_preset() {
        use crate::project::{Family, Project};
        let mut p = Project::empty();
        let sample = Sample::from_i16(44100, vec![8000; 44100]);
        p.samples.push(sample.clone());
        let index = p.add_sample_patch("hat", 0, 60, Family::Drums);
        let mut patch = p.patches[index].clone();
        patch.soundfont = Some(crate::tone::SoundFontVoice {
            exclusive_class: 1,
            ..Default::default()
        });
        let on = |id, channel, instrument| {
            Sound::On(Box::new(NoteOn {
                member: None,
                identity: (instrument, 60),
                pitch_curve: None,
                articulation: None,
                id,
                channel: Some(channel),
                patch_id: index,
                patch: patch.clone(),
                sample: sample.clone(),
                key: 60,
                velocity: 1.,
            }))
        };
        let mut mixer = Mixer::with_output(44100, Layout::Stereo);
        mixer.apply([
            on(1, 0, 0),
            on(2, 1, 0),
            on(3, 0, 1),
            on(4, 0, 0),
            on(4, 0, 0),
        ]);
        mixer.render(512, |_, _| {});
        assert_eq!(
            mixer.voices.iter().map(|v| v.voice.id).collect::<Vec<_>>(),
            [2, 3, 4, 4]
        );
    }

    #[test]
    fn ramps_survive_short_callbacks_and_retarget_from_the_current_gain() {
        let mut ramp = GainRamp::new([0., 1.]);
        ramp.set([1., 0.], 16);
        assert_eq!(ramp.advance(4), [0.25, 0.75]);
        ramp.set([1., 0.], 16);
        assert_eq!(ramp.advance(4), [0.5, 0.5]);
        ramp.set([0., 1.], 16);
        assert_eq!(ramp.advance(4), [0.375, 0.625]);
        assert_eq!(ramp.advance(12), [0., 1.]);
        let mut mixer = Mixer::with_output(48000, Layout::Stereo);
        mixer.apply([Sound::MasterVolume(0)]);
        mixer.render(7, |_, _| {});
        assert_eq!(mixer.master.remaining, 233);
        mixer.skip_frames(100);
        mixer.render(133, |_, _| {});
        assert_eq!(mixer.master.current, [0.]);
    }
    #[test]
    fn expressive_voice_envelope_and_controllers_act_on_a_held_note() {
        use crate::tone::Tone;
        let mut project = Project::empty();
        let wave = (0..8192)
            .map(|i| if i % 8 < 4 { 16000 } else { -16000 })
            .collect();
        let id = project.add("Test", 8000, wave, 60, Family::Keys);
        let mut patch = project.patches[id].clone();
        let tone = Tone {
            delay: 0.01,
            hold: 0.01,
            decay: 0.02,
            sustain: 0.5,
            cutoff_hz: 250.,
            q: 0.7,
            brightness_octaves: 3.,
            vibrato_cents: 50.,
            ..Default::default()
        };
        assert!((tone.amplitude(0.04, 0.01) - 0.75).abs() < 1e-5);
        assert_eq!(tone.amplitude(0.10, 0.01), 0.5);
        patch.tone = Some(tone);
        let make_voice = || {
            Voice::start(
                1,
                id,
                patch.clone(),
                project.samples[0].clone(),
                60,
                1.,
                8000.,
            )
        };
        let mut v = make_voice();
        for _ in 0..80 {
            assert_eq!(v.next().unwrap(), [0.; 2]);
        }
        v.mix.set(MixParameter::Bend, 100.);
        v.mix.set(MixParameter::Wheel, 100.);
        let start = v.pos;
        for _ in 0..800 {
            assert!(v.next().unwrap()[0].is_finite());
        }
        assert!(v.pos - start > 850.);
        assert_ne!(v.stride, 2f64.powf(2. / 12.));
        let energy = |brightness| {
            let mut v = make_voice();
            v.mix.set(MixParameter::Brightness, brightness);
            (0..800).map(|_| v.next().unwrap()[0].powi(2)).sum::<f32>()
        };
        assert!(energy(100.) > 10. * energy(50.));
    }
    #[test]
    fn automation_overrides_note_defaults_and_multiplies_manual_faders() {
        let mut mix = ChannelMix::default();
        mix.set(MixParameter::Volume, 50.);
        mix.set(MixParameter::NoteVolume, 80.);
        mix.set(MixParameter::Pan, 100.);
        assert_eq!(
            channel_gain(&[0.5], Some(0), mix.fader(false), 0., true, false),
            [0., 0.2]
        );
        assert_eq!(
            channel_gain(&[0.5], Some(0), mix.fader(false), 0., false, false),
            [0.2; 2]
        );
        assert_eq!(
            channel_gain(&[0.], Some(0), mix.fader(false), 1., true, false),
            [0.; 2]
        );
        assert_eq!(
            channel_gain(
                &[0.],
                None,
                ChannelMix::default().fader(false),
                0.25,
                true,
                false
            ),
            [0.25; 2]
        );
    }

    #[test]
    fn immediate_fade_starts_at_the_current_envelope_level() {
        let mut project = Project::empty();
        let id = project.add("Fade", 8, vec![16384; 16], 60, Family::Drums);
        for (mode, loop_end) in [
            (PlayMode::OneShot, 8),
            (PlayMode::Gate, 8),
            (PlayMode::Loop, 16),
        ] {
            let patch = &mut project.patches[id];
            patch.mode = mode;
            patch.fade_on_release = Some(true);
            patch.attack = 1.;
            patch.release = 0.5;
            patch.points = [0, 2, loop_end, 16];
            let mut voice =
                Voice::start(1, id, patch.clone(), project.samples[0].clone(), 60, 1., 8.);
            for _ in 0..4 {
                voice.next().unwrap();
            }
            voice.off();
            for level in [0.25, 0.1875, 0.125, 0.0625] {
                assert_eq!(voice.next(), Some([level; 2]));
                voice.off();
            }
            assert!(voice.next().is_none());
        }
        project.patches[id].points = [0, 2, 4, 4];
        let (id, patch, sample) = project.playback_voice(id, 60);
        let mut voice = Voice::start(1, id, patch, sample, 60, 1., 8.);
        for _ in 0..4 {
            voice.next().unwrap();
        }
        voice.off();
        for frame in [2, 3, 2, 3] {
            voice.next().unwrap();
            assert_eq!(voice.frame, frame);
        }
        assert!(voice.next().is_none());
    }

    #[test]
    fn release_finishes_the_current_section_at_transposed_speed() {
        let mut p = Project::empty();
        let id = p.add("loop", 8000, vec![16000; 16], 60, Family::Wind);
        let patch = &mut p.patches[id];
        patch.points = [1, 4, 10, 16];
        for (held, expected) in [
            (0, vec![1, 3, 11, 13, 15]), // 두 프레임씩 전진해 경계를 한 프레임 넘으면 꼬리에서도 그만큼 전진한다.
            (2, vec![11, 13, 15]),
            (3, vec![7, 9, 11, 13, 15]),
            (6, vec![7, 9, 11, 13, 15]), // 한 바퀴 돈 뒤에도 같은 출구로 이어진다.
        ] {
            let mut v = Voice::start(1, id, patch.clone(), p.samples[0].clone(), 72, 1., 8000.);
            for _ in 0..held {
                v.next().unwrap();
            }
            v.off();
            let mut frames = vec![];
            while v.next().is_some() {
                frames.push(v.frame);
                v.off();
            }
            assert_eq!(frames, expected);
        }
    }

    #[test]
    fn releasing_during_a_crossfade_preserves_the_blended_waveform() {
        let mut p = Project::empty();
        // 반복 앞은 양수, 뒤와 꼬리는 음수여서 교차를 갑자기 끄면 큰 단차가 생긴다.
        let mut pcm = vec![-16384; 32];
        pcm[4..12].fill(16384);
        let id = p.add("crossfade", 8000, pcm, 60, Family::Wind);
        let patch = &mut p.patches[id];
        patch.points = [0, 4, 20, 32];
        patch.crossfade = 4;
        patch.attack = 0.;
        let mut v = Voice::start(1, id, patch.clone(), p.samples[0].clone(), 60, 1., 8000.);
        for _ in 0..19 {
            v.next().unwrap();
        }
        v.off();
        for level in [0.25, 0.0625, -0.125, -0.3125, -0.5] {
            assert_eq!(v.next(), Some([level; 2]));
        }
    }

    #[test]
    fn authored_loop_fades_from_the_tail_after_finishing_the_lap() {
        let mut p = Project::empty();
        let id = p.add("loop", 8, vec![16384; 16], 60, Family::Wind);
        let patch = &mut p.patches[id];
        patch.points = [0, 2, 8, 16];
        patch.fade_on_release = Some(true);
        patch.release = 0.5;
        patch.attack = 1.;
        let mut v = Voice::start(1, id, patch.clone(), p.samples[0].clone(), 60, 1., 8.);
        for _ in 0..4 {
            v.next().unwrap();
        }
        v.off();
        for level in [0.25, 0.3125, 0.375, 0.4375, 0.5, 0.375, 0.25, 0.125] {
            assert_eq!(v.next(), Some([level; 2]));
        }
        assert!(v.next().is_none());
    }

    #[test]
    fn tracker_cut_ramps_through_the_live_loop_before_retiring() {
        let mut project = Project::empty();
        let id = project.add("held", 48000, vec![16384; 8], 60, Family::Keys);
        let patch = &mut project.patches[id];
        patch.mode = PlayMode::Loop;
        patch.points = [0, 0, 8, 8];
        patch.attack = 0.;
        patch.tracker = Some(Default::default());
        let mut voice = Voice::start(
            1,
            id,
            patch.clone(),
            project.samples[0].clone(),
            60,
            1.,
            48000.,
        );
        voice.tracker.as_mut().unwrap().note.end = Some(crate::tracker::EndAction::Cut);
        for _ in 0..32 {
            voice.next().unwrap();
        }
        let initial = voice.next().unwrap()[0];
        voice.off();
        let mut previous = initial;
        for _ in 0..tracker_ramp_frames(48000., false) {
            let level = voice.next().unwrap()[0];
            assert!(level < previous && level >= 0.);
            previous = level;
        }
        assert_eq!(previous, 0.);
        assert!(voice.next().is_none());
    }

    #[test]
    fn native_sustain_pingpong_exits_into_the_normal_sample_loop() {
        let mut p = Project::empty();
        let id = p.add("two loops", 8000, vec![100; 12], 60, Family::Wind);
        let patch = &mut p.patches[id];
        patch.points = [0, 6, 10, 12];
        patch.tracker = Some(Default::default());
        patch.sample_loops = Some(crate::tracker::SampleLoops {
            normal_ping_pong: false,
            sustain: Some([2, 5]),
            sustain_ping_pong: true,
        });
        let mut v = Voice::start(1, id, patch.clone(), p.samples[0].clone(), 60, 1., 8000.);
        for expected in [0, 1, 2, 3, 4, 3, 2, 3, 4] {
            v.next().unwrap();
            assert_eq!(v.frame, expected);
        }
        v.off();
        for expected in [5, 6, 7, 8, 9, 6, 7] {
            v.next().unwrap();
            assert_eq!(v.frame, expected);
        }
    }
    #[test]
    fn cursor_tracks_transposition_loop_wrap_and_release_tail() {
        let mut project = Project::empty();
        let id = project.add("Loop", 8000, vec![100; 16], 60, Family::Wind);
        project.patches[id].points = [2, 4, 8, 16];
        let (id, patch, sample) = project.voice(id, 72);
        let mut voice = Voice::start(1, id, patch.clone(), sample.clone(), 72, 1., 8000.);
        for frame in [2, 4, 6, 4, 6] {
            assert!(voice.next().is_some());
            assert_eq!(voice.frame, frame);
        }
        voice.off();
        for frame in [8, 10, 12, 14] {
            assert!(voice.next().is_some());
            assert_eq!(voice.frame, frame);
        }
        assert!(voice.next().is_none());
    }
}
