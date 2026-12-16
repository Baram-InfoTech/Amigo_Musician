//! 같은 발음의 가상 연주자만 모아, 레이어를 합친 다음 상관도에 따른 이득을 적용한다.
use super::{Layout, MixedVoice, gains, mix_frame};
use crate::ensemble::Member;

pub(super) fn same_group(a: &MixedVoice, b: &MixedVoice) -> bool {
    a.voice.id == b.voice.id
        && a.channel == b.channel
        && matches!((&a.part,&b.part),
        (Some(x),Some(y)) if x.member.release==y.member.release)
}

#[derive(Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
struct Power {
    individual: f32,
    combined: f32,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Part {
    member: Member,
    lag: u32,
    waiting: u32,
    off: Option<u32>,
    beats: f64,
    frames: u64,
    layout: Layout,
    center: Option<[f32; 3]>,
    stereo: [f32; 2],
    power: Power,
    alpha: f32,
}
impl Part {
    pub fn new(member: Member, rate: f32) -> Self {
        let lag = (member.delay_ms * rate / 1000.).round() as u32;
        Self {
            member,
            lag,
            waiting: lag,
            off: None,
            beats: 0.,
            frames: 0,
            layout: Layout::Stereo,
            center: None,
            stereo: [0.; 2],
            power: Power::default(),
            alpha: 1. - (-1. / (0.08 * rate)).exp(),
        }
    }
    pub fn seat(&self) -> u8 {
        self.member.seat
    }
    pub fn place(
        &mut self,
        layout: Layout,
        center: Option<[f32; 3]>,
        stereo: [f32; 2],
    ) -> [f32; 8] {
        self.layout = layout;
        self.center = center;
        self.stereo = stereo;
        self.levels()
    }
    fn levels(&self) -> [f32; 8] {
        let mut gain = self.member.gain();
        let pos = self.member.position(self.center);
        let levels = gains(self.layout, pos, self.stereo);
        // 폭만 넓힐 때 채널의 기준 거리까지 멀어져 전체가 작아지지 않게 한다.
        if pos != self.center {
            let power = |g: [f32; 8]| g.iter().map(|v| v * v).sum::<f32>();
            let out = power(levels);
            if out > 1e-20 {
                gain *= (power(gains(self.layout, self.center, self.stereo)) / out).sqrt();
            }
        }
        levels.map(|v| v * gain)
    }
    // 각 연주자의 어택과 해제를 동일한 프레임 수만큼 늦춘다.
    pub fn defer_off(&mut self) -> bool {
        if self.lag == 0 {
            return false;
        }
        self.off.get_or_insert(self.lag);
        true
    }
}

fn next(v: &mut MixedVoice, frame: &mut [f32; 10], channels: usize) {
    if v.finished {
        return;
    }
    let p = v.part.as_mut().unwrap();
    if let Some(count) = &mut p.off {
        if *count == 0 {
            v.voice.off();
            p.off = None;
        } else {
            *count -= 1;
        }
    }
    if p.frames.is_multiple_of(64) || v.voice.age == 0 && p.waiting == 0 {
        v.voice.detune = p.member.update(p.beats, v.voice.age as f32 / v.voice.rate);
        v.gain.set(p.levels(), 64);
    }
    p.beats += v.voice.tick_step / 24.;
    p.frames += 1;
    if p.waiting > 0 {
        p.waiting -= 1;
        return;
    }
    v.finished = !mix_frame(v, frame, channels);
}

pub(super) fn mix(group: &mut [MixedVoice], output: &mut [[f32; 10]], channels: usize) {
    let first = group[0].part.as_ref().unwrap();
    let mut power = first.power;
    let alpha = first.alpha;
    for dst in output {
        let mut sum = [0.; 10];
        let mut individual = 0.;
        for player in group
            .chunk_by_mut(|a, b| a.part.as_ref().unwrap().seat() == b.part.as_ref().unwrap().seat())
        {
            let mut frame = [0.; 10];
            for v in player {
                next(v, &mut frame, channels);
            }
            for i in 0..channels {
                sum[i] += frame[i];
                individual += frame[i] * frame[i];
            }
            sum[8] += frame[8];
            sum[9] += frame[9];
        }
        // 동일 파형은 진폭이 N배로 쌓인다. 완전히 분리된 파형은 N배의 에너지를
        // 이미 가지므로 감쇠하지 않는다. 역위상 상쇄를 큰 증폭으로 보상하지 않는다.
        let combined = sum[..channels].iter().map(|x| x * x).sum::<f32>();
        power.individual += alpha * (individual - power.individual);
        power.combined += alpha * (combined - power.combined);
        let f = group
            .iter()
            .find(|v| !v.finished)
            .unwrap_or(&group[0])
            .part
            .as_ref()
            .unwrap()
            .member
            .frame;
        let natural = if power.combined > power.individual && power.combined > 1e-20 {
            (power.individual / power.combined).sqrt()
        } else {
            1.
        };
        let mut scale = 1. + (natural - 1.) * f.correction;
        if f.matched > 0. {
            scale *= 1. + (1. / f.count.sqrt() - 1.) * f.matched;
        }
        for i in 0..channels {
            dst[i] += sum[i] * scale;
        }
        dst[8] += sum[8] * scale;
        dst[9] += sum[9] * scale;
    }
    // 첫 보이스가 끝나거나 빼앗겨도 다음 블록의 검출기를 이어간다.
    for v in group {
        v.part.as_mut().unwrap().power = power;
    }
}
