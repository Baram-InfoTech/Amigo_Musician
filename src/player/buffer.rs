//! Small PCM lookahead for the desktop output stream.
use super::Song;
use amm_runtime::spatial::Layout;
use std::{
    collections::VecDeque,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

const FRAMES: usize = 256;
const MIN_BLOCKS: usize = 4;
#[derive(Clone, Copy, Default)]
pub struct Cursor {
    pub position: f64,
    pub seconds: f64,
}
struct Block {
    pcm: [f32; FRAMES * 8],
    start: Cursor,
    end: Cursor,
}
pub struct Queue {
    blocks: VecDeque<Block>,
    offset: usize,
    lookahead: amm_runtime::lookahead::Lookahead,
    rate: u32,
    device_target: usize,
    target: usize,
    late_gpu_blocks: u8,
    primed: bool,
    eof: bool,
    paused: bool,
    shutdown: bool,
}
impl Default for Queue {
    fn default() -> Self {
        Self {
            blocks: VecDeque::with_capacity(MIN_BLOCKS),
            offset: 0,
            lookahead: Default::default(),
            rate: 0,
            device_target: MIN_BLOCKS,
            target: MIN_BLOCKS,
            late_gpu_blocks: 0,
            primed: false,
            eof: false,
            paused: false,
            shutdown: false,
        }
    }
}
impl Queue {
    pub fn reset(&mut self) {
        self.blocks.clear();
        self.late_gpu_blocks = 0;
        self.offset = 0;
        self.primed = false;
        self.eof = false;
        self.lookahead = Default::default();
        self.target = self.device_target;
    }
    pub fn pause(&mut self, value: bool) {
        self.paused = value;
    }
    pub fn playing(&self, source_playing: bool) -> bool {
        !self.paused && (source_playing || !self.blocks.is_empty())
    }
    pub fn buffer_percent(&self, source_playing: bool) -> Option<u8> {
        if self.primed || self.eof || !self.playing(source_playing) {
            return None;
        }
        amm_runtime::progress::percent(self.blocks.len() as u64, self.target as u64)
    }
    pub fn finished(&self) -> bool {
        self.eof && self.blocks.is_empty() && !self.paused
    }
    pub fn draining_end(&self) -> bool {
        self.eof && !self.blocks.is_empty()
    }
    pub fn cursor(&self) -> Option<Cursor> {
        let block = self.blocks.front()?;
        let f = self.offset as f64 / FRAMES as f64;
        Some(Cursor {
            position: block.start.position + (block.end.position - block.start.position) * f,
            seconds: block.start.seconds + (block.end.seconds - block.start.seconds) * f,
        })
    }
    fn needs_block(&self) -> bool {
        !self.paused && !self.eof && self.blocks.len() < self.target
    }
    fn observe_render(&mut self, elapsed: Duration, rate: u32) {
        self.rate = rate;
        self.lookahead.observe(elapsed, rate);
        self.target = self.device_target.max(self.lookahead.target(rate, 0, 0));
    }
    fn gpu_overloaded(&mut self, batch: usize, elapsed: Duration, rate: u32) -> bool {
        // 일괄 모드는 다음 블록들의 연산도 포함하므로 단일 블록 예산을 적용하지 않는다.
        if batch > 1 {
            self.target = self.target.max(self.lookahead.target(rate, 160, 0));
        }
        self.late_gpu_blocks = if batch == 1 && elapsed.as_secs_f64() * rate as f64 >= FRAMES as f64
        {
            self.late_gpu_blocks.saturating_add(1)
        } else {
            0
        };
        self.late_gpu_blocks >= 3
    }
    fn prepare(&mut self, frames: usize) -> bool {
        self.device_target = MIN_BLOCKS.max(2 * frames.div_ceil(FRAMES));
        self.target = self.target.max(self.device_target);
        if self.paused {
            return false;
        }
        if !self.primed {
            self.primed = self.blocks.len() >= self.target || self.eof;
        }
        self.primed
    }
    // The caller owns the output storage. Only PCM copies occur under the lock.
    fn copy(&mut self, dest: &mut [f32], channels: usize) -> usize {
        let mut sent = 0;
        while sent < dest.len() {
            let Some(block) = self.blocks.front() else {
                if !self.eof {
                    self.lookahead.starved(self.rate);
                    self.target = self
                        .device_target
                        .max(self.lookahead.target(self.rate, 0, 0));
                }
                self.primed = false;
                break;
            };
            let take = (dest.len() - sent).min((FRAMES - self.offset) * channels);
            let start = self.offset * channels;
            dest[sent..sent + take].copy_from_slice(&block.pcm[start..start + take]);
            sent += take;
            self.offset += take / channels;
            if self.offset == FRAMES {
                self.blocks.pop_front();
                self.offset = 0;
            }
        }
        sent
    }
}
#[derive(Default)]
pub struct Shared {
    pub queue: Mutex<Queue>,
    wake: Condvar,
}
impl Shared {
    // Never wait for the worker or GUI from the device thread.
    pub fn read(&self, out: &mut [f32], channels: usize, packet_frames: usize) -> usize {
        let mut read = 0;
        // Publication normally lasts just a block copy. Allow a bounded retry so
        // catching that copy does not immediately silence a whole device packet.
        for _ in 0..32 {
            if let Ok(mut q) = self.queue.try_lock() {
                if q.prepare(packet_frames) {
                    read = q.copy(out, channels);
                }
                break;
            }
            std::hint::spin_loop();
        }
        out[read..].fill(0.);
        read
    }
    pub fn notify(&self) {
        self.wake.notify_one();
    }
}
pub struct Renderer {
    pub shared: Arc<Shared>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Renderer {
    pub fn start(
        song: Song,
        layout: Layout,
        rate: u32,
        repeat: Arc<AtomicBool>,
    ) -> std::io::Result<Self> {
        let shared = Arc::new(Shared::default());
        // 새 장치 연결 중에 기존 곡을 두 렌더러가 동시에 진행시키지 않는다.
        shared.queue.lock().unwrap().pause(true);
        let s = shared.clone();
        let worker = thread::Builder::new()
            .name("amigo-audio-render".into())
            .spawn(move || {
                let mut idle = false;
                loop {
                    let mut q = s.queue.lock().unwrap();
                    if !q.shutdown && (idle || !q.needs_block()) {
                        q = s.wake.wait_timeout(q, Duration::from_millis(25)).unwrap().0;
                    }
                    if q.shutdown {
                        break;
                    }
                    if !q.needs_block() {
                        continue;
                    }
                    drop(q);
                    let mut guard = song.lock().unwrap();
                    let Some(p) = guard.as_mut().filter(|p| {
                        p.playing() && p.output_layout() == layout && p.output_rate() == rate
                    }) else {
                        idle = true;
                        continue;
                    };
                    idle = false;
                    // A transport change may have happened while acquiring the song lock.
                    if !s.queue.lock().unwrap().needs_block() {
                        continue;
                    }
                    let cursor = |p: &super::Playback| Cursor {
                        position: p.position(),
                        seconds: p.seconds().0,
                    };
                    let start = cursor(p);
                    let mut block = Block {
                        pcm: [0.; FRAMES * 8],
                        start,
                        end: start,
                    };
                    let began = Instant::now();
                    p.render(
                        &mut block.pcm[..FRAMES * layout.channels()],
                        repeat.load(Ordering::Relaxed),
                    );
                    block.end = cursor(p);
                    // A looping block ends at the old song boundary, then the next starts at zero.
                    if block.end.seconds < start.seconds {
                        block.end = start;
                    }
                    let batch = match p {
                        super::Playback::Sequence(engine) => engine.convolution_batch(),
                        _ => 0,
                    };
                    let elapsed = began.elapsed();
                    let mut q = s.queue.lock().unwrap();
                    q.observe_render(elapsed, rate);
                    let disable = q.gpu_overloaded(batch, elapsed, rate);
                    q.blocks.push_back(block);
                    q.eof = !p.playing();
                    drop(q);
                    // GPU 자원 해제 중에도 장치에서 완성된 PCM을 읽을 수 있어야 한다.
                    if disable && let super::Playback::Sequence(engine) = p {
                        engine.disable_convolution_tail();
                    }
                }
            })?;
        Ok(Self {
            shared,
            worker: Some(worker),
        })
    }
}
impl Drop for Renderer {
    fn drop(&mut self) {
        self.shared.queue.lock().unwrap().shutdown = true;
        self.shared.notify();
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn block(value: f32) -> Block {
        Block {
            pcm: [value; FRAMES * 8],
            start: Cursor {
                position: 0.,
                seconds: 0.,
            },
            end: Cursor {
                position: 1.,
                seconds: 1.,
            },
        }
    }

    #[test]
    fn only_consecutive_single_block_overruns_disable_gpu() {
        let mut q = Queue::default();
        let late = Duration::from_millis(6);
        for batch in [1, 1, 16, 16, 16, 1, 1] {
            assert!(!q.gpu_overloaded(batch, late, 48000));
        }
        q.reset();
        assert!(!q.gpu_overloaded(1, late, 48000));
        assert!(!q.gpu_overloaded(1, late, 48000));
        assert!(!q.gpu_overloaded(1, Duration::from_millis(5), 48000));
        assert!(!q.gpu_overloaded(1, late, 48000));
        assert!(!q.gpu_overloaded(1, late, 48000));
        assert!(q.gpu_overloaded(1, late, 48000));
    }

    #[test]
    fn partial_packets_pause_eof_and_transport_resets() {
        let s = Shared::default();
        let mut pcm = [-1.; FRAMES];
        assert_eq!(s.queue.lock().unwrap().buffer_percent(false), None);
        assert_eq!(s.queue.lock().unwrap().buffer_percent(true), Some(0));
        s.queue.lock().unwrap().blocks.push_back(block(1.));
        assert_eq!(
            s.queue.lock().unwrap().buffer_percent(true),
            Some((100 / MIN_BLOCKS) as u8)
        );
        assert_eq!(s.read(&mut pcm, 2, FRAMES / 2), 0);
        assert!(pcm.iter().all(|&x| x == 0.));
        for n in 2..=MIN_BLOCKS {
            s.queue.lock().unwrap().blocks.push_back(block(n as f32));
        }
        assert_eq!(s.read(&mut pcm, 2, FRAMES / 2), FRAMES);
        assert_eq!(s.queue.lock().unwrap().buffer_percent(true), None);
        s.queue.lock().unwrap().pause(true);
        assert_eq!(s.read(&mut pcm, 2, FRAMES / 2), 0);
        assert_eq!(s.queue.lock().unwrap().cursor().unwrap().position, 0.5);
        s.queue.lock().unwrap().pause(false);
        assert_eq!(s.read(&mut pcm, 2, FRAMES / 2), FRAMES);
        assert!(pcm.iter().all(|&x| x == 1.));
        let mut q = s.queue.lock().unwrap();
        q.reset();
        q.blocks.push_back(block(9.));
        q.eof = true;
        drop(q);
        let mut tail = [-1.; FRAMES * 4];
        assert_eq!(s.read(&mut tail, 2, FRAMES * 2), FRAMES * 2);
        assert!(tail[..FRAMES * 2].iter().all(|&x| x == 9.));
        assert!(tail[FRAMES * 2..].iter().all(|&x| x == 0.));
    }

    #[test]
    fn rebuffer_only_after_starvation_and_bound_extra_latency() {
        let mut q = Queue::default();
        q.observe_render(Duration::from_millis(400), 48000);
        assert_eq!(q.target, 47);
        q.reset();
        for _ in 0..MIN_BLOCKS {
            q.blocks.push_back(block(1.));
        }
        assert!(q.prepare(256));
        let mut out = [0.; FRAMES * 5];
        assert_eq!(q.copy(&mut out, 1), FRAMES * 4);
        q.blocks.push_back(block(2.));
        assert!(!q.prepare(256));
    }

    #[test]
    fn worker_discards_old_pcm_on_seek_and_resumes_at_the_exact_frame() {
        use super::super::Playback;
        let load = || {
            Playback::decode(
                include_bytes!("../../examples/first-light.amm"),
                std::path::Path::new("first-light.amm"),
                48000,
                Layout::Stereo,
            )
            .unwrap()
            .0
        };
        let mut reference = load();
        reference.play();
        let mut source = load();
        source.play();
        let song = Arc::new(Mutex::new(Some(source)));
        let renderer = Renderer::start(
            song.clone(),
            Layout::Stereo,
            48000,
            Arc::new(AtomicBool::new(false)),
        )
        .unwrap();
        let shared = &renderer.shared;
        shared.queue.lock().unwrap().pause(false);
        let read_packet = || {
            let mut pcm = [0.; FRAMES * 2];
            let timeout = Instant::now() + Duration::from_secs(5);
            while shared.read(&mut pcm, 2, FRAMES) != pcm.len() {
                assert!(Instant::now() < timeout);
                shared.notify();
                thread::sleep(Duration::from_millis(1));
            }
            shared.notify();
            pcm
        };
        let mut expected = [0.; FRAMES * 2];
        reference.render(&mut expected, false);
        assert_eq!(read_packet(), expected);
        {
            let mut guard = song.lock().unwrap();
            let mut q = shared.queue.lock().unwrap();
            q.pause(true);
            guard.as_mut().unwrap().pause();
        }
        assert_eq!(shared.read(&mut expected, 2, FRAMES), 0);
        {
            let mut guard = song.lock().unwrap();
            shared.queue.lock().unwrap().reset();
            guard.as_mut().unwrap().seek(1.);
            guard.as_mut().unwrap().play();
            shared.queue.lock().unwrap().pause(false);
        }
        shared.notify();
        reference.seek(1.);
        reference.render(&mut expected, false);
        assert_eq!(read_packet(), expected);
    }

    #[test]
    #[ignore = "set AMIGO_BUFFER_SONG to an AMM file for a wall-clock render test"]
    fn real_time_output_deadlines() {
        let path = std::env::var("AMIGO_BUFFER_SONG").unwrap();
        let rate = 48000;
        let (mut p, _) =
            super::super::Playback::open(std::path::Path::new(&path), rate, Layout::Stereo)
                .unwrap();
        for beat in [0., 72.] {
            p.seek(beat);
            p.play();
            let song = Arc::new(Mutex::new(Some(p)));
            let renderer = Renderer::start(
                song.clone(),
                Layout::Stereo,
                rate,
                Arc::new(AtomicBool::new(false)),
            )
            .unwrap();
            renderer.shared.queue.lock().unwrap().pause(false);
            let mut samples = [0.; 1024];
            let clock = Instant::now();
            let mut first = None;
            let mut missed = 0;
            let mut peak = 0f32;
            for packet in 0..200 {
                let due = clock + Duration::from_secs_f64(packet as f64 * 512. / 48000.);
                thread::sleep(due.saturating_duration_since(Instant::now()));
                let read = renderer.shared.read(&mut samples, 2, 512);
                renderer.shared.notify();
                if read == samples.len() {
                    first.get_or_insert(packet);
                } else if first.is_some() {
                    missed += 1;
                }
                peak = samples.iter().fold(peak, |p, &x| p.max(x.abs()));
            }
            eprintln!(
                "beat {beat}, first PCM packet {first:?}, incomplete after start {missed}, peak {peak}"
            );
            assert!(first.is_some() && peak > 0.);
            assert_eq!(missed, 0);
            drop(renderer);
            p = song.lock().unwrap().take().unwrap();
        }
    }
}
