//! 호출 스레드도 한 구간을 처리한다. 보이스만 분할하고 버스 효과와 마스터는
//! 원래 순서로 한 번씩 처리해 사이드체인과 딜레이 상태를 공유하지 않는다.
use super::{MixedVoice, Rack, mix_group, mix_routed, section};
use std::{
    sync::mpsc::{Receiver, SyncSender, sync_channel},
    thread,
};

pub(crate) const BLOCK: usize = 256;
pub(super) const MAX_THREADS: usize = 8;
type Block = [[f32; 10]; BLOCK];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderMode {
    Auto,
    Single,
    Dual,
    Threads(usize),
}

impl RenderMode {
    fn count(self, available: usize, voices: usize, frames: usize) -> usize {
        let n = match self {
            Self::Single => 1,
            Self::Dual => 2,
            Self::Threads(n) => n,
            // 이벤트 경계의 아주 짧은 조각은 동기화 비용이 더 크다.
            Self::Auto if voices.saturating_mul(frames) < 4096 => 1,
            Self::Auto => (voices * frames).div_ceil(8192).max(2),
        };
        n.min(available).min(voices).max(1)
    }
}

struct Work {
    voices: Vec<MixedVoice>,
    // 라우팅을 쓰는 경우에도 이번 구간에서 실제 사용한 채널만 할당한다.
    buses: Vec<(Option<usize>, Box<Block>)>,
    used: usize,
    routed: bool,
    count: usize,
    channels: usize,
}

impl Work {
    fn render(&mut self) {
        self.used = 0;
        for group in self.voices.chunk_by_mut(section::same_group) {
            let id = if self.routed { group[0].channel } else { None };
            let index = self.buses[..self.used]
                .iter()
                .position(|b| b.0 == id)
                .unwrap_or_else(|| {
                    let i = self.used;
                    if self.buses.len() == i {
                        self.buses.push((id, Box::new([[0.; 10]; BLOCK])));
                    }
                    let bus = &mut self.buses[i];
                    bus.0 = id;
                    bus.1[..self.count].fill([0.; 10]);
                    self.used += 1;
                    i
                });
            mix_group(group, &mut self.buses[index].1[..self.count], self.channels);
        }
        self.voices.retain(|v| !v.finished);
    }
}

struct Worker {
    send: SyncSender<Box<Work>>,
    receive: Receiver<Box<Work>>,
    idle: Option<Box<Work>>,
}
impl Worker {
    fn new(index: usize) -> Option<Self> {
        let (send, jobs) = sync_channel::<Box<Work>>(1);
        let (done, receive) = sync_channel(1);
        thread::Builder::new()
            .name(format!("amm-voices-{index}"))
            .spawn(move || {
                while let Ok(mut work) = jobs.recv() {
                    work.render();
                    if done.send(work).is_err() {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self {
            send,
            receive,
            idle: Some(Box::new(Work {
                voices: Vec::new(),
                buses: Vec::new(),
                used: 0,
                routed: false,
                count: 0,
                channels: 0,
            })),
        })
    }
}

#[derive(Default)]
pub(super) struct Pool {
    workers: Vec<Worker>,
    pub peak: usize,
}
impl Pool {
    pub fn new() -> Self {
        let n = if cfg!(target_family = "wasm") {
            1
        } else {
            thread::available_parallelism()
                .map_or(1, usize::from)
                .min(MAX_THREADS)
        };
        Self {
            workers: (1..n).map_while(Worker::new).collect(),
            peak: 1,
        }
    }
    pub fn capacity(&self) -> usize {
        self.workers.len() + 1
    }
    pub fn mix(
        &mut self,
        mode: RenderMode,
        voices: &mut Vec<MixedVoice>,
        pcm: &mut [[f32; 10]],
        channels: usize,
        mut rack: Option<&mut Rack>,
    ) {
        let threads = mode.count(self.capacity(), voices.len(), pcm.len());
        let mut sent = 0;
        // 뒤부터 잘라야 남은 원소를 매번 이동하지 않는다. 한 발음의 앙상블은
        // 합산 에너지를 같이 측정하므로 연주자를 서로 다른 작업에 보내지 않는다.
        for remaining in (2..=threads).rev() {
            let mut split = voices.len() - voices.len().div_ceil(remaining);
            while split > 0 && section::same_group(&voices[split - 1], &voices[split]) {
                split -= 1;
            }
            if split == 0 {
                break;
            }
            let worker = &mut self.workers[sent];
            let mut work = worker.idle.take().unwrap();
            work.voices.extend(voices.drain(split..));
            work.count = pcm.len();
            work.channels = channels;
            work.routed = rack.is_some();
            worker.send.send(work).expect("voice worker stopped");
            sent += 1;
        }
        self.peak = self.peak.max(sent + 1);
        mix_routed(voices, pcm, channels, rack.as_deref_mut());
        // 완료 순서와 관계없이 원래 발음 순서를 복원한다.
        for worker in self.workers[..sent].iter_mut().rev() {
            let mut work = worker.receive.recv().expect("voice worker stopped");
            for (id, frames) in &work.buses[..work.used] {
                let output = rack
                    .as_deref_mut()
                    .and_then(|r| r.input(*id, pcm.len()))
                    .unwrap_or(&mut *pcm);
                for (out, other) in output.iter_mut().zip(frames.iter()) {
                    for i in 0..10 {
                        out[i] += other[i];
                    }
                }
            }
            voices.append(&mut work.voices);
            worker.idle = Some(work);
        }
    }
}
