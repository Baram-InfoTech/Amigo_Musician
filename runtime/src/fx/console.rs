//! 채널 → 그룹 → 마스터의 단방향 합산. 보조 버스와 검출 신호는 역류하지 않는다.
use super::{Band, Chain, Graph, Processor};
use crate::mixer::BLOCK;
use serde::{Deserialize, Serialize};
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering::Relaxed},
};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Insert {
    Peak { hz: f32, q: f32, db: f32 },
    LowPass(f32),
    HighPass(f32),
    Compressor(super::Compressor),
    Multiband(super::Split),
    Gain(f32),
    Delay(super::Delay),
    Room { decay: f32, wet: f32 },
    Chorus(f32),
    Flanger(f32),
    Width(f32),
    Saturation(f32),
    Gate(f32),
    Limit(f32),
    Crush(u8),
}
impl Insert {
    // 파라미터를 바꿀 때만 변환한다. 샘플마다 같은 지수와 쌍곡함수를 다시 계산하지 않는다.
    fn scale(self) -> f32 {
        match self {
            Self::Gain(db) | Self::Limit(db) | Self::Gate(db) => super::gain(db),
            Self::Saturation(d) => d.tanh(),
            _ => 1.,
        }
    }
    /// 편집기의 그래프도 실제 필터 계수를 사용한다. 정적 응답이 없는 효과는 제외한다.
    pub fn response(self, rate: f32) -> Option<impl Fn(f32) -> f32> {
        if !matches!(
            self,
            Self::Peak { .. } | Self::LowPass(_) | Self::HighPass(_)
        ) {
            return None;
        }
        let [a, b, c, d, e] = Slot::new(self, rate, 2).filter.coefficients.map(f64::from);
        Some(move |hz: f32| {
            let (s, q) = (std::f64::consts::TAU * f64::from(hz) / f64::from(rate)).sin_cos();
            let power = |a: f64, b: f64, c: f64| ((a + c) * q + b).powi(2) + ((a - c) * s).powi(2);
            (10. * (power(a, b, c).max(1e-24) / power(1., d, e).max(1e-24)).log10()) as f32
        })
    }
    pub fn valid(self) -> bool {
        match self {
            Self::Peak { hz, q, db } => {
                (20.0..=20000.).contains(&hz)
                    && (0.1..=12.).contains(&q)
                    && (-24.0..=24.).contains(&db)
            }
            Self::LowPass(f) | Self::HighPass(f) => (20.0..=20000.).contains(&f),
            Self::Multiband(s) => s.valid(),
            Self::Gain(db) => (-60.0..=24.).contains(&db),
            Self::Compressor(c) => c.valid(),
            Self::Delay(d) => d.valid(),
            Self::Room { decay, wet } => (0.1..=6.).contains(&decay) && (0.0..=1.).contains(&wet),
            Self::Chorus(v) | Self::Flanger(v) => (0.0..=1.).contains(&v),
            Self::Width(v) => (0.0..=2.).contains(&v),
            Self::Saturation(v) => (1.0..=12.).contains(&v),
            Self::Gate(v) | Self::Limit(v) => (-80.0..=0.).contains(&v),
            Self::Crush(v) => (2..=16).contains(&v),
        }
    }
}
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Route {
    #[serde(default, skip_serializing_if = "Graph::empty")]
    pub graph: Graph,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frozen_to: Option<usize>,
    pub group: Option<usize>,
    pub sidechain: Option<usize>,
    pub send: f32,
    pub sends: [f32; 3],
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub curves: Vec<Vec<super::InsertPoint>>,
    pub inserts: Vec<Insert>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Group {
    #[serde(default, skip_serializing_if = "Graph::empty")]
    pub graph: Graph,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub curves: Vec<Vec<super::InsertPoint>>,
    pub name: String,
    pub level: f32,
    pub inserts: Vec<Insert>,
}
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Console {
    #[serde(skip_serializing_if = "Graph::empty")]
    pub master_graph: Graph,
    #[serde(skip_serializing_if = "no_graphs")]
    pub return_graphs: [Graph; 4],
    pub tracks: Vec<Route>,
    pub groups: Vec<Group>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub master_curves: Vec<Vec<super::InsertPoint>>,
    #[serde(skip_serializing_if = "returns_static")]
    pub return_curves: [Vec<Vec<super::InsertPoint>>; 4],
    pub master: Vec<Insert>,
    pub aux: Vec<Insert>,
    pub extra: [Vec<Insert>; 3],
    pub impulse: Option<usize>,
}
fn no_graphs(v: &[Graph; 4]) -> bool {
    v.iter().all(Graph::empty)
}
fn returns_static(v: &[Vec<Vec<super::InsertPoint>>; 4]) -> bool {
    v.iter().all(Vec::is_empty)
}
impl Console {
    pub fn automated(&self) -> bool {
        !self.master_curves.is_empty()
            || !returns_static(&self.return_curves)
            || self.tracks.iter().any(|r| !r.curves.is_empty())
            || self.groups.iter().any(|g| !g.curves.is_empty())
    }
    pub fn empty(&self) -> bool {
        self.tracks.is_empty()
            && self.master.is_empty()
            && self.groups.is_empty()
            && self.aux.is_empty()
            && self.extra.iter().all(Vec::is_empty)
            && self.impulse.is_none()
    }
    pub fn remove(&mut self, id: usize) {
        if id < self.tracks.len() {
            self.tracks.remove(id);
        }
        for r in &mut self.tracks {
            remap(&mut r.sidechain, id);
            remap(&mut r.frozen_to, id);
        }
    }
    pub fn remove_group(&mut self, id: usize) {
        self.groups.remove(id);
        for r in &mut self.tracks {
            remap(&mut r.group, id);
        }
    }
    pub fn valid(&self, n: usize) -> bool {
        if self.tracks.len() > n || self.groups.len() > 64 {
            return false;
        }
        let mut memory = 0.;
        let mut valid = |list: &[Insert], curves: &[Vec<super::InsertPoint>]| {
            list.len() <= 32
                && curves.len() <= list.len()
                && curves.iter().zip(list).all(|(keys, base)| {
                    keys.windows(2).all(|w| w[0].beat < w[1].beat)
                        && keys.iter().all(|k| {
                            k.beat >= 0.
                                && k.beat.is_finite()
                                && k.value.valid()
                                && std::mem::discriminant(&k.value) == std::mem::discriminant(base)
                        })
                })
                && list.iter().enumerate().all(|(i, &slot)| {
                    memory += match slot {
                        Insert::Delay(_) if curves.get(i).is_some_and(|k| !k.is_empty()) => 1000.,
                        Insert::Delay(d) => d.delay_ms,
                        Insert::Room { .. } => 180.,
                        Insert::Chorus(_) | Insert::Flanger(_) => 50.,
                        _ => 0.,
                    };
                    slot.valid() && memory <= 32000.
                })
        };
        self.master_graph.valid(self.master.len())
            && self.return_graphs[0].valid(self.aux.len())
            && self
                .extra
                .iter()
                .zip(&self.return_graphs[1..])
                .all(|(v, g)| g.valid(v.len()))
            && valid(&self.master, &self.master_curves)
            && valid(&self.aux, &self.return_curves[0])
            && self
                .extra
                .iter()
                .zip(&self.return_curves[1..])
                .all(|(v, k)| valid(v, k))
            && self.groups.iter().all(|g| {
                g.name.len() <= 512
                    && (0.0..=2.).contains(&g.level)
                    && g.graph.valid(g.inserts.len())
                    && valid(&g.inserts, &g.curves)
            })
            && self.tracks.iter().enumerate().all(|(i, r)| {
                r.group.is_none_or(|v| v < self.groups.len())
                    && r.frozen_to.is_none_or(|v| v < n && v > i)
                    && r.sidechain.is_none_or(|v| v < n && v != i)
                    && (0.0..=1.).contains(&r.send)
                    && r.sends.iter().all(|v| (0.0..=1.).contains(v))
                    && r.graph.valid(r.inserts.len())
                    && valid(&r.inserts, &r.curves)
            })
    }
}
fn remap(index: &mut Option<usize>, id: usize) {
    *index = index.and_then(|v| {
        if v == id {
            None
        } else {
            Some(v - usize::from(v > id))
        }
    });
}

#[derive(Clone, Default)]
pub struct Meters(Arc<[[AtomicU32; 2]]>);
impl Meters {
    pub fn enabled(&self) -> bool {
        !self.0.is_empty()
    }
    pub fn new(n: usize) -> Self {
        Self((0..n).map(|_| Default::default()).collect())
    }
    pub fn read(&self, i: usize) -> [f32; 2] {
        self.0.get(i).map_or([0.; 2], |v| {
            std::array::from_fn(|j| f32::from_bits(v[j].load(Relaxed)))
        })
    }
    pub(super) fn measure(&self, i: usize, frames: &[[f32; 10]], ch: usize, rate: f32) {
        if i >= self.0.len() {
            return;
        }
        let (mut peak, mut sum) = (0f32, 0f32);
        for v in frames.iter().flat_map(|f| &f[..ch]) {
            peak = peak.max(v.abs());
            sum += v * v;
        }
        self.update(i, frames.len(), rate, peak, sum, (frames.len() * ch).max(1));
    }
    pub(super) fn decay(&self, i: usize, frames: usize, rate: f32) {
        self.update(i, frames, rate, 0., 0., 1);
    }
    fn update(&self, i: usize, frames: usize, rate: f32, peak: f32, sum: f32, samples: usize) {
        if let Some(out) = self.0.get(i) {
            let [p, r] = self.read(i);
            let dt = frames as f32 / rate;
            let decay = (-dt / 0.3).exp();
            let rms = (decay * r * r + (1. - decay) * sum / samples as f32).sqrt();
            out[0].store(peak.max(p * (-dt / 0.5).exp()).to_bits(), Relaxed);
            out[1].store(rms.to_bits(), Relaxed);
        }
    }
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Line {
    buf: Vec<[f32; 8]>,
    pos: usize,
    feedback: f32,
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Slot {
    base: Insert,
    linear_gain: f32,
    keys: Vec<super::InsertPoint>,
    effect: Insert,
    filter: Band,
    bands: Option<Box<super::multiband::Bands>>,
    dynamics: Option<Box<Processor>>,
    lines: Vec<Line>,
    rate: f32,
    phase: f32,
    tail: usize,
    env: f32,
}
impl Slot {
    fn new(effect: Insert, rate: f32, ch: usize) -> Self {
        use Insert::*;
        let mut slot = Self {
            effect,
            base: effect,
            linear_gain: effect.scale(),
            keys: vec![],
            rate,
            filter: Band::default(),
            bands: None,
            dynamics: None,
            lines: vec![],
            phase: 0.,
            tail: 0,
            env: 0.,
        };
        let line = |seconds: f32, feedback| Line {
            buf: vec![[0.; 8]; (seconds * rate).round() as usize],
            pos: 0,
            feedback,
        };
        match effect {
            Peak { hz, .. } | HighPass(hz) | LowPass(hz) => {
                let (s, c) = (std::f32::consts::TAU * hz.min(rate * 0.45) / rate).sin_cos();
                let alpha = s * std::f32::consts::FRAC_1_SQRT_2;
                let (b0, b1, b2, a0, a2) = match effect {
                    Peak { db, q, .. } => {
                        let a = super::gain(db * 0.5);
                        let k = s / (2. * q);
                        (1. + k * a, -2. * c, 1. - k * a, 1. + k / a, 1. - k / a)
                    }
                    HighPass(_) => (
                        (1. + c) * 0.5,
                        -1. - c,
                        (1. + c) * 0.5,
                        1. + alpha,
                        1. - alpha,
                    ),
                    _ => (
                        (1. - c) * 0.5,
                        1. - c,
                        (1. - c) * 0.5,
                        1. + alpha,
                        1. - alpha,
                    ),
                };
                slot.filter.coefficients = [b0 / a0, b1 / a0, b2 / a0, -2. * c / a0, a2 / a0];
            }
            Multiband(s) => slot.bands = Some(Box::new(super::multiband::Bands::new(s, rate, ch))),
            Compressor(_) | Delay(_) => {
                let mut chain = Chain::default();
                if let Compressor(c) = effect {
                    chain.set_compression(c)
                }
                if let Delay(d) = effect {
                    chain.set_echo(d)
                }
                slot.dynamics = Some(Box::new(Processor::new(chain, rate, ch)));
            }
            Room { decay, .. } => {
                // 서로 다른 길이의 반사 경로. decay는 -60 dB에 도달하는 시간(초)이다.
                for t in [0.0297, 0.0371, 0.0411, 0.0437] {
                    slot.lines.push(line(t, 0.001f32.powf(t / decay)));
                }
            }
            Chorus(_) | Flanger(_) => slot.lines.push(line(0.04, 0.)),
            _ => {}
        }
        slot
    }
    fn process(&mut self, x: &mut [f32], key: Option<f32>) {
        use Insert::*;
        self.tail = self.tail.saturating_sub(1);
        match self.effect {
            Peak { .. } | HighPass(_) | LowPass(_) => self.filter.process(x),
            Gain(_) => {
                let g = self.linear_gain;
                for v in x {
                    *v *= g;
                }
            }
            Multiband(_) => self.bands.as_mut().unwrap().process(x),
            Compressor(_) | Delay(_) => self.dynamics.as_mut().unwrap().keyed(x, key),
            Width(w) => {
                if let Some(p) = x.get_mut(..2) {
                    let mid = (p[0] + p[1]) * 0.5;
                    let side = (p[0] - p[1]) * 0.5 * w;
                    p[0] = mid + side;
                    p[1] = mid - side;
                }
            }
            Saturation(d) => {
                for v in x {
                    *v = (*v * d).tanh() / self.linear_gain;
                }
            }
            Crush(bits) => {
                let n = (1u32 << (bits - 1)) as f32;
                for v in x {
                    *v = (*v * n).round() / n;
                }
            }
            Limit(_) => {
                let a = self.linear_gain;
                for v in x {
                    *v = v.clamp(-a, a);
                }
            }
            Gate(_) => {
                let peak = x.iter().map(|s| s.abs()).fold(0., f32::max);
                let open = peak > self.linear_gain;
                let k = if open { 800. } else { 15. };
                self.env += (u8::from(open) as f32 - self.env) * k / self.rate;
                for v in x {
                    *v *= self.env;
                }
            }
            Room { decay, wet } => {
                let mut reflected = [0.; 8];
                for line in &mut self.lines {
                    let tap = &mut line.buf[line.pos];
                    for (i, &v) in x.iter().enumerate() {
                        reflected[i] += tap[i] * 0.25;
                        tap[i] = v + tap[i] * line.feedback;
                    }
                    line.pos = (line.pos + 1) % line.buf.len();
                }
                for (v, r) in x.iter_mut().zip(reflected) {
                    if v.abs() > 1e-6 && wet > 0. {
                        self.tail = ((decay + 0.05) * self.rate) as usize;
                    }
                    *v += wet * (r - *v);
                }
            }
            Chorus(wet) | Flanger(wet) => {
                let line = &mut self.lines[0];
                let len = line.buf.len();
                let (center, depth) = if matches!(self.effect, Chorus(_)) {
                    (0.018, 0.004)
                } else {
                    (0.003, 0.0025)
                };
                for (i, v) in x.iter_mut().enumerate() {
                    let d = (center + depth * (self.phase + i as f32 * 1.57).sin()) * self.rate;
                    let j = (line.pos + len - d as usize) % len;
                    let val = line.buf[j][i] * (1. - d.fract())
                        + line.buf[(j + len - 1) % len][i] * d.fract();
                    line.buf[line.pos][i] = *v;
                    if v.abs() > 1e-6 {
                        self.tail = len
                    }
                    *v += wet * (val - *v);
                }
                self.phase =
                    (self.phase + std::f32::consts::TAU * 0.42 / self.rate) % std::f32::consts::TAU;
                line.pos = (line.pos + 1) % len;
            }
        }
    }
}

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Strip(Vec<Slot>, Graph);
impl Strip {
    pub fn empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn new(list: &[Insert], rate: f32, ch: usize) -> Self {
        Self(
            list.iter().map(|s| Slot::new(*s, rate, ch)).collect(),
            Graph::default(),
        )
    }
    pub fn automated(
        list: &[Insert],
        curves: &[Vec<super::InsertPoint>],
        graph: &Graph,
        rate: f32,
        ch: usize,
    ) -> Self {
        let mut strip = Self::new(list, rate, ch);
        if graph.valid(list.len()) {
            strip.1 = graph.clone();
        }
        for (slot, keys) in strip.0.iter_mut().zip(curves) {
            slot.keys.clone_from(keys);
            if !keys.is_empty() && matches!(slot.base, Insert::Delay(_)) {
                slot.dynamics
                    .as_mut()
                    .unwrap()
                    .buffer
                    .resize(rate as usize * ch, 0.);
            }
        }
        strip
    }
    pub fn automate(&mut self, beat: f64, smooth: bool) {
        use Insert::*;
        for slot in &mut self.0 {
            if slot.keys.is_empty() {
                continue;
            }
            let next = super::automation::insert_at(&slot.keys, slot.base, beat);
            if next == slot.effect {
                continue;
            }
            slot.effect = next;
            slot.linear_gain = next.scale();
            match next {
                Peak { .. } | HighPass(_) | LowPass(_) => {
                    // 필터만 다시 계산한다. 이 세 종류는 새 지연 버퍼가 없다.
                    slot.filter.coefficients = Slot::new(next, slot.rate, 2).filter.coefficients;
                }
                Multiband(s) => slot.bands.as_mut().unwrap().configure(s, slot.rate),
                Delay(_) | Compressor(_) => {
                    let mut chain = Chain::default();
                    if let Delay(d) = next {
                        chain.set_echo(d);
                    }
                    if let Compressor(c) = next {
                        chain.set_compression(c);
                    }
                    slot.dynamics.as_mut().unwrap().configure(chain, smooth);
                }
                Room { decay, .. } => {
                    for l in &mut slot.lines {
                        l.feedback = 0.001f32.powf(l.buf.len() as f32 / slot.rate / decay);
                    }
                }
                _ => {}
            }
        }
    }
    pub fn process(&mut self, x: &mut [f32], key: Option<f32>) {
        if !self.1.empty() {
            let mut results = [[0.; 8]; 33];
            results[0][..x.len()].copy_from_slice(x);
            for (i, slot) in self.0.iter_mut().enumerate() {
                self.1.mix(i, &results, x);
                slot.process(x, key);
                results[i + 1][..x.len()].copy_from_slice(x);
            }
            self.1.mix(self.0.len(), &results, x);
            return;
        }
        for slot in &mut self.0 {
            slot.process(x, key);
        }
    }
    pub fn clear(&mut self) {
        for s in &mut self.0 {
            s.filter.state = [[0.; 2]; 8];
            s.tail = 0;
            s.env = 0.;
            if let Some(b) = &mut s.bands {
                b.clear();
            }
            s.phase = 0.;
            for l in &mut s.lines {
                l.buf.fill([0.; 8]);
                l.pos = 0;
            }
            if let Some(p) = &mut s.dynamics {
                p.clear();
            }
        }
    }
    pub fn inherit(&mut self, old: &mut Self) {
        for (s, t) in self.0.iter_mut().zip(&mut old.0) {
            if s.base == t.base && s.keys == t.keys {
                std::mem::swap(s, t);
            }
        }
    }
    pub fn ringing(&self) -> bool {
        self.0
            .iter()
            .any(|s| s.tail > 0 || s.dynamics.as_ref().is_some_and(|p| p.ringing()))
    }
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Return {
    pub strip: Strip,
    pub volume: f32,
    #[serde(skip, default = "empty_return")]
    pub pcm: Box<[[f32; 10]; BLOCK]>,
}
fn empty_return() -> Box<[[f32; 10]; BLOCK]> {
    Box::new(super::empty_bus())
}
impl Return {
    pub fn new(
        list: &[Insert],
        curves: &[Vec<super::InsertPoint>],
        graph: &Graph,
        volume: f32,
        rate: f32,
        ch: usize,
    ) -> Self {
        Self {
            strip: Strip::automated(list, curves, graph, rate, ch),
            volume,
            pcm: Box::new([[0.; 10]; BLOCK]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fx::{Curve, MixAutomation, Rack},
        project::{Action, Control, MixParameter, Project},
        spatial::{Easing, Layout},
    };
    fn group(level: f32) -> Group {
        Group {
            graph: Default::default(),
            name: "현악".into(),
            curves: vec![],
            level,
            inserts: vec![],
        }
    }
    #[test]
    fn automated_scale_matches_a_fresh_insert() {
        for (start, end) in [
            (Insert::Limit(-18.), Insert::Limit(-3.)),
            (Insert::Gate(-40.), Insert::Gate(-1.)),
            (Insert::Gain(-12.), Insert::Gain(2.)),
            (Insert::Saturation(1.), Insert::Saturation(8.)),
        ] {
            let mut strip = Strip::automated(
                &[start],
                &[vec![super::super::InsertPoint {
                    beat: 1.,
                    value: end,
                    curve: Easing::Jump,
                }]],
                &Graph::default(),
                48000.,
                2,
            );
            strip.automate(1., false);
            let mut a = [0.4, -0.9];
            let mut b = a;
            strip.process(&mut a, None);
            Slot::new(end, 48000., 2).process(&mut b, None);
            assert_eq!(a, b);
        }
    }
    #[test]
    fn group_and_send_are_parallel_and_master_is_last() {
        let mut p = Project::studio();
        let c = &mut p.song_info.console;
        c.groups.push(group(0.5));
        c.tracks.push(Route {
            group: Some(0),
            send: 0.25,
            inserts: vec![Insert::Width(0.5); 2],
            ..Default::default()
        });
        c.aux.push(Insert::Width(1.));
        c.master.push(Insert::Limit(-12.));
        assert!(c.valid(4));
        let meters = Meters::new(6);
        let mut rack = Rack::monitored(&p, 48000, Layout::Stereo, meters.clone());
        rack.input(Some(0), 1).unwrap()[0][0] = 1.;
        let mut buf = [[0.; 10]];
        rack.sum(&mut buf, 2);
        assert_eq!(&buf[0][..2], &[0.625 * 0.75, 0.375 * 0.75]);
        assert_eq!(meters.read(0)[0], 0.625);
        assert_eq!(meters.read(4)[0], 0.3125);
        assert_eq!(meters.read(5)[0], 0.15625);
        rack.process_master(&mut buf[0][..2], 0);
        assert!((buf[0][0] - 0.251189).abs() < 1e-5);
    }
    #[test]
    fn insert_curve_follows_clock_seek_and_validates_targets() {
        use super::super::InsertPoint;
        let mut p = Project::studio();
        let mut route = Route {
            inserts: vec![Insert::Width(0.)],
            curves: vec![vec![InsertPoint {
                beat: 4.,
                value: Insert::Width(2.),
                curve: Easing::EaseIn,
            }]],
            ..Default::default()
        };
        p.song_info.console.tracks.push(route.clone());
        let mut rack = Rack::new(&p, 48000, Layout::Stereo);
        for (beat, left) in [(4., 1.5), (0., 0.5), (2., 0.75)] {
            rack.set_clock(beat, 120.);
            rack.input(Some(0), 1).unwrap()[0][0] = 1.;
            let mut buf = [[0.; 10]];
            rack.sum(&mut buf, 2);
            assert_eq!(buf[0][0], left);
        }
        route.curves[0][0].value = Insert::Limit(-4.);
        p.song_info.console.tracks[0] = route;
        assert!(p.validate().is_err());
    }
    #[test]
    fn group_returns_and_master_follow_same_clock() {
        use super::super::InsertPoint;
        for target in 0..6 {
            let mut p = Project::studio();
            let c = &mut p.song_info.console;
            let mut route = Route::default();
            let list = vec![Insert::Width(0.)];
            let keys = vec![vec![InsertPoint {
                beat: 4.,
                value: Insert::Width(2.),
                curve: Easing::EaseIn,
            }]];
            match target {
                0 => {
                    c.master = list;
                    c.master_curves = keys;
                }
                1 => {
                    let mut g = group(1.);
                    g.inserts = list;
                    g.curves = keys;
                    c.groups.push(g);
                    route.group = Some(0);
                }
                i => {
                    let k = i - 2;
                    c.return_curves[k] = keys;
                    if k == 0 {
                        c.aux = list;
                        route.send = 1.;
                    } else {
                        c.extra[k - 1] = list;
                        route.sends[k - 1] = 1.;
                    }
                }
            }
            c.tracks.push(route);
            assert!(c.valid(1) && c.automated());
            let data = serde_json::to_vec(c).unwrap();
            assert_eq!(*c, serde_json::from_slice::<Console>(&data).unwrap());
            let mut rack = Rack::new(&p, 48000, Layout::Stereo);
            for (beat, expected) in [(4., 1.5), (0., 0.5), (2., 0.75)] {
                rack.set_clock(beat, 120.);
                let mut buf = [[0.; 10]];
                if target == 0 {
                    buf[0][0] = 1.;
                } else {
                    rack.input(Some(0), 1).unwrap()[0][0] = 1.;
                    rack.sum(&mut buf, 2);
                }
                rack.process_master(&mut buf[0][..2], 0);
                assert_eq!(buf[0][0], expected + if target >= 2 { 1. } else { 0. });
            }
        }
        let mut c = Console::default();
        c.return_curves[3].push(vec![]);
        assert!(!c.valid(1));
    }

    #[test]
    fn independent_returns_mix_and_remap_ir() {
        let mut p = Project::studio();
        let c = &mut p.song_info.console;
        c.tracks.push(Route {
            sends: [0.25, 0.5, 1.],
            ..Default::default()
        });
        for chain in &mut c.extra {
            chain.push(Insert::Width(1.));
        }
        let mut rack = Rack::new(&p, 48000, Layout::Stereo);
        rack.input(Some(0), 1).unwrap()[0][0] = 1.;
        let mut buf = [[0.; 10]];
        rack.sum(&mut buf, 2);
        assert_eq!(buf[0][0], 2.75);
        p.song_info.console.impulse = Some(1);
        p.remove_patch(0, 1);
        assert_eq!(p.song_info.console.impulse, Some(0));
        p.remove_patch(0, 1);
        assert_eq!(p.song_info.console.impulse, None);
    }
    #[test]
    fn sidechain_uses_other_track_before_group_attenuation() {
        let mut p = Project::studio();
        p.song_info.console.groups.push(group(0.));
        p.song_info.console.tracks = vec![
            Route {
                sidechain: Some(1),
                ..Default::default()
            },
            Route {
                group: Some(0),
                ..Default::default()
            },
        ];
        p.tracks[0].effects = Chain {
            compressor: true,
            threshold_db: -25.,
            attack_ms: 0.1,
            ratio: 10.,
            ..Default::default()
        };
        let mut rack = Rack::new(&p, 48000, Layout::Stereo);
        for v in rack.input(Some(0), BLOCK).unwrap() {
            v[0] = 0.01;
        }
        for v in rack.input(Some(1), BLOCK).unwrap() {
            v[1] = 1.;
        }
        let mut buf = [[0.; 10]; BLOCK];
        rack.sum(&mut buf, 2);
        assert!(buf[BLOCK - 1][0] < 0.002);
        assert_eq!(buf[BLOCK - 1][1], 0.);
    }
    #[test]
    fn reverb_tail_is_cleared_on_seek() {
        let mut strip = Strip::new(
            &[Insert::Room {
                decay: 0.5,
                wet: 1.,
            }],
            48000.,
            2,
        );
        strip.process(&mut [1., 0.], None);
        assert!(strip.ringing());
        let mut peak = 0f32;
        for _ in 0..2400 {
            let mut x = [0.; 2];
            strip.process(&mut x, None);
            peak = peak.max(x[0]);
        }
        assert!(peak > 0.2);
        strip.clear();
        assert!(!strip.ringing());
        for _ in 0..2400 {
            let mut x = [0.; 2];
            strip.process(&mut x, None);
            assert_eq!(x, [0.; 2]);
        }
    }
    #[test]
    fn routing_deletion_preserves_indexes_and_rejects_invalid_data() {
        let mut c = Console {
            groups: vec![group(0.), group(1.)],
            tracks: vec![Route {
                group: Some(1),
                sidechain: Some(2),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert!(c.valid(3));
        c.remove(1);
        c.remove_group(0);
        assert_eq!(c.tracks[0].sidechain, Some(1));
        assert_eq!(c.tracks[0].group, Some(0));
        c.remove(1);
        c.remove_group(0);
        assert_eq!(c.tracks[0], Route::default());
        c.tracks[0].sidechain = Some(0);
        assert!(!c.valid(1));
        c.tracks[0].sidechain = None;
        c.master = vec![Insert::Chorus(1.); 33];
        assert!(!c.valid(1));
    }
    #[test]
    fn curve_and_transport_agree_even_after_seeking() {
        let mut p = Project::empty();
        let key = |percent, easing| Action::Mix {
            parameter: MixParameter::Pan,
            tracks: vec![0, 1],
            percent,
            easing,
        };
        p.song_info.initial_controls.push(key(20., Easing::Jump));
        for easing in Easing::ALL {
            p.controls = vec![Control {
                beat: 4.,
                action: key(80., easing),
            }];
            let curve = Curve::new(&p, 0, MixParameter::Pan);
            let motion = MixAutomation::new(&p);
            for t in [0.75, 0.25, 0.5] {
                let b = t as f64 * 4.;
                let expected = 20. + 60. * easing.amount(t);
                assert!((curve.value(b) - expected).abs() < 1e-4);
                let mut targets = vec![];
                motion.update(b, |id, _, v| {
                    targets.push(id);
                    assert!((v - expected).abs() < 1e-4);
                });
                targets.sort();
                if easing == Easing::Jump {
                    assert!(targets.is_empty());
                } else {
                    assert_eq!(targets, vec![0, 1]);
                }
            }
            assert_eq!(curve.value(4.), 80.);
        }
        assert!(!MixParameter::Pedal.continuous());
        assert!(!MixParameter::MidiCc(64).continuous());
    }
}

#[cfg(test)]
mod production_tests {
    use super::*;
    use crate::{
        fx::{InsertPoint, Split},
        spatial::Easing,
    };
    #[test]
    fn parallel_nodes_rewire_on_insert_and_remove() {
        let mut g = Graph::default();
        for (src, to) in [(0, 1), (1, 1), (1, 2)] {
            g.toggle(2, src, to);
        }
        assert_eq!([g.mask(0), g.mask(1), g.mask(2)], [1, 1, 6]);
        let effects = [Insert::Gain(6.), Insert::Gain(-6.)];
        let mut s = Strip::automated(&effects, &[], &g, 48000., 2);
        let mut x = [1., -1.];
        s.process(&mut x, None);
        let v = (10f32.powf(0.3) + 10f32.powf(-0.3)) / 2.;
        assert!((x[0] - v).abs() < 1e-5 && (x[1] + v).abs() < 1e-5);
        g.append(2, &Graph::default(), 1);
        assert!(g.valid(3));
        assert_eq!(g.mask(2), 6);
        assert_eq!(g.mask(3), 8);
        g.remove(0);
        assert!(g.valid(2));
        assert_eq!(g.mask(1), 3);
        g.remove(0);
        assert!(g.empty());
        for raw in ["[2,1]", "[0,1]", "[1,4]", "[1]"] {
            assert!(!serde_json::from_str::<Graph>(raw).unwrap().valid(1));
        }
    }
    #[test]
    fn response_and_band_automation_follow_all_curves() {
        let eq = Insert::Peak {
            hz: 1000.,
            q: 1.,
            db: 6.,
        };
        let response = eq.response(48000.).unwrap();
        assert!((response(1000.) - 6.).abs() < 0.01 && response(40.).abs() < 0.05);
        let mut a = Split::default();
        for c in &mut a.bands {
            c.enabled = false;
        }
        let mut b = Split {
            low: 500.,
            high: 1000.,
            ..a
        };
        b.bands[0].enabled = true;
        b.bands[0].threshold_db = -40.;
        b.bands[0].ratio = 8.;
        for curve in Easing::ALL {
            let target = [Insert::Multiband(b), Insert::Gain(-6.), eq];
            let keys = target.map(|value| {
                vec![InsertPoint {
                    beat: 4.,
                    value,
                    curve,
                }]
            });
            let mut s = Strip::automated(
                &[
                    Insert::Multiband(a),
                    Insert::Gain(0.),
                    Insert::Peak {
                        hz: 400.,
                        q: 0.5,
                        db: 0.,
                    },
                ],
                &keys,
                &Graph::default(),
                48000.,
                2,
            );
            for j in 0..=64 {
                s.automate(j as f64 / 16., false);
                for slot in &s.0 {
                    assert!(slot.effect.valid());
                }
                let mut x = [0.4, -0.2];
                s.process(&mut x, None);
                assert!(x.iter().all(|v| v.is_finite()));
            }
            for (slot, v) in s.0.iter().zip(target) {
                assert_eq!(slot.effect, v);
            }
        }
        let mut dry = Strip::new(&[Insert::Multiband(a)], 48000., 2);
        let mut wet = Strip::new(&[Insert::Multiband(b)], 48000., 2);
        let mut x = [0.; 2];
        for i in 0..12000 {
            let mut y = [0.6, if i % 2 == 0 { 0.6 } else { -0.6 }];
            x = y;
            dry.process(&mut y, None);
            assert!((y[0] - x[0]).abs() < 1e-6 && (y[1] - x[1]).abs() < 1e-6);
            wet.process(&mut x, None);
        }
        assert!(x[0].abs() < 0.05 && x[1].abs() > 0.5, "{x:?}");
    }
}
