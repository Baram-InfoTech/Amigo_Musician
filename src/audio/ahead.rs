//! 대기·연주·녹음은 장치에서 바로 처리한다. 악보 재생 동안에는 같은 믹서를
//! 작업 스레드로 옮기고 실제 소비한 PCM의 위치만 편집기에 알린다.
use super::*;
use amm_runtime::{
    lookahead::Lookahead,
    mixer::{RenderMode, VoicePolicy, VoiceStats},
};
use std::{
    collections::VecDeque,
    sync::{Condvar, atomic::AtomicUsize},
    thread,
    time::Instant,
};

const N: usize = 256;
#[derive(Default)]
pub struct Control {
    pub live: AtomicUsize, // 0 자동, usize::MAX 무제한
    pub threads: AtomicUsize,
    pub ahead_ms: AtomicUsize,
    pub stats: Mutex<VoiceStats>,
    pub queued: AtomicUsize,
    pub buffering: std::sync::atomic::AtomicBool,
    pub filled: std::sync::atomic::AtomicU8,
    pub underruns: AtomicUsize,
    pulse: AtomicUsize,
}

impl Control {
    // 박 번호와 밝기를 한 번에 게시한다. 선행 렌더러가 미래의 박을 먼저 보여주지 않도록
    // PCM이 장치 콜백에 전달되는 시점에만 갱신한다.
    fn publish_pulse(&self, pulse: Option<(u8, f32)>) {
        let packed = pulse.map_or(0, |(beat, left)| {
            (usize::from(beat) << 8) | (left * 255.) as usize
        });
        self.pulse.store(packed, Ordering::Relaxed);
    }

    pub fn pulse(&self) -> (u8, f32) {
        let value = self.pulse.load(Ordering::Relaxed);
        ((value >> 8) as u8, (value & 255) as f32 / 255.)
    }

    pub fn preferences(&self) -> [usize; 3] {
        [&self.live, &self.threads, &self.ahead_ms].map(|v| v.load(Ordering::Relaxed))
    }
    pub fn configure(&self, values: [usize; 3]) {
        for (field, value) in [&self.live, &self.threads, &self.ahead_ms]
            .into_iter()
            .zip(values)
        {
            field.store(value, Ordering::Relaxed);
        }
    }
    pub fn encode(&self) -> String {
        let [voices, threads, ms] = self.preferences();
        let text = if voices == usize::MAX {
            "all".to_string()
        } else {
            voices.to_string()
        };
        format!("{text} {threads} {ms}")
    }
    pub fn restore(&self, saved: &str) {
        let mut fields = saved.split_whitespace();
        if let (Some(live), Some(threads), Some(ms), None) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        {
            let live = if live == "all" {
                Some(usize::MAX)
            } else {
                live.parse().ok()
            };
            if let (
                Some(v @ (0 | 128 | 256 | 512 | 1024 | 2048 | usize::MAX)),
                Ok(n @ (0 | 1 | 2 | 4 | 8)),
                Ok(m @ (0 | 32 | 64 | 125 | 250)),
            ) = (live, threads.parse(), ms.parse())
            {
                self.configure([v, n, m]);
            }
        }
    }
}
pub(super) struct Engine {
    pub mixer: Mixer,
    pub rx: Receiver<Sound>,
    pub previews: Receiver<super::PreviewChange>,
    pub control: Arc<Control>,
}
impl Engine {
    fn prepare(&mut self, live: bool) {
        let c = &self.control;
        self.mixer.render_mode = match c.threads.load(Ordering::Relaxed) {
            0 => RenderMode::Auto,
            n => RenderMode::Threads(n),
        };
        let policy = match c.live.load(Ordering::Relaxed) {
            _ if !live => VoicePolicy::Unlimited,
            0 => VoicePolicy::Auto,
            usize::MAX => VoicePolicy::Unlimited,
            n => VoicePolicy::Fixed(n),
        };
        self.mixer.set_voice_policy(policy);
        for slot in self.previews.try_iter() {
            use super::PreviewChange;
            let slots = self.mixer.preview_slots();
            match slot {
                PreviewChange::Insert(i, s) => slots.insert(i, s),
                PreviewChange::Remove(i) => {
                    slots.remove(i);
                }
                PreviewChange::Clear => slots.clear(),
            }
        }
        self.mixer.apply(self.rx.try_iter());
    }
    fn publish(&mut self, start: Instant, frames: usize) {
        self.mixer.observe_render(start.elapsed(), frames);
        if let Ok(mut stats) = self.control.stats.try_lock() {
            *stats = self.mixer.voice_stats();
        }
    }
}

struct Block {
    pcm: [[f32; 8]; N],
    pulse: Option<(u8, f32)>,
    cursors: Vec<Cursor>,
    position: Arc<AtomicU64>,
    end: f64,
}
#[derive(Default)]
struct State {
    // 엔진 소유권은 콜백과 작업 스레드 사이에서 한 번씩만 넘긴다.
    transfer: Option<Box<Engine>>,
    request: Option<Option<Box<SongPlayback>>>,
    blocks: VecDeque<Box<Block>>,
    free: Vec<Box<Block>>,
    offset: usize,
    target: usize,
    primed: bool,
    shutdown: bool,
    device: usize,
    ahead: Lookahead,
}
impl State {
    fn reset(&mut self, rate: u32, ms: usize) {
        self.free.extend(self.blocks.drain(..));
        self.offset = 0;
        self.primed = false;
        self.ahead = Lookahead::default();
        self.target = self.ahead.target(rate, ms, self.device);
    }
}
#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    wake: Condvar,
}

pub(super) struct Output {
    direct: Option<Box<Engine>>,
    songs: Receiver<Option<Box<SongPlayback>>>,
    retired: Sender<Box<SongPlayback>>,
    shared: Arc<Shared>,
    control: Arc<Control>,
    cursors: CursorBuffer,
    rate: u32,
    channels: usize,
}

impl Output {
    pub fn new(
        engine: Engine,
        songs: Receiver<Option<Box<SongPlayback>>>,
        retired: Sender<Box<SongPlayback>>,
        cursors: CursorBuffer,
        rate: u32,
        channels: usize,
    ) -> Result<Self> {
        let shared = Arc::new(Shared::default());
        let control = engine.control.clone();
        let queue = shared.clone();
        let back = retired.clone();
        thread::Builder::new()
            .name("amigo-score-render".into())
            .spawn(move || run(queue, back, rate))?;
        Ok(Self {
            direct: Some(Box::new(engine)),
            songs,
            retired,
            shared,
            control,
            cursors,
            rate,
            channels,
        })
    }

    pub fn render(&mut self, frames: usize, mut emit: impl FnMut(usize, &[f32])) {
        let mut sent = 0;
        // 콜백에서는 렌더링을 기다리지 않는다. 새 재생 요청이 있으면 미리
        // 만들어 둔 과거 음원과 아직 처리 중인 블록을 함께 무효화한다.
        let ms = self.control.ahead_ms.load(Ordering::Relaxed);
        let mut locked = None;
        for _ in 0..64 {
            if let Ok(q) = self.shared.state.try_lock() {
                locked = Some(q);
                break;
            }
            std::hint::spin_loop();
        }
        let Some(mut q) = locked else {
            self.control.underruns.fetch_add(1, Ordering::Relaxed);
            for i in 0..frames {
                emit(i, &[0.; 8][..self.channels]);
            }
            return;
        };
        q.device = frames;
        for next in self.songs.try_iter() {
            if let Some(engine) = self.direct.take() {
                q.transfer = Some(engine);
            }
            if let Some(Some(old)) = q.request.replace(next) {
                let _ = self.retired.send(old);
            }
            q.reset(self.rate, ms);
        }
        if q.request.is_none() && self.direct.is_none() {
            q.target = q.ahead.target(self.rate, ms, frames);
            if q.transfer.is_some() || q.blocks.len() >= q.target {
                q.primed = true;
            }
            while q.primed && sent < frames {
                let Some(block) = q.blocks.front() else { break };
                let n = (frames - sent).min(N - q.offset);
                for frame in &block.pcm[q.offset..q.offset + n] {
                    emit(sent, &frame[..self.channels]);
                    sent += 1;
                }
                q.offset += n;
                if q.offset == N {
                    let mut block = q.blocks.pop_front().unwrap();
                    self.control.publish_pulse(block.pulse);
                    block.position.store(block.end.to_bits(), Ordering::Release);
                    if let Ok(mut out) = self.cursors.try_lock() {
                        std::mem::swap(&mut *out, &mut block.cursors);
                    }
                    q.free.push(block);
                    q.offset = 0;
                }
            }
            if q.blocks.is_empty() {
                self.direct = q.transfer.take();
                if self.direct.is_none() && sent < frames && q.primed {
                    self.control.underruns.fetch_add(1, Ordering::Relaxed);
                    q.primed = false;
                    q.ahead.starved(self.rate);
                    q.target = q.ahead.target(self.rate, ms, frames);
                }
            }
        }
        // 실제 출력이 시작되는 시점까지, 그리고 버퍼가 바닥나 다시 채우는 동안 표시한다.
        if self.direct.is_none() {
            if !q.primed && q.target > 0 {
                self.control.filled.store(
                    (q.blocks.len() * 100 / q.target).min(100) as u8,
                    Ordering::Relaxed,
                );
            }
            self.control.buffering.store(!q.primed, Ordering::Release);
        }
        self.control
            .queued
            .store(q.blocks.len() * N - q.offset, Ordering::Relaxed);
        drop(q);
        if let Some(engine) = self.direct.as_mut() {
            if sent == frames {
                return;
            }
            let start = Instant::now();
            engine.prepare(true);
            engine
                .mixer
                .render_output(frames - sent, |i, s| emit(sent + i, s));
            self.control.publish_pulse(engine.mixer.metronome_pulse());
            engine.publish(start, frames - sent);
            if let Ok(mut positions) = self.cursors.try_lock() {
                positions.clear();
                positions.extend(engine.mixer.cursors());
            }
        } else {
            self.shared.wake.notify_one();
            for i in sent..frames {
                emit(i, &[0.; 8][..self.channels]);
            }
        }
    }
}
impl Drop for Output {
    fn drop(&mut self) {
        self.shared.state.lock().unwrap().shutdown = true;
        self.shared.wake.notify_one();
    }
}

fn run(shared: Arc<Shared>, retired: Sender<Box<SongPlayback>>, rate: u32) {
    let mut engine = None::<Box<Engine>>;
    let mut song = None::<Box<SongPlayback>>;
    loop {
        let mut q = shared.state.lock().unwrap();
        while !q.shutdown && q.request.is_none() && (song.is_none() || q.blocks.len() >= q.target) {
            q = shared.wake.wait(q).unwrap();
        }
        if q.shutdown {
            return;
        }
        let request = q.request.take();
        if engine.is_none() {
            engine = q.transfer.take();
        }
        let mut recycled = q.free.pop();
        drop(q);
        let e = engine.as_mut().unwrap();
        let start = Instant::now();
        e.prepare(false);
        if let Some(next) = request {
            if let Some(previous) = song.take() {
                let _ = retired.send(previous);
            }
            e.mixer
                .apply([Sound::ClearScheduled, Sound::ClearAnimatedPositions]);
            song = next;
            if let Some(s) = &mut song {
                s.player.attach_to_mixer(&mut e.mixer);
            }
        }
        let mut ready = None;
        if let Some(s) = &mut song {
            let mut block = recycled.take().unwrap_or_else(|| {
                Box::new(Block {
                    pcm: [[0.; 8]; N],
                    pulse: None,
                    position: s.position.clone(),
                    end: 0.,
                    cursors: Vec::new(),
                })
            });
            block.position = s.position.clone();
            let playing = s.player.render_editor(&mut e.mixer, N, |i, src| {
                block.pcm[i][..src.len()].copy_from_slice(src)
            });
            let beat = s.player.position();
            block.pulse = e.mixer.metronome_pulse();
            block.end = if playing { beat } else { -beat };
            block.cursors.clear();
            block.cursors.extend(e.mixer.cursors());
            e.publish(start, N);
            ready = Some(block);
            if !playing {
                e.mixer.apply([Sound::ClearAnimatedPositions]);
                let _ = retired.send(song.take().unwrap());
            }
        }
        let mut q = shared.state.lock().unwrap();
        if let Some(block) = ready {
            if q.request.is_none() {
                q.ahead.observe(start.elapsed(), rate);
                q.target =
                    q.ahead
                        .target(rate, e.control.ahead_ms.load(Ordering::Relaxed), q.device);
                q.blocks.push_back(block);
            } else {
                q.free.push(block);
            }
        }
        if song.is_none() {
            q.transfer = engine.take();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preferences_and_device_minimum() {
        let c = Control::default();
        c.restore("all 4 125");
        assert_eq!(c.encode(), "all 4 125");
        c.restore("8 32 999999999");
        assert_eq!(c.encode(), "all 4 125");
        let mut q = Lookahead::default();
        assert_eq!(q.target(48000, 32, 2048), 16);
        q.starved(48000);
        assert!(q.target(48000, 0, 256) > 12);
    }

    #[test]
    fn queue_tracks_audible_position_and_replaces_in_flight_pcm() {
        let rate = 48000;
        let control = Arc::new(Control::default());
        control.configure([128, 2, 32]);
        let (tx, rx) = mpsc::channel();
        let (songs, requests) = mpsc::channel();
        let (retired, _old) = mpsc::channel();
        let engine = Engine {
            mixer: Mixer::with_output(rate, Layout::Stereo),
            rx,
            previews: mpsc::channel().1,
            control: control.clone(),
        };
        let mut out = Output::new(engine, requests, retired, Default::default(), rate, 2).unwrap();
        let load = || {
            let mut player =
                Player::decode(include_bytes!("../../examples/first-light.amm"), rate).unwrap();
            player.play();
            let position = Arc::new(AtomicU64::new(0));
            songs
                .send(Some(Box::new(SongPlayback {
                    player,
                    position: position.clone(),
                })))
                .unwrap();
            position
        };
        let read = |out: &mut Output, n| {
            let mut values = Vec::new();
            out.render(n, |_, s| values.extend_from_slice(s));
            values
        };
        let wait = |out: &Output| {
            let now = Instant::now();
            loop {
                let q = out.shared.state.lock().unwrap();
                if q.request.is_none() && q.blocks.len() >= q.target {
                    break;
                }
                drop(q);
                assert!(now.elapsed().as_secs() < 4);
                thread::sleep(std::time::Duration::from_millis(1));
            }
        };
        tx.send(Sound::Metronome(
            Some(amm_runtime::metronome::Meter::FourFour),
            0.,
        ))
        .unwrap();
        let pos = load();
        assert_eq!(read(&mut out, N), vec![0.; N * 2]);
        assert!(control.buffering.load(Ordering::Acquire));
        wait(&out);
        assert_eq!(control.stats.lock().unwrap().limit, None);
        assert_eq!(pos.load(Ordering::Acquire), 0);
        let mut first = read(&mut out, 91);
        assert_eq!(control.pulse().0, 0);
        first.extend(read(&mut out, N - 91));
        assert_eq!(control.pulse().0, 1);
        assert!(!control.buffering.load(Ordering::Acquire));
        assert!(f64::from_bits(pos.load(Ordering::Acquire)) > 0.);
        let replacement = load();
        assert_eq!(read(&mut out, N), vec![0.; N * 2]);
        wait(&out);
        assert_eq!(read(&mut out, N), first);
        assert_eq!(
            pos.load(Ordering::Acquire),
            replacement.load(Ordering::Acquire)
        );
        songs.send(None).unwrap();
        tx.send(Sound::Metronome(None, 0.)).unwrap();
        tx.send(Sound::Clear).unwrap();
        let now = Instant::now();
        while out.direct.is_none() {
            assert!(now.elapsed().as_secs() < 4);
            assert!(read(&mut out, N).iter().all(|v| *v == 0.));
            thread::sleep(std::time::Duration::from_millis(1));
        }
        assert_eq!(control.stats.lock().unwrap().limit, Some(128));
    }
}
