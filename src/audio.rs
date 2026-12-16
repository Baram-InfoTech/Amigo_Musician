//! 뮤지션의 실시간 입력·곡 재생과 장치 출력을 연결한다.
//! 탐색과 곡 준비는 별도 작업에서 처리한다. 장치 콜백에서는 파형 표시를 기다리지 않는다.

use crate::project::Project;
use amm_runtime::Player;
pub use amm_runtime::mixer::{Cursor, Sound};
use amm_runtime::{mixer::Mixer, spatial::Layout};
use anyhow::{Context, Result};
use cpal::{
    Stream,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{
    Arc, Mutex,
    mpsc::{self, Receiver, Sender},
};

mod ahead;
struct SongPlayback {
    player: Player,
    position: Arc<AtomicU64>,
}

type CursorBuffer = Arc<Mutex<Vec<Cursor>>>;

const WAVE_FRAMES: usize = 2048;
type WaveSnapshot = Arc<Mutex<[f32; WAVE_FRAMES]>>;

type OutputHistory = amm_runtime::monitor::Signal<WAVE_FRAMES>;

/// 장치가 선택되면 수신 측을 한 번에 오디오 스레드로 넘긴다.
/// 사용이 끝난 곡은 반대 방향으로 보내 큰 음원 해제가 콜백을 지연시키지 않게 한다.
struct OutputPorts {
    rx: Receiver<Sound>,
    previews: Receiver<Option<Box<dyn amm_runtime::mixer::Preview>>>,
    songs: Receiver<Option<Box<SongPlayback>>>,
    retired: Sender<Box<SongPlayback>>,
    cursors: CursorBuffer,
    wave: WaveSnapshot,
    control: Arc<ahead::Control>,
}

fn output<T: cpal::SizedSample + cpal::FromSample<f32>>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    layout: Layout,
    ports: OutputPorts,
) -> Result<Stream> {
    let OutputPorts {
        rx,
        previews,
        songs,
        retired,
        cursors,
        wave,
        control,
    } = ports;
    let mut history = OutputHistory::default();
    let channels = config.channels as usize;
    debug_assert_eq!(channels, layout.channels());
    let order = layout.device_order();
    let rate = config.sample_rate.0;
    let engine = ahead::Engine {
        mixer: Mixer::with_output(rate, layout),
        rx,
        previews,
        control,
    };
    let mut renderer = ahead::Output::new(engine, songs, retired, cursors, rate, channels)?;
    Ok(device.build_output_stream(
        config,
        move |data: &mut [T], _| {
            let frames = data.len() / channels;
            let emit = |index: usize, samples: &[f32]| {
                let mono = samples.iter().sum::<f32>() / samples.len() as f32;
                let frame = &mut data[index * channels..(index + 1) * channels];
                for (dst, &slot) in frame.iter_mut().zip(&order[..samples.len()]) {
                    *dst = T::from_sample(samples[slot]);
                }
                history.push(mono);
            };
            renderer.render(frames, emit);
            history.publish(&wave);
        },
        |e| eprintln!("audio: {e}"),
        None,
    )?)
}
pub struct Audio {
    pub engine: Arc<ahead::Control>,
    pub plugin: Option<crate::plugin::Session>,
    pub previews: Sender<Option<Box<dyn amm_runtime::mixer::Preview>>>,
    pub meters: amm_runtime::fx::Meters,
    pub layout: Option<Layout>,
    pub format: cpal::SampleFormat,
    pub rate: u32,
    pub master_percent: u8,
    wave: WaveSnapshot,
    pub cursors: CursorBuffer,
    pub tx: Sender<Sound>,
    songs: Sender<Option<Box<SongPlayback>>>,
    retired: Receiver<Box<SongPlayback>>,
    position: Option<Arc<AtomicU64>>,
    preparing: Option<crate::busy::Task<Player>>,
    _stream: Option<Stream>,
    pub status: String,
}
impl Audio {
    pub fn detach_plugin(&mut self) {
        if self.plugin.take().is_some() {
            let _ = self.previews.send(None);
        }
    }
    // 미리듣기 중에는 기본 설정인 트랙에도 독립 버스가 필요하다.
    pub fn monitoring(&self) -> amm_runtime::fx::Meters {
        if self.plugin.is_some() && !self.meters.enabled() {
            amm_runtime::fx::Meters::new(1)
        } else {
            self.meters.clone()
        }
    }
    pub fn start_song(&mut self, p: &Project, beat: f64) -> Result<()> {
        let layout = self.layout.context("오디오 출력 없음")?;
        let project = p.clone();
        let rate = self.rate;
        let meters = (self.meters.enabled() || self.plugin.is_some()).then(|| self.monitoring());
        let task = crate::busy::Task::interruptible("musician-prepare", move |cancelled| {
            let mut player = Player::from_project(project, rate, layout)?;
            if let Some(meters) = meters {
                player.monitor(meters);
            }
            if !cancelled.load(Ordering::Relaxed) {
                player.enable_playback_cache(amm_runtime::checkpoint::Cache::shared());
            }
            player.seek_interruptible(beat, || cancelled.load(Ordering::Relaxed));
            if !cancelled.load(Ordering::Relaxed) {
                player.play();
            }
            Ok(player)
        })?;
        self.stop_song();
        self.preparing = Some(task);
        Ok(())
    }

    pub fn poll_song(&mut self) -> Result<()> {
        let Some(result) = self.preparing.as_ref().and_then(crate::busy::Task::poll) else {
            return Ok(());
        };
        self.preparing = None;
        let player = result?;
        let position = Arc::new(AtomicU64::new(player.position().to_bits()));
        self.engine.filled.store(0, Ordering::Relaxed);
        self.engine.buffering.store(true, Ordering::Release);
        self.songs
            .send(Some(Box::new(SongPlayback {
                player,
                position: position.clone(),
            })))
            .map_err(|_| anyhow::anyhow!("오디오 재생 스레드 종료"))?;
        self.position = Some(position);
        Ok(())
    }

    pub fn preparing(&self) -> bool {
        self.preparing.is_some()
    }
    pub fn buffering(&self) -> bool {
        self.preparing()
            || (self.position.is_some() && self.engine.buffering.load(Ordering::Acquire))
    }

    pub fn buffer_percent(&self) -> Option<u8> {
        if let Some(job) = &self.preparing {
            return job.progress.percent();
        }
        self.buffering()
            .then(|| self.engine.filled.load(Ordering::Relaxed))
    }

    pub fn stop_song(&mut self) {
        // 수신기를 버리면 정지하거나 다른 위치를 선택한 뒤 도착한 결과는 재생되지 않는다.
        self.preparing = None;
        if self.position.take().is_some() {
            let _ = self.songs.send(None);
        }
    }
    pub fn song_position(&mut self) -> Option<(f64, bool)> {
        // Drop completed project snapshots on the UI thread.
        for previous in self.retired.try_iter() {
            drop(previous);
        }
        let beat = f64::from_bits(self.position.as_ref()?.load(Ordering::Acquire));
        let playing = !beat.is_sign_negative();
        if !playing {
            self.position = None;
        }
        Some((beat.abs(), playing))
    }
    pub fn output_available(&self) -> bool {
        self._stream.is_some()
    }
    pub fn sync_effects(&self, project: &Project) {
        if let Some(layout) = self.layout {
            let rack =
                amm_runtime::fx::Rack::monitored(project, self.rate, layout, self.monitoring());
            let _ = self.tx.send(Sound::Effects(Box::new(rack)));
        }
    }
    pub fn sync_channels(&self, project: &Project) {
        let _ = self.tx.send(Sound::ChannelLevels(project.channel_levels()));
        let _ = self.tx.send(Sound::ChannelPositions(
            project.tracks.iter().map(|t| t.position).collect(),
        ));
    }
    pub fn waveform(&self) -> Option<[f32; WAVE_FRAMES]> {
        self._stream.as_ref()?;
        self.wave.lock().ok().map(|samples| *samples)
    }
    pub fn new(preferred: Option<crate::device_output::Settings>) -> Self {
        let first = Self::connect(preferred);
        match first.or_else(|e| {
            if preferred.is_some() {
                Self::connect(None)
            } else {
                Err(e)
            }
        }) {
            Ok(audio) => audio,
            Err(e) => Self {
                engine: Default::default(),
                meters: Default::default(),
                plugin: None,
                previews: mpsc::channel().0,
                layout: None,
                format: cpal::SampleFormat::F32,
                rate: 0,
                master_percent: 100,
                tx: mpsc::channel().0,
                cursors: Default::default(),
                wave: Arc::new(Mutex::new([0.; WAVE_FRAMES])),
                songs: mpsc::channel().0,
                retired: mpsc::channel().1,
                position: None,
                preparing: None,
                _stream: None,
                status: format!("오디오 출력 없음 · {e}"),
            },
        }
    }

    pub fn connect(request: Option<crate::device_output::Settings>) -> Result<Self> {
        let crate::device_output::DeviceOutput {
            device,
            config,
            layout,
        } = crate::device_output::select(request)?;
        let (tx, rx) = mpsc::channel();
        let (previews, preview_rx) = mpsc::channel();
        let (songs, song_rx) = mpsc::channel();
        let (retire, retired) = mpsc::channel();
        let wave = Arc::new(Mutex::new([0.; WAVE_FRAMES]));
        let cursors = Arc::new(Mutex::new(Vec::new()));
        let engine = Arc::<ahead::Control>::default();
        let ports = OutputPorts {
            rx,
            previews: preview_rx,
            songs: song_rx,
            retired: retire,
            cursors: cursors.clone(),
            wave: wave.clone(),
            control: engine.clone(),
        };
        macro_rules! open {
            ($t:ty) => {
                output::<$t>(&device, &config.config(), layout, ports)?
            };
        }
        let stream = crate::device_output::with_sample_type!(config.sample_format(), open, "출력");
        stream.play()?;
        let rate = config.sample_rate().0;
        Ok(Self {
            engine,
            meters: Default::default(),
            plugin: None,
            previews,
            layout: Some(layout),
            format: config.sample_format(),
            rate,
            master_percent: 100,
            tx,
            cursors,
            wave,
            songs,
            retired,
            position: None,
            preparing: None,
            _stream: Some(stream),
            status: "오디오 연결됨".into(),
        })
    }
}
pub struct Mic {
    stream: Stream,
    buf: Arc<Mutex<Vec<f32>>>,
    rate: u32,
    channels: u16,
}

fn capture<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    buf: Arc<Mutex<Vec<f32>>>,
) -> Result<Stream>
where
    T: cpal::SizedSample,
    f32: cpal::FromSample<T>,
{
    use cpal::Sample;
    let limit = config.sample_rate.0 as usize * 120 * usize::from(config.channels);
    Ok(device.build_input_stream(
        config,
        move |data: &[T], _| {
            if let Ok(mut out) = buf.lock() {
                let remaining = limit.saturating_sub(out.len());
                out.extend(data.iter().take(remaining).map(|&v| f32::from_sample(v)));
            }
        },
        |e| eprintln!("mic: {e}"),
        None,
    )?)
}
impl Mic {
    pub fn start() -> Result<Self> {
        let device = cpal::default_host()
            .default_input_device()
            .context("마이크 없음")?;
        let format = device.default_input_config()?;
        let config = format.config();
        let buf = Arc::new(Mutex::new(Vec::new()));
        macro_rules! stream {
            ($t:ty) => {
                capture::<$t>(&device, &config, buf.clone())?
            };
        }
        let stream =
            crate::device_output::with_sample_type!(format.sample_format(), stream, "입력");
        stream.play()?;
        Ok(Self {
            stream,
            buf,
            rate: config.sample_rate.0,
            channels: config.channels,
        })
    }
    pub fn finish(self) -> crate::project::Sample {
        drop(self.stream);
        crate::project::Sample {
            rate: self.rate,
            channels: self.channels,
            source: "마이크".into(),
            format: crate::project::PcmFormat::F32,
            pcm: Arc::new(crate::project::Pcm::from_values(std::mem::take(
                &mut *self.buf.lock().unwrap(),
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn test_audio() -> (Audio, Receiver<Sound>) {
        let (tx, rx) = mpsc::channel();
        let audio = Audio {
            engine: Default::default(),
            plugin: None,
            previews: mpsc::channel().0,
            meters: Default::default(),
            layout: None,
            format: cpal::SampleFormat::F32,
            rate: 0,
            tx,
            master_percent: 100,
            wave: Arc::new(Mutex::new([0.; WAVE_FRAMES])),
            cursors: Default::default(),
            songs: mpsc::channel().0,
            retired: mpsc::channel().1,
            position: None,
            preparing: None,
            _stream: None,
            status: String::new(),
        };
        (audio, rx)
    }

    #[test]
    fn stop_during_preparation_never_publishes_the_old_song() -> Result<()> {
        let (mut audio, _rx) = test_audio();
        let (sender, songs) = mpsc::channel();
        audio.songs = sender;
        audio.rate = 48000;
        audio.layout = Some(Layout::Stereo);
        let mut project = Project::studio();
        project.tracker_end = Some(8.);
        audio.start_song(&project, 4.)?;
        assert!(audio.buffering());
        audio.stop_song();
        audio.poll_song()?;
        assert!(!audio.buffering());
        audio.start_song(&project, 1.)?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while audio.preparing() {
            audio.poll_song()?;
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let current = songs.try_recv()?.unwrap();
        assert!((current.player.position() - 1.).abs() < 0.001);
        assert!(current.player.playing());
        assert!(songs.try_recv().is_err());
        assert!(audio.buffering());
        audio.engine.buffering.store(false, Ordering::Release);
        assert!(!audio.buffering());
        Ok(())
    }

    #[test]
    fn studio_position_changes_reach_sustained_channel_voices() {
        let (audio, rx) = test_audio();
        let mut project = Project::studio();
        let mut mixer = Mixer::with_output(48000, Layout::Surround71);
        let (patch_id, patch, sample) = project.playback_voice(project.tracks[0].patch, 60);
        project.tracks[0].position = Some([-1., 0., 0.]);
        audio.sync_channels(&project);
        audio
            .tx
            .send(Sound::On(Box::new(amm_runtime::mixer::NoteOn {
                member: None,
                identity: (patch_id, 60),
                pitch_curve: None,
                articulation: None,
                id: 1,
                channel: Some(0),
                patch_id,
                patch,
                sample,
                key: 60,
                velocity: 0.8,
            })))
            .unwrap();
        let mut peaks = |project: &Project| {
            audio.sync_channels(project);
            mixer.apply(rx.try_iter());
            let mut peaks = [0f32; 8];
            mixer.render_output(1200, |i, frame| {
                if i > 240 {
                    for (peak, &v) in peaks.iter_mut().zip(frame) {
                        *peak = peak.max(v.abs());
                    }
                }
            });
            peaks
        };
        let left = peaks(&project);
        assert!(left[6] > 0.001 && left[7] < 0.00001);
        project.tracks[0].position = None;
        let centered = peaks(&project);
        assert!(centered[7] > 0.001 && (centered[6] - centered[7]).abs() < 0.00001);
    }
    #[test]
    fn waveform_keeps_the_latest_output_in_order_across_busy_ui_and_silence() {
        let mut history = OutputHistory::default();
        let snapshot = Arc::new(Mutex::new([0.; WAVE_FRAMES]));
        let reading = snapshot.lock().unwrap();
        for i in 0..WAVE_FRAMES + 3 {
            history.push(i as f32);
        }
        history.publish(&snapshot);
        drop(reading);
        history.publish(&snapshot);
        assert!(
            snapshot
                .lock()
                .unwrap()
                .iter()
                .enumerate()
                .all(|(i, &v)| v == (i + 3) as f32)
        );
        for _ in 0..WAVE_FRAMES {
            history.push(0.);
        }
        history.publish(&snapshot);
        assert!(snapshot.lock().unwrap().iter().all(|&v| v == 0.));
    }
}
