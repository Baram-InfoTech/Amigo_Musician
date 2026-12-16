//! 콜백은 이미 할당한 블록만 교환한다. 늦은 블록은 다음 박에 섞지 않는다.
use super::*;
pub(super) const DEPTH: u64 = 4;
const POOL: usize = 24;
pub(super) struct Packet {
    pub(super) seq: u64,
    pub(super) reset: bool,
    pub(super) pcm: Stereo,
    pub(super) events: Vec<Event>,
}
impl Packet {
    fn new() -> Self {
        Self {
            seq: 0,
            reset: false,
            pcm: SILENCE,
            events: Vec::with_capacity(256),
        }
    }
}
pub(super) struct Bridge {
    track: usize,
    synth: bool,
    bypass: Arc<AtomicBool>,
    misses: Arc<AtomicU64>,
    send: SyncSender<Box<Packet>>,
    receive: Receiver<Box<Packet>>,
    // 큐와 풀은 같은 Box를 주고받는다. 오디오 콜백에서 패킷 본문을 복사하거나 재할당하지 않는다.
    #[allow(clippy::vec_box)]
    pool: Vec<Box<Packet>>,
    pending: Option<Box<Packet>>,
    current: Box<Packet>,
    playing: Option<Box<Packet>>,
    offset: usize,
    seq: u64,
    valid_from: u64,
    held: Vec<(u64, u8, u32)>,
    next_id: u32,
}
impl Bridge {
    pub(super) fn new(s: &Session) -> (Self, Receiver<Box<Packet>>, SyncSender<Box<Packet>>) {
        let (send, requests) = mpsc::sync_channel(POOL);
        let (responses, receive) = mpsc::sync_channel(POOL);
        (
            Self {
                track: s.track,
                synth: s.info.instrument,
                bypass: s.bypass.clone(),
                misses: s.misses.clone(),
                send,
                receive,
                pool: (0..POOL).map(|_| Box::new(Packet::new())).collect(),
                current: Box::new(Packet::new()),
                playing: None,
                pending: None,
                offset: 0,
                seq: 0,
                valid_from: 0,
                held: Vec::with_capacity(256),
                next_id: 0,
            },
            requests,
            responses,
        )
    }
    fn event(&mut self, key: u8, id: u32, on: bool, velocity: f32) {
        if self.current.events.len() >= 256 {
            self.reset();
            return;
        }
        self.current.events.push(Event {
            offset: self.offset as u8,
            key,
            id,
            velocity,
            on,
        });
    }
    fn advance(&mut self) {
        if let Some(done) = self.playing.take() {
            self.pool.push(done);
        }
        self.current.seq = self.seq;
        self.seq += 1;
        self.offset = 0;
        if let Some(mut blank) = self.pool.pop() {
            blank.events.clear();
            blank.reset = false;
            let full = std::mem::replace(&mut self.current, blank);
            if let Err(e) = self.send.try_send(full) {
                self.pool.push(match e {
                    mpsc::TrySendError::Full(v) | mpsc::TrySendError::Disconnected(v) => v,
                });
                self.reset();
            }
        } else {
            self.reset();
        }
        while let Some(packet) = self.pending.take().or_else(|| self.receive.try_recv().ok()) {
            if packet.seq < self.valid_from || packet.seq + DEPTH < self.seq {
                self.pool.push(packet);
            } else if packet.seq + DEPTH == self.seq {
                self.playing = Some(packet);
                break;
            } else {
                self.pending = Some(packet);
                break;
            }
        }
        if self.seq >= self.valid_from + DEPTH && self.playing.is_none() {
            self.misses.fetch_add(1, Relaxed);
        }
    }
}
impl Preview for Bridge {
    fn track(&self) -> usize {
        self.track
    }
    fn reset(&mut self) {
        self.current.reset = true;
        self.current.events.clear();
        self.current.pcm = SILENCE;
        self.offset = 0;
        self.valid_from = self.seq;
        self.held.clear();
        if let Some(p) = self.playing.take() {
            self.pool.push(p);
        }
    }
    fn on(&mut self, id: u64, key: u8, velocity: f32) {
        if !self.synth || self.held.iter().any(|h| h.0 == id) {
            return;
        }
        self.next_id = (self.next_id + 1) & 0x7fff_ffff;
        self.held.push((id, key, self.next_id));
        self.event(key, self.next_id, true, velocity);
    }
    fn off(&mut self, id: u64) {
        if let Some(i) = self.held.iter().position(|h| h.0 == id) {
            let (_, key, voice) = self.held.swap_remove(i);
            self.event(key, voice, false, 0.);
        }
    }
    fn frame(&mut self, frame: &mut [f32], gain: f32) {
        self.current.pcm[self.offset].copy_from_slice(frame);
        if !self.bypass.load(Relaxed) {
            if let Some(block) = &self.playing {
                let scale = if self.synth {
                    gain
                } else if gain == 0. {
                    0.
                } else {
                    1.
                };
                frame.copy_from_slice(&block.pcm[self.offset].map(|x| x * scale));
            } else if self.synth || self.seq < self.valid_from + DEPTH {
                // 시작 직후에는 원음과 지연된 첫 음이 두 번 들리지 않도록 한다.
                frame.fill(0.);
            }
        }
        self.offset += 1;
        if self.offset == BLOCK {
            self.advance();
        }
    }
}
