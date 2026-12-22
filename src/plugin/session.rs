use super::*;
use crate::project::{Pcm, PcmFormat, Project, Sample};
use amm_runtime::{SongTime, mixer::Preview};
use anyhow::{Context, bail};
use std::{
    io::{BufReader, BufWriter},
    path::PathBuf,
    process::{ChildStdin, ChildStdout, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering::*},
        mpsc::{self, Receiver, Sender, SyncSender},
    },
    time::Duration,
};
mod bridge;
pub(super) const BUFFER_FRAMES: usize = bridge::DEPTH as usize * BLOCK;
use bridge::{Bridge, Packet};

pub struct Session {
    pub(crate) track: usize,
    pub(super) info: Info,
    pub(crate) rate: u32,
    pub(super) bypass: Arc<AtomicBool>,
    pub(super) misses: Arc<AtomicU64>,
    pub(crate) errors: Receiver<String>,
    pub(super) filter: String,
    control: Sender<Control>,
    stop: Arc<AtomicBool>,
}
impl Drop for Session {
    fn drop(&mut self) {
        self.stop.store(true, Release);
    }
}
enum Control {
    Set(u32, f64),
    Editor,
    Render(Job, Sender<Result<Sample>>),
}
struct Job {
    rate: u32,
    frames: usize,
    notes: Vec<(usize, Event)>,
    input: Option<Sample>,
    volume: f32,
}
impl Session {
    pub fn open(path: PathBuf, track: usize, rate: u32) -> Result<(Self, Box<dyn Preview>)> {
        Self::launch(std::env::current_exe()?, path, track, rate)
    }
    fn launch(
        binary: PathBuf,
        path: PathBuf,
        track: usize,
        rate: u32,
    ) -> Result<(Self, Box<dyn Preview>)> {
        let dir = tempfile::tempdir()?;
        let mut command = Command::new(binary);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        let mut child = command
            .env(WORK, dir.path())
            .arg("--clap-worker")
            .arg(path)
            .arg(rate.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let stop = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(AtomicU64::new(0));
        let mut pipe = Pipe {
            input: BufReader::new(child.stdout.take().unwrap()),
            output: BufWriter::new(child.stdin.take().unwrap()),
            progress: progress.clone(),
        };
        // 로딩과 처리 중 모두 감시한다. 멈춘 바이너리의 파이프 읽기가 영원히 대기하지 않게 한다.
        let stopping = stop.clone();
        std::thread::spawn(move || {
            let mut last = 0;
            let mut stalled = 0;
            loop {
                if let Ok(Some(_)) = child.try_wait() {
                    break;
                }
                let count = progress.load(Acquire);
                if count != last || count == u64::MAX {
                    stalled = 0;
                    last = count;
                } else {
                    stalled += 1;
                }
                if stopping.load(Acquire) || stalled >= 150 {
                    if stopping.load(Acquire) {
                        std::thread::sleep(Duration::from_millis(250));
                    }
                    let _ = child.kill();
                    let _ = child.wait();
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        let info = match pipe.handshake() {
            Ok(v) => v,
            Err(e) => {
                stop.store(true, Release);
                bail!(
                    "{}",
                    std::fs::read_to_string(dir.path().join("error"))
                        .unwrap_or_else(|_| format!("CLAP 시작 실패 · {e}"))
                );
            }
        };
        let (control, commands) = mpsc::channel();
        let (fail, errors) = mpsc::channel();
        let mut session = Self {
            track,
            rate,
            info,
            bypass: Default::default(),
            misses: Default::default(),
            stop: stop.clone(),
            filter: String::new(),
            control,
            errors,
        };
        let (bridge, live, results) = Bridge::new(&session);
        let latency = session.info.latency;
        session.info.tail = session.info.tail.min(rate as usize * 10);
        let tail = session.info.tail;
        ensure!(
            latency <= rate as usize * 10,
            "10초를 넘는 플러그인 지연은 지원하지 않습니다."
        );
        std::thread::spawn(move || {
            if let Err(e) = pipe.serve(commands, live, results, &stop, latency, tail) {
                let _ = fail.send(
                    std::fs::read_to_string(dir.path().join("error"))
                        .unwrap_or_else(|_| format!("CLAP 중단 · {e}")),
                );
            }
            stop.store(true, Release);
        });
        Ok((session, Box::new(bridge)))
    }
    pub(super) fn editor(&self) {
        let _ = self.control.send(Control::Editor);
    }
    pub(super) fn set(&self, id: u32, value: f64) {
        let _ = self.control.send(Control::Set(id, value));
    }
    /// 미리듣기와 같은 순서로 고정한다. 각 작업자가 지연을 보상하고 붙인 잔향도 다음 효과의 입력이다.
    pub fn chain(
        sessions: &[Self],
        track: usize,
    ) -> Option<(u32, impl FnOnce(Project) -> Result<Sample> + Send + use<>)> {
        let slots: Vec<_> = sessions
            .iter()
            .filter(|s| s.track == track && !s.bypass.load(Relaxed))
            .map(|s| (s.rate, s.info.instrument, s.control.clone()))
            .collect();
        let &(rate, synth, _) = slots.first()?;
        Some((rate, move |project: Project| {
            let clock = SongTime::new(&project, rate);
            let end = project.playback_end();
            let frames = (clock.seconds(end) * rate as f64).round() as usize;
            let t = &project.tracks[track];
            let volume = if synth { t.volume as f32 / 100. } else { 1. };
            let mut notes = if synth {
                score(&t.notes, &clock, rate)
            } else {
                vec![]
            };
            let mut input = if synth {
                None
            } else {
                Some(crate::audio_export::sample_at_rate(
                    rate,
                    project,
                    track,
                    [0., end],
                )?)
            };
            for (r, instrument, control) in slots {
                if r != rate {
                    bail!("CLAP sample rate mismatch")
                }
                let (tx, rx) = mpsc::channel();
                let job = Job {
                    rate,
                    frames: input.as_ref().map_or(frames, Sample::frames),
                    notes: std::mem::take(&mut notes),
                    input: input.take(),
                    volume: if instrument { volume } else { 1. },
                };
                control
                    .send(Control::Render(job, tx))
                    .map_err(|_| anyhow::anyhow!("CLAP 연결 끊김"))?;
                input = Some(rx.recv().context("CLAP 렌더 중단")??);
            }
            input.context("CLAP 연결 끊김")
        }))
    }
}
fn score(notes: &[crate::project::Note], clock: &SongTime, rate: u32) -> Vec<(usize, Event)> {
    let frame = |b| (clock.seconds(b) * rate as f64).round() as usize;
    let mut out = Vec::with_capacity(2 * notes.len());
    for (id, n) in notes.iter().enumerate() {
        if n.strength <= 0. {
            continue;
        }
        let start = frame(n.at);
        let end = frame(n.at + n.len).max(start + 1);
        for (at, on) in [(start, true), (end, false)] {
            out.push((
                at,
                Event {
                    offset: (at % BLOCK) as u8,
                    key: n.key,
                    id: id as u32,
                    on,
                    velocity: n.strength,
                },
            ));
        }
    }
    out.sort_by_key(|(at, e)| (*at, e.on));
    out
}
struct Pipe {
    input: BufReader<ChildStdout>,
    output: BufWriter<ChildStdin>,
    progress: Arc<AtomicU64>,
}
impl Pipe {
    fn handshake(&mut self) -> Result<Info> {
        let size = u32::from_le_bytes(take(&mut self.input)?) as usize;
        ensure!(size <= 8 * 1024 * 1024, "CLAP 정보 헤더 오류");
        let mut data = vec![0; size];
        self.input.read_exact(&mut data)?;
        // 자체 워커와 길이 접두사를 붙인 표준 JSON만 교환한다.
        Ok(serde_json::from_slice(&data)?)
    }
    fn ack(&mut self) -> Result<()> {
        self.output.flush()?;
        ensure!(take::<1>(&mut self.input)? == [READY], "CLAP 통신 오류");
        self.progress.fetch_add(1, Release);
        Ok(())
    }
    fn block(
        &mut self,
        pcm: &Stereo,
        events: impl ExactSizeIterator<Item = Event>,
    ) -> Result<Stereo> {
        self.output.write_all(&[AUDIO])?;
        self.output
            .write_all(&(events.len() as u32).to_le_bytes())?;
        for e in events {
            e.write(&mut self.output)?;
        }
        write_pcm(&mut self.output, pcm)?;
        self.output.flush()?;
        let result = read_pcm(&mut self.input)?;
        self.ack()?;
        Ok(result)
    }
    fn reset(&mut self) -> Result<()> {
        self.output.write_all(&[RESET])?;
        self.ack()
    }
    fn serve(
        &mut self,
        commands: Receiver<Control>,
        live: Receiver<Box<Packet>>,
        results: SyncSender<Box<Packet>>,
        stop: &AtomicBool,
        latency: usize,
        tail: usize,
    ) -> Result<()> {
        while !stop.load(Acquire) {
            self.progress.store(u64::MAX, Release);
            if let Ok(command) = commands.try_recv() {
                self.progress.store(1, Release);
                match command {
                    Control::Set(id, value) => {
                        self.output.write_all(&[PARAM])?;
                        self.output.write_all(&id.to_le_bytes())?;
                        self.output.write_all(&value.to_le_bytes())?;
                        self.output.flush()?;
                    }
                    Control::Editor => {
                        self.output.write_all(&[EDITOR])?;
                        self.ack()?;
                    }
                    Control::Render(job, reply) => {
                        self.reset()?;
                        let rendered = render(job, latency, tail, |pcm, events| {
                            self.block(pcm, events.iter().map(|e| e.1))
                        });
                        self.reset()?;
                        let _ = reply.send(rendered);
                    }
                }
                continue;
            }
            match live.recv_timeout(Duration::from_millis(2)) {
                Ok(mut packet) => {
                    self.progress.store(packet.seq, Release);
                    if packet.reset {
                        self.reset()?;
                    }
                    packet.pcm = self.block(&packet.pcm, packet.events.iter().copied())?;
                    let _ = results.try_send(packet);
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    // 출력 장치가 없어도 매개변수 변경과 고정은 가능하다.
                    std::thread::sleep(Duration::from_millis(8));
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        }
        self.output.write_all(&[QUIT])?;
        self.output.flush()?;
        Ok(())
    }
}
// 플러그인의 지연만 앞에서 버린다. 끝에 0을 공급해 잔향을 받고 블록 패딩은 저장하지 않는다.
fn render(
    job: Job,
    latency: usize,
    tail: usize,
    mut process: impl FnMut(&Stereo, &[(usize, Event)]) -> Result<Stereo>,
) -> Result<Sample> {
    let len = job.frames.checked_add(tail).context("곡 길이 초과")?;
    let stop = len.checked_add(latency).context("지연 시간 초과")?;
    let mut pcm = vec![];
    pcm.try_reserve_exact(len.checked_mul(2).context("음원 길이 초과")?)?;
    let mut notes = &job.notes[..];
    for at in (0..stop).step_by(BLOCK) {
        let mut block = SILENCE;
        if let Some(s) = &job.input {
            for (i, frame) in block
                .iter_mut()
                .enumerate()
                .take(s.frames().saturating_sub(at))
            {
                let j = (at + i) * 2;
                *frame = [s.pcm[j], s.pcm[j + 1]];
            }
        }
        let n = notes.partition_point(|e| e.0 < at + BLOCK);
        let result = process(&block, &notes[..n])?;
        notes = &notes[n..];
        for f in result
            .iter()
            .take(stop - at)
            .skip(latency.saturating_sub(at))
        {
            pcm.extend(f.map(|v| v * job.volume));
        }
    }
    Ok(Sample {
        channels: 2,
        format: PcmFormat::F32,
        rate: job.rate,
        source: "CLAP".into(),
        pcm: Arc::new(Pcm::from_values(pcm)),
    })
}

#[cfg(test)]
mod tests;
