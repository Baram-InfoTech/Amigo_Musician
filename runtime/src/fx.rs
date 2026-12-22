//! 트랙과 마스터가 공유하는 직렬 이펙트. 설정만 AMM에 기록하고 필터 상태는 재생마다 만든다.
use crate::project::Project;
use crate::spatial::Layout;
mod automation;
mod console;
mod graph;
pub use graph::Graph;
mod multiband;
pub use multiband::Split;
mod convolution;
pub(crate) use convolution::History;
pub use convolution::{ConvolutionTail, Spectrum, accumulate_spectrum};
fn empty_detector() -> [f32; crate::mixer::BLOCK] {
    [0.; crate::mixer::BLOCK]
}
fn empty_bus() -> [[f32; 10]; crate::mixer::BLOCK] {
    [[0.; 10]; crate::mixer::BLOCK]
}

use automation::Lanes;
pub(crate) use automation::jump;
pub use automation::{Compressor, Delay, InsertPoint};
pub use automation::{Curve, MixAutomation, is_jump};
pub use console::{Console, Group, Insert, Meters, Route};
use console::{Return, Strip};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Equalizer {
    pub enabled: bool,
    pub db: [f32; 3],
}

impl Equalizer {
    pub fn valid(self) -> bool {
        self.db.iter().all(|v| (-18.0..=18.).contains(v))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    Eq,
    Compressor,
    Delay,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chain {
    pub order: [Stage; 3],
    pub eq: Equalizer,
    pub compressor: bool,
    pub threshold_db: f32,
    pub ratio: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub makeup_db: f32,
    pub delay: bool,
    pub delay_ms: f32,
    pub feedback: f32,
    pub wet: f32,
}

impl Default for Chain {
    fn default() -> Self {
        Self {
            order: [Stage::Eq, Stage::Compressor, Stage::Delay],
            eq: Equalizer::default(),
            compressor: false,
            threshold_db: -18.,
            ratio: 3.,
            attack_ms: 10.,
            release_ms: 120.,
            makeup_db: 0.,
            delay: false,
            delay_ms: 250.,
            feedback: 0.3,
            wet: 0.2,
        }
    }
}

impl Chain {
    pub fn enabled(&self) -> bool {
        self.eq.enabled || self.compressor || self.delay
    }
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub fn valid(&self) -> bool {
        Self::default().order.iter().all(|s| self.order.contains(s))
            && self.eq.valid()
            && self.compression().valid()
            && self.echo().valid()
    }
}

fn gain(db: f32) -> f32 {
    10f32.powf(db / 20.)
}

// 200 Hz 저역 셸프, 1 kHz 피킹(Q=1), 5 kHz 고역 셸프. 채널별 지연 상태를 분리한다.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
struct Band {
    coefficients: [f32; 5],
    state: [[f32; 2]; 8],
}

impl Band {
    fn new(index: usize, db: f32, rate: f32) -> Self {
        let frequency = [200f32, 1000., 5000.][index].min(rate * 0.45);
        let (s, c) = (std::f32::consts::TAU * frequency / rate).sin_cos();
        let a = gain(db * 0.5);
        let [b0, b1, b2, a0, a1, a2] = if index == 1 {
            let alpha = s * 0.5;
            [
                1. + alpha * a,
                -2. * c,
                1. - alpha * a,
                1. + alpha / a,
                -2. * c,
                1. - alpha / a,
            ]
        } else {
            let sign = if index == 0 { 1. } else { -1. };
            let p = a + 1.;
            let m = a - 1.;
            let t = (2. * a).sqrt() * s;
            let b = p - sign * m * c;
            let d = p + sign * m * c;
            [
                a * (b + t),
                2. * a * (sign * m - p * c),
                a * (b - t),
                d + t,
                -2. * (sign * m + p * c),
                d - t,
            ]
        };
        Self {
            coefficients: [b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0],
            ..Self::default()
        }
    }
    fn process(&mut self, frame: &mut [f32]) {
        let [b0, b1, b2, a1, a2] = self.coefficients;
        for (sample, z) in frame.iter_mut().zip(&mut self.state) {
            let y = b0 * *sample + z[0];
            z[0] = b1 * *sample - a1 * y + z[1];
            z[1] = b2 * *sample - a2 * y;
            // 긴 무음에서 극소 잔류값이 비정규 부동소수점 연산으로 이어지지 않게 한다.
            if z[0].abs().max(z[1].abs()) < 1e-20 {
                *z = [0.; 2];
            }
            *sample = y;
        }
    }
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Processor {
    chain: Chain,
    rate: f32,
    delay_frames: f32,
    delay_step: f32,
    delay_ramp: usize,
    valid_frames: usize,
    bands: [Band; 3],
    threshold: f32,
    makeup: f32,
    attack: f32,
    release: f32,
    envelope: f32,
    buffer: Vec<f32>,
    cursor: usize,
    tail: usize,
}

impl Processor {
    pub fn new(chain: Chain, rate: f32, channels: usize) -> Self {
        let smoothing = |ms: f32| 1. - (-1000. / (rate * ms)).exp();
        let size = if chain.delay {
            (rate * chain.delay_ms / 1000.).round().max(1.) as usize * channels
        } else {
            0
        };
        Self {
            chain,
            rate,
            delay_frames: (rate * chain.delay_ms / 1000.).round(),
            delay_step: 0.,
            delay_ramp: 0,
            valid_frames: 0,
            bands: std::array::from_fn(|i| Band::new(i, chain.eq.db[i], rate)),
            threshold: gain(chain.threshold_db),
            makeup: gain(chain.makeup_db),
            attack: smoothing(chain.attack_ms),
            release: smoothing(chain.release_ms),
            envelope: 0.,
            buffer: vec![0.; size],
            cursor: 0,
            tail: 0,
        }
    }
    fn configure(&mut self, next: Chain, smooth: bool) {
        if self.chain == next {
            return;
        }
        if self.chain.eq != next.eq {
            for (i, band) in self.bands.iter_mut().enumerate() {
                let mut replacement = Band::new(i, next.eq.db[i], self.rate);
                if self.chain.eq.enabled && self.chain.eq.db[i] != 0. && next.eq.db[i] != 0. {
                    replacement.state = band.state;
                }
                *band = replacement;
            }
        }
        if self.chain.compression() != next.compression() {
            self.threshold = gain(next.threshold_db);
            self.makeup = gain(next.makeup_db);
            let smoothing = |ms: f32| 1. - (-1000. / (self.rate * ms)).exp();
            self.attack = smoothing(next.attack_ms);
            self.release = smoothing(next.release_ms);
            if !next.compressor {
                self.envelope = 0.;
            }
        }
        if next.delay_ms != self.chain.delay_ms {
            let target = self.rate * next.delay_ms / 1000.;
            self.delay_ramp = if smooth && self.chain.delay { 16 } else { 0 };
            self.delay_step = (target - self.delay_frames) / 16.;
            if self.delay_ramp == 0 {
                self.delay_frames = target;
            }
        }
        if !next.delay {
            self.tail = 0;
            self.valid_frames = 0;
        }
        self.chain = next;
    }
    pub fn active(&self) -> bool {
        self.chain.enabled()
    }
    pub fn ringing(&self) -> bool {
        self.tail > 0
    }
    // 실시간으로 다른 효과를 조절할 때 이미 울리던 지연음과 압축 게인을 이어 간다.
    fn inherit(&mut self, old: &mut Self) {
        if self.buffer.len() == old.buffer.len() {
            std::mem::swap(&mut self.buffer, &mut old.buffer);
            self.cursor = old.cursor;
            self.tail = old.tail;
            self.valid_frames = old.valid_frames;
        }
        if self.chain.eq == old.chain.eq {
            self.bands.clone_from(&old.bands);
        }
        if self.chain.compressor && old.chain.compressor {
            self.envelope = old.envelope;
        }
    }
    pub fn clear(&mut self) {
        self.valid_frames = 0;
        self.delay_ramp = 0;
        for band in &mut self.bands {
            band.state = Default::default();
        }
        self.buffer.fill(0.);
        self.envelope = 0.;
        self.tail = 0;
    }
    pub fn process(&mut self, frame: &mut [f32]) {
        self.keyed(frame, None)
    }
    fn keyed(&mut self, frame: &mut [f32], key: Option<f32>) {
        let frame_len = frame.len();
        self.tail = self.tail.saturating_sub(1);
        for stage in self.chain.order {
            match stage {
                Stage::Eq if self.chain.eq.enabled => {
                    for (band, db) in self.bands.iter_mut().zip(self.chain.eq.db) {
                        if db != 0. {
                            band.process(frame);
                        }
                    }
                }
                Stage::Compressor if self.chain.compressor => {
                    // 모든 채널을 하나의 피크 검출기로 묶어 좌우·공간 균형을 유지한다.
                    let peak =
                        key.unwrap_or_else(|| frame.iter().fold(0f32, |a, x| a.max(x.abs())));
                    let speed = if peak > self.envelope {
                        self.attack
                    } else {
                        self.release
                    };
                    self.envelope += speed * (peak - self.envelope);
                    if self.envelope < 1e-20 {
                        self.envelope = 0.;
                    }
                    let mut level = self.makeup;
                    if self.envelope > self.threshold {
                        level *= (self.threshold / self.envelope).powf(1. - 1. / self.chain.ratio);
                    }
                    for x in &mut *frame {
                        *x *= level;
                    }
                }
                Stage::Delay if self.chain.delay => {
                    // 읽기 위치만 움직이고 두 프레임 사이를 보간한다. 길이가 바뀌어도 잔향을 잃지 않는다.
                    if self.delay_ramp > 0 {
                        self.delay_frames += self.delay_step;
                        self.delay_ramp -= 1;
                    }
                    let size = self.buffer.len();
                    let distance = self.delay_frames.clamp(1., (size / frame_len) as f32);
                    let whole = distance as usize;
                    let fraction = distance.fract();
                    // 같은 프레임의 모든 출력 채널이 두 지연 탭과 보간 비율을 공유한다.
                    let read = (self.cursor + size - whole * frame_len) % size;
                    let prev = (read + size - frame_len) % size;
                    let ready = self.valid_frames >= whole;
                    let older = self.valid_frames > whole;
                    for (channel, x) in frame.iter_mut().enumerate() {
                        let a = if ready {
                            self.buffer[read + channel]
                        } else {
                            0.
                        };
                        let b = if older {
                            self.buffer[prev + channel]
                        } else {
                            0.
                        };
                        let delayed = a + (b - a) * fraction;
                        let input = *x + delayed * self.chain.feedback;
                        self.buffer[self.cursor] = if input.abs() < 1e-20 { 0. } else { input };
                        if input.abs() > 1e-6 && self.chain.wet > 0. {
                            self.tail = distance.ceil() as usize;
                        }
                        self.cursor += 1;
                        if self.cursor == self.buffer.len() {
                            self.cursor = 0;
                        }
                        *x += self.chain.wet * (delayed - *x);
                    }
                    self.valid_frames = (self.valid_frames + 1).min(size / frame_len);
                }
                _ => {}
            }
        }
    }
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Bus {
    processor: Processor,
    // 게임에서 보내는 값만 덮어쓴다. 해제하면 해당 박의 악보 자동화가 바로 이어진다.
    #[serde(skip)]
    stage: [Option<f32>; 4],
    #[serde(skip)]
    clip_offset: f64,
    base: Chain,
    lanes: Lanes,
    strip: Strip,
    group: Option<usize>,
    sidechain: Option<usize>,
    sends: [f32; 4],
    // 입력 버퍼처럼 이번 출력 블록에서만 유효한 상태다. 체크포인트에는 저장하지 않는다.
    #[serde(skip)]
    has_input: bool,
    #[serde(skip, default = "empty_detector")]
    detector: [f32; crate::mixer::BLOCK],
    #[serde(skip, default = "empty_bus")]
    pcm: [[f32; 10]; crate::mixer::BLOCK],
}

impl Bus {
    // 드라이 신호는 그룹 또는 주 출력 한 곳으로, 센드는 병렬 보조 버스로 보낸다.
    fn route(
        &self,
        output: &mut [[f32; 10]],
        channels: usize,
        returns: &mut [Return],
        aux_start: usize,
    ) {
        let frames = &self.pcm[..output.len()];
        // 전송량과 목적지는 블록 전체에서 동일하다. 채널 간 합산 순서는 바꾸지 않는다.
        let mut sends = self.sends;
        if let Some(v) = self.stage[3] {
            sends[0] = v;
        }
        for (send, aux) in sends.into_iter().zip(&mut returns[aux_start..]) {
            if send > 0. {
                for (frame, dst) in frames.iter().zip(aux.pcm.iter_mut()) {
                    for j in 0..channels {
                        dst[j] += frame[j] * send;
                    }
                }
            }
        }
        let dest = if let Some(g) = self.group.and_then(|g| returns.get_mut(g)) {
            &mut g.pcm[..frames.len()]
        } else {
            output
        };
        // 마지막 두 값은 SoundFont의 코러스·리버브 공유 버스 신호다.
        for (dst, frame) in dest.iter_mut().zip(frames.iter()) {
            for (d, sample) in dst.iter_mut().zip(frame) {
                *d += sample;
            }
        }
    }
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Rack {
    buses: Vec<Option<Box<Bus>>>,
    master: Processor,
    inserts: Strip,
    returns: Vec<Return>,
    aux_start: usize,
    #[serde(skip)]
    pub(crate) reverb: Option<Box<convolution::Reverb>>,
    #[serde(skip)]
    pub(crate) monitor: Meters,
    detectors: Vec<usize>,
    clock: Option<(f64, f64)>,
    phase: usize,
}

fn override_fx(stage: [Option<f32>; 4], chain: &mut Chain) {
    if let Some(v) = stage[0] {
        chain.eq.enabled = true;
        chain.eq.db[1] = v;
    }
    if let Some(v) = stage[1] {
        chain.compressor = true;
        chain.ratio = v;
    }
    if let Some(v) = stage[2] {
        chain.delay = true;
        chain.wet = v;
    }
}
impl Rack {
    pub fn new(project: &Project, rate: u32, layout: Layout) -> Self {
        Self::monitored(project, rate, layout, Meters::default())
    }
    pub fn monitored(project: &Project, rate: u32, layout: Layout, monitor: Meters) -> Self {
        let setup = &project.song_info.console;
        let ch = layout.channels();
        let mut detectors: Vec<_> = setup.tracks.iter().filter_map(|r| r.sidechain).collect();
        detectors.sort_unstable();
        detectors.dedup();
        let mut returns: Vec<_> = setup
            .groups
            .iter()
            .map(|g| Return::new(&g.inserts, &g.curves, &g.graph, g.level, rate as f32, ch))
            .collect();
        let aux_start = returns.len();
        let reverb = setup
            .impulse
            .and_then(|id| project.patches.get(id))
            .map(|patch| {
                Box::new(convolution::Reverb::new(
                    &project.samples[patch.sample],
                    patch.points,
                    rate,
                    ch,
                ))
            });
        let chains = [
            &setup.aux,
            &setup.extra[0],
            &setup.extra[1],
            &setup.extra[2],
        ];
        if reverb.is_some() || chains.iter().any(|v| !v.is_empty()) {
            for (i, (chain, keys)) in chains.into_iter().zip(&setup.return_curves).enumerate() {
                returns.push(Return::new(
                    chain,
                    keys,
                    &setup.return_graphs[i],
                    1.,
                    rate as f32,
                    ch,
                ));
            }
        }
        let mut lanes = vec![Lanes::default(); project.tracks.len()];
        for (beat, action) in project.control_events().filter(|(_, a)| a.is_effect()) {
            for &i in action.targets().unwrap_or_default() {
                if let Some(lane) = lanes.get_mut(i) {
                    lane.push(beat, action);
                }
            }
        }
        let prepare = |chain| Processor::new(chain, rate as f32, layout.channels());
        let buses = project
            .tracks
            .iter()
            .zip(lanes)
            .enumerate()
            .map(|(id, (track, mut lanes))| {
                let route = setup.tracks.get(id).cloned().unwrap_or_default();
                let base = track.effects;
                if !base.enabled()
                    && lanes.empty()
                    && route == Route::default()
                    && !detectors.contains(&id)
                    && !monitor.enabled()
                {
                    return None;
                }
                lanes.prepare();
                let mut processor = prepare(base);
                // 미리 확보해야 오디오 스레드에서 딜레이 길이가 바뀌어도 할당이 발생하지 않는다.
                if lanes.has_delay() {
                    processor
                        .buffer
                        .resize(rate as usize * layout.channels(), 0.);
                }
                Some(Box::new(Bus {
                    stage: [None; 4],
                    clip_offset: 0.,
                    base,
                    lanes,
                    strip: Strip::automated(
                        &route.inserts,
                        &route.curves,
                        &route.graph,
                        rate as f32,
                        ch,
                    ),
                    has_input: false,
                    detector: empty_detector(),
                    sidechain: route.sidechain,
                    group: route.group,
                    sends: std::array::from_fn(|i| {
                        if chains[i].is_empty() && !(i == 3 && reverb.is_some()) {
                            0.
                        } else if i == 0 {
                            route.send
                        } else {
                            route.sends[i - 1]
                        }
                    }),
                    processor,
                    pcm: empty_bus(),
                }))
            })
            .collect();
        Self {
            buses,
            master: prepare(project.song_info.master_effects),
            inserts: Strip::automated(
                &setup.master,
                &setup.master_curves,
                &setup.master_graph,
                rate as f32,
                ch,
            ),
            returns,
            aux_start,
            reverb,
            monitor,
            detectors,
            clock: None,
            phase: 0,
        }
    }
    pub(crate) fn enable_stage(&mut self, id: usize, channels: usize, delay: bool) {
        let rate = self.master.rate;
        let bus = self.buses[id].get_or_insert_with(|| {
            Box::new(Bus {
                processor: Processor::new(Chain::default(), rate, channels),
                stage: [None; 4],
                clip_offset: 0.,
                base: Chain::default(),
                lanes: Lanes::default(),
                strip: Strip::new(&[], rate, channels),
                group: None,
                sidechain: None,
                sends: [0.; 4],
                has_input: false,
                detector: empty_detector(),
                pcm: empty_bus(),
            })
        });
        if delay && bus.processor.buffer.is_empty() {
            bus.processor.buffer.resize(
                (rate * bus.base.delay_ms / 1000.).round().max(1.) as usize * channels,
                0.,
            );
        }
    }
    pub(crate) fn stage_fx(&mut self, id: usize, values: [Option<f32>; 4]) {
        if let Some(bus) = self.buses[id].as_mut() {
            if bus.stage == values {
                return;
            }
            bus.stage = values;
            let mut chain = self
                .clock
                .map_or(bus.base, |(beat, _)| bus.lanes.evaluate(bus.base, beat));
            override_fx(values, &mut chain);
            bus.processor.configure(chain, true);
        }
    }
    pub(crate) fn clip_clock(&mut self, id: usize, beat: Option<f64>) {
        if let Some(bus) = self.buses[id].as_mut() {
            bus.clip_offset = beat
                .zip(self.clock)
                .map_or(0., |(v, (global, _))| v - global);
        }
    }
    pub(crate) fn set_clock(&mut self, beat: f64, tempo: f64) {
        self.clock = Some((beat, tempo / 60. / f64::from(self.master.rate)));
        self.phase = 0;
    }
    fn tracks(&mut self) -> impl Iterator<Item = &mut Box<Bus>> {
        self.buses.iter_mut().flatten()
    }
    pub(crate) fn routing(&self) -> bool {
        self.buses.iter().any(Option::is_some)
    }
    pub(crate) fn input(&mut self, track: Option<usize>, count: usize) -> Option<&mut [[f32; 10]]> {
        let bus = self.buses.get_mut(track?)?.as_mut()?;
        bus.has_input = true;
        Some(&mut bus.pcm[..count])
    }
    #[cfg(test)]
    pub(crate) fn sum(&mut self, output: &mut [[f32; 10]], channels: usize) {
        self.sum_preview(output, channels, &mut [], &[]);
    }
    pub(crate) fn sum_preview(
        &mut self,
        output: &mut [[f32; 10]],
        channels: usize,
        previews: &mut [Box<dyn crate::mixer::Preview>],
        levels: &[f32],
    ) {
        let (clock, phase) = (self.clock, self.phase);
        // 입력 채널 순서와 무관하게 모든 검출기는 처리 전 같은 프레임의 신호를 읽는다.
        for &id in &self.detectors {
            if let Some(Some(source)) = self.buses.get_mut(id) {
                for (dst, f) in source
                    .detector
                    .iter_mut()
                    .zip(&source.pcm)
                    .take(output.len())
                {
                    *dst = f[..channels].iter().map(|v| v.abs()).fold(0., f32::max);
                }
            }
        }
        for id in 0..self.buses.len() {
            let key = self.buses[id]
                .as_ref()
                .and_then(|b| b.sidechain)
                .and_then(|k| self.buses.get(k)?.as_ref())
                .map(|b| b.detector);
            let Some(bus) = self.buses[id].as_mut() else {
                continue;
            };
            let clock = clock.map(|(b, step)| (b + bus.clip_offset, step));
            let has_preview = channels == 2 && previews.iter().any(|s| s.track() == id);
            let frames = &mut bus.pcm[..output.len()];
            let has_input = std::mem::take(&mut bus.has_input);
            let automate = !bus.lanes.empty();
            let inserts = !bus.strip.empty();
            if automate
                || inserts
                || bus.processor.active()
                || bus.processor.ringing()
                || has_preview
            {
                // 실제 음표 입력이 없어도 필터 잔향·자동화·플러그인 시계는 계속 진행한다.
                let level = levels.get(id).copied().unwrap_or(1.);
                for (i, frame) in frames.iter_mut().enumerate() {
                    if (phase + i).is_multiple_of(16)
                        && let Some((beat, step)) = clock
                    {
                        let now = beat + i as f64 * step;
                        if inserts {
                            bus.strip.automate(now, phase + i != 0);
                        }
                        if automate {
                            let mut next = bus.lanes.evaluate(bus.base, now);
                            override_fx(bus.stage, &mut next);
                            bus.processor.configure(next, phase + i != 0);
                        }
                    }
                    let detector = key.as_ref().map(|k| k[i]);
                    bus.processor.keyed(&mut frame[..channels], detector);
                    bus.strip.process(&mut frame[..channels], detector);
                    if has_preview {
                        // 같은 트랙의 악기 → 효과 순서로 앞 플러그인의 출력을 다음 입력으로 전달한다.
                        for slot in previews.iter_mut().filter(|s| s.track() == id) {
                            slot.frame(&mut frame[..2], level);
                        }
                    }
                }
            } else if !has_input {
                // 모니터만 켠 빈 채널은 무음 버퍼를 읽고 섞지 않고도 미터 감쇠를 유지한다.
                self.monitor.decay(id, frames.len(), self.master.rate);
                continue;
            }

            bus.route(output, channels, &mut self.returns, self.aux_start);
            let frames = &mut bus.pcm[..output.len()];
            self.monitor.measure(id, frames, channels, self.master.rate);
            frames.fill([0.; 10]);
        }
        for (id, r) in self.returns.iter_mut().enumerate() {
            for (i, (frame, target)) in r.pcm.iter_mut().zip(output.iter_mut()).enumerate() {
                if (phase + i) % 16 == 0
                    && let Some((beat, step)) = clock
                {
                    r.strip.automate(beat + i as f64 * step, phase + i != 0);
                }
                if id == self.aux_start + 3
                    && let Some(ir) = &mut self.reverb
                {
                    ir.process(&mut frame[..channels]);
                }
                r.strip.process(&mut frame[..channels], None);
                for (dst, src) in target.iter_mut().zip(frame.iter_mut()) {
                    *src *= r.volume;
                    *dst += *src;
                }
            }
            self.monitor.measure(
                self.buses.len() + id,
                &r.pcm[..output.len()],
                channels,
                self.master.rate,
            );
            r.pcm[..output.len()].fill([0.; 10]);
        }
    }
    // 스템과 마스터 전용 경로에서도 블록마다 한 번만 시계를 전진시킨다.
    pub(crate) fn advance(&mut self, count: usize) {
        if let Some((beat, step)) = &mut self.clock {
            *beat += count as f64 * *step;
            self.phase += count;
        }
    }
    pub(crate) fn meter_output(&self, frames: &[[f32; 10]], channels: usize) {
        // 그룹 추가·삭제 시 기존 그룹의 표시와 섞이지 않도록 마지막 슬롯은 출력 전용이다.
        self.monitor
            .measure(self.buses.len() + 68, frames, channels, self.master.rate);
    }
    pub(crate) fn process_master(&mut self, frame: &mut [f32], i: usize) {
        if (self.phase + i).is_multiple_of(16)
            && let Some((beat, step)) = self.clock
        {
            self.inserts
                .automate(beat + i as f64 * step, self.phase + i != 0);
        }
        if self.master.active() {
            self.master.process(frame);
        }
        self.inserts.process(frame, None);
    }
    pub(crate) fn copy_automation(&mut self, old: &Self) {
        self.clock = old.clock;
        self.phase = 0;
    }
    pub(crate) fn inherit(&mut self, old: &mut Self) {
        self.copy_automation(old);
        self.master.inherit(&mut old.master);
        self.inserts.inherit(&mut old.inserts);
        for (r, t) in self.returns.iter_mut().zip(&mut old.returns) {
            r.strip.inherit(&mut t.strip);
        }
        for (bus, previous) in self.buses.iter_mut().zip(&mut old.buses) {
            if let (Some(bus), Some(previous)) = (bus, previous) {
                bus.strip.inherit(&mut previous.strip);
                bus.processor.inherit(&mut previous.processor);
            }
        }
    }
    pub(crate) fn clear(&mut self) {
        self.master.clear();
        self.inserts.clear();
        if let Some(ir) = &mut self.reverb {
            ir.clear();
        }
        for r in &mut self.returns {
            r.strip.clear();
        }
        for bus in self.tracks() {
            bus.stage = [None; 4];
            bus.clip_offset = 0.;
            bus.processor.configure(bus.base, false);
            bus.processor.clear();
            bus.strip.clear();
        }
        self.clock = None;
    }
    pub(crate) fn ringing(&self) -> bool {
        self.master.ringing()
            || self.inserts.ringing()
            || self.reverb.as_ref().is_some_and(|ir| ir.tail > 0)
            || self.returns.iter().any(|r| r.strip.ringing())
            || self
                .buses
                .iter()
                .flatten()
                .any(|b| b.processor.ringing() || b.strip.ringing())
    }
    pub(crate) fn active(&self) -> bool {
        self.master.active() || !self.inserts.empty() || self.routing()
    }
}

impl Rack {
    pub(crate) fn history(&self) -> Option<History> {
        self.reverb.as_ref().map(|r| r.history())
    }
    pub(crate) fn restore(&mut self, old: &mut Self, history: Option<History>) -> Option<()> {
        match (&mut old.reverb, history) {
            (Some(r), Some(h)) => r.restore(h)?,
            (None, None) => {}
            _ => return None,
        }
        self.reverb = old.reverb.take();
        self.monitor = old.monitor.clone();
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Player,
        project::{Action, Control, Family, Note, PlayMode},
    };

    #[test]
    fn idle_monitor_matches_explicit_silence_and_preserves_sends() {
        let p = Project::studio();
        let meters = Meters::new(1);
        let mut rack = Rack::monitored(&p, 48000, Layout::Stereo, meters.clone());
        let mut reference = rack.clone();
        reference.monitor = Meters::new(1);
        for (count, playing) in [
            (256, true),
            (3, false),
            (221, false),
            (17, true),
            (256, false),
        ] {
            let mut a = [[0.; 10]; 256];
            let mut b = a;
            let data = [0.3, -0.15, 0., 0., 0., 0., 0., 0., 0.07, 0.32];
            let explicit = reference.input(Some(0), count).unwrap();
            if playing {
                explicit.fill(data);
                rack.input(Some(0), count).unwrap().fill(data);
            }
            rack.sum(&mut a[..count], 2);
            reference.sum(&mut b[..count], 2);
            assert_eq!(a, b);
            assert_eq!(a[0], if playing { data } else { [0.; 10] });
            assert_eq!(meters.read(0), reference.monitor.read(0));
        }
    }
    #[test]
    fn delay_keeps_advancing_without_dry_input() {
        let mut p = Project::studio();
        p.tracks[0].effects = Chain {
            delay: true,
            delay_ms: 10.,
            feedback: 0.,
            wet: 1.,
            ..Default::default()
        };
        let mut rack = Rack::new(&p, 8000, Layout::Stereo);
        rack.input(Some(0), 1).unwrap()[0][0] = 0.75;
        rack.sum(&mut [[0.; 10]], 2);
        let mut tail = [[0.; 10]; 80];
        rack.sum(&mut tail, 2);
        assert_eq!(tail[79][0], 0.75);
    }
    #[test]
    fn three_bands_match_their_gain_and_leave_the_other_channel_silent() {
        for (index, hz) in [30., 1000., 18000.].into_iter().enumerate() {
            let mut band = Band::new(index, 6., 48000.);
            let mut peak = 0f32;
            for i in 0..9600 {
                let mut sample = [(std::f32::consts::TAU * hz * i as f32 / 48000.).sin(), 0.];
                band.process(&mut sample);
                assert_eq!(sample[1], 0.);
                if i >= 4800 {
                    peak = peak.max(sample[0].abs());
                }
            }
            assert!((peak - gain(6.)).abs() < 0.02, "{hz} Hz: {peak}");
        }
    }

    #[test]
    fn delay_feedback_reset_and_compression_order() {
        let mut chain = Chain {
            delay: true,
            delay_ms: 1.,
            wet: 0.5,
            feedback: 0.5,
            ..Chain::default()
        };
        let mut fx = Processor::new(chain, 8000., 2);
        let pulse = |fx: &mut Processor, x: f32| {
            let mut frame = [x, 0.];
            fx.process(&mut frame);
            assert_eq!(frame[1], 0.);
            frame[0]
        };
        assert_eq!(pulse(&mut fx, 1.), 0.5);
        for expected in [0.5, 0.25] {
            assert!(fx.ringing());
            for _ in 0..7 {
                assert_eq!(pulse(&mut fx, 0.), 0.);
            }
            assert_eq!(pulse(&mut fx, 0.), expected);
        }
        fx.clear();
        assert!(!fx.ringing());
        for _ in 0..16 {
            assert_eq!(pulse(&mut fx, 0.), 0.);
        }
        chain.compressor = true;
        chain.threshold_db = -12.;
        chain.attack_ms = 0.1;
        let early = pulse(&mut Processor::new(chain, 8000., 2), 1.);
        chain.order.swap(1, 2);
        let late = pulse(&mut Processor::new(chain, 8000., 2), 1.);
        assert!(early < late && late < 0.5);
        chain.order[0] = Stage::Delay;
        assert!(!chain.valid());
    }

    #[test]
    fn timed_eq_targets_selected_tracks_and_follows_seeks_and_jumps() -> anyhow::Result<()> {
        let mut p = Project::empty();
        p.bpm = 120.;
        let id = p.add("tone", 8000, vec![4000; 128], 60, Family::Keys);
        p.patches[id].mode = PlayMode::Loop;
        p.patches[id].points = [0, 0, 128, 128];
        for name in ["a", "b", "c"] {
            let t = p.track(name, id);
            for at in [0., 0.75] {
                p.tracks[t].notes.push(Note {
                    at,
                    key: 60,
                    len: 0.75,
                    strength: 1.,
                    patch: None,
                    pitch_curve: None,
                    articulation: None,
                });
            }
        }
        let eq = Equalizer {
            enabled: true,
            db: [6., 0., 0.],
        };
        p.controls = vec![
            Control {
                beat: 0.5,
                action: Action::Equalizer {
                    easing: crate::spatial::Easing::Jump,
                    tracks: vec![0, 2],
                    eq,
                },
            },
            Control {
                beat: 1.,
                action: Action::Equalizer {
                    easing: crate::spatial::Easing::Jump,
                    tracks: vec![0, 2],
                    eq: Default::default(),
                },
            },
            Control {
                beat: 1.5,
                action: Action::Jump {
                    target: 0.,
                    times: 1,
                },
            },
        ];
        let render = |t, beat, n: usize| -> anyhow::Result<Vec<f32>> {
            let mut player = Player::from_stem(p.clone(), t, 8000)?;
            player.seek(beat);
            player.play();
            let mut out = vec![0.; 16000];
            for chunk in out.chunks_mut(n * 2) {
                player.render_for_playlist(chunk);
            }
            Ok(out)
        };
        let a = render(0, 0., 256)?;
        let b = render(1, 0., 256)?;
        assert_eq!(a, render(2, 0., 193)?);
        assert_eq!(&a[..4000], &b[..4000]);
        assert!(a[5300] > 1.9 * b[5300] && b[5300] > 0.);
        assert_eq!(a[9200], b[9200]);
        assert_eq!(a[13800], b[13800]);
        assert!(render(0, 0.625, 256)?[1800] > 1.9 * render(1, 0.625, 256)?[1800]);
        Ok(())
    }
}
