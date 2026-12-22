//! 같은 입력 장치에서 활성화한 채널을 한 콜백의 동일 프레임으로 자른다.
//! UI 갱신이나 다음 반복을 위한 디스크 읽기로 녹음 경계가 밀리지 않는다.
use super::*;
use crate::project::{Pcm, PcmFormat};
use amm_runtime::mixer::{NoteOn, Sound};
use cpal::{
    Stream,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

const LIMIT: usize = 256 * 1024 * 1024 / 4;
#[derive(Default)]
pub(super) struct Settings {
    devices: Vec<String>,
    device: usize,
    mask: Vec<bool>,
    repeats: usize,
    backing: bool,
}
fn device(index: usize, name: Option<&str>) -> Result<cpal::Device> {
    let host = cpal::default_host();
    if index == 0 {
        return host.default_input_device().context(tr("입력 장치"));
    }
    let d = host
        .input_devices()?
        .nth(index - 1)
        .context(tr("입력 장치"))?;
    ensure!(d.name().ok().as_deref() == name, "{}", tr("입력 장치"));
    Ok(d)
}
struct Plan {
    device: usize,
    name: Option<String>,
    inputs: Vec<usize>,
    passes: usize,
    at: f64,
    seconds: f64,
    rate: u32,
    channels: usize,
}
impl Plan {
    fn frames(&self) -> Result<usize> {
        let n = (self.seconds * self.rate as f64).round() as usize;
        ensure!(
            !self.inputs.is_empty()
                && self.inputs.iter().all(|i| *i < self.channels)
                && self.passes > 0
                && n >= 4,
            "{}",
            tr("입력 장치")
        );
        ensure!(
            n.saturating_mul(self.passes)
                .saturating_mul(self.inputs.len())
                <= LIMIT,
            "{} ≤ 256 MiB",
            tr("녹음")
        );
        Ok(n)
    }
}
impl Settings {
    fn configure(&mut self) -> Result<()> {
        let d = device(
            self.device,
            self.devices
                .get(self.device.wrapping_sub(1))
                .map(String::as_str),
        )?;
        let n = d.default_input_config()?.channels();
        self.mask = (0..n).map(|i| i < 2).collect();
        Ok(())
    }
    pub(super) fn ui(&mut self, app: &mut Studio, bars: usize, ui: &mut Ui) {
        self.repeats = self.repeats.max(1);
        ui.horizontal_wrapped(|ui| {
            let old = self.device;
            let refresh = ui.button(format!("{} ↻", tr("입력 장치"))).clicked();
            if refresh {
                self.device = 0;
                self.devices = cpal::default_host()
                    .input_devices()
                    .into_iter()
                    .flatten()
                    .map(|d| d.name().unwrap_or_default())
                    .collect();
            }
            egui::ComboBox::from_id_salt("input-device")
                .width(164.)
                .selected_text(
                    self.devices
                        .get(self.device.wrapping_sub(1))
                        .map_or(tr("시스템 설정"), String::as_str),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.device, 0, tr("시스템 설정"));
                    for (i, d) in self.devices.iter().enumerate() {
                        ui.selectable_value(&mut self.device, i + 1, d);
                    }
                });
            if refresh || old != self.device {
                self.mask.clear();
                if let Err(e) = self.configure() {
                    app.status = Status::Error(e.to_string());
                }
            }
            ui.label(tr("반복 횟수"));
            ui.add(Number::new(&mut self.repeats).range(1..=64));
            ui.checkbox(&mut self.backing, tr("반주 재생"));
        });
        ui.horizontal_wrapped(|ui| {
            if self.mask.is_empty() {
                ui.label(tr("입력 장치"));
                ui.label("↻");
            }
            for (i, on) in self.mask.iter_mut().enumerate() {
                ui.checkbox(on, format!("IN {}", i + 1));
            }
            if ui
                .add_enabled(
                    self.mask.iter().any(|v| *v),
                    egui::Button::new(format!("● {}", tr("녹음"))),
                )
                .clicked()
                && let Err(e) = self.start(app, bars)
            {
                app.status = Status::Error(e.to_string());
            }
        });
    }
    fn start(&self, app: &mut Studio, bars: usize) -> Result<()> {
        let name = self.devices.get(self.device.wrapping_sub(1)).cloned();
        let cfg = device(self.device, name.as_deref())?.default_input_config()?;
        let at = app.tr.beat;
        let time = SongTime::new(&app.p, 0);
        let seconds = time.seconds(at + bars as f64 * app.rhythm.bar_beats()) - time.seconds(at);
        let plan = Plan {
            device: self.device,
            name,
            inputs: self
                .mask
                .iter()
                .enumerate()
                .filter_map(|(i, &on)| on.then_some(i))
                .collect(),
            passes: self.repeats,
            at,
            seconds,
            rate: cfg.sample_rate().0,
            channels: cfg.channels() as usize,
        };
        plan.frames()?;
        if self.backing {
            ensure!(app.audio.output_available(), "{}", tr("출력 장치"));
            let p = app.p.clone();
            let start = time.seconds(at);
            let rate = plan.rate;
            app.read_file(
                tr("반주 재생").into(),
                move || backing(p, rate, start, seconds),
                move |app, res| {
                    if let Err(e) = res.and_then(|s| arm(app, plan, Some(s))) {
                        app.status = Status::Error(e.to_string());
                    }
                },
            );
        } else {
            arm(app, plan, None)?;
        }
        Ok(())
    }
}

fn backing(mut p: Project, rate: u32, start: f64, seconds: f64) -> Result<Sound> {
    // 반복 점프를 펼치지 않고 선택한 악보 구간을 딱 한 번 렌더링한다.
    p.controls
        .retain(|c| !matches!(c.action, crate::project::Action::Jump { .. }));
    p.song_info
        .initial_controls
        .retain(|a| !matches!(a, crate::project::Action::Jump { .. }));
    let mut player =
        amm_runtime::Player::from_project(p, rate, amm_runtime::spatial::Layout::Stereo)?;
    let frames = (seconds * rate as f64).round() as usize;
    ensure!(
        (4..=LIMIT / 2).contains(&frames),
        "{} ≤ 256 MiB",
        tr("반주 재생")
    );
    let mut data = Vec::new();
    data.try_reserve_exact(frames * 2)?;
    let a = (start * rate as f64).round() as u64;
    player.render_export(None, a, a + frames as u64, false, |_, pcm| {
        data.extend_from_slice(pcm);
        Ok(())
    })?;
    data.resize(frames * 2, 0.);
    let mut project = Project::empty();
    let id = project.add_sample(
        "Loop",
        Sample {
            rate,
            channels: 2,
            format: PcmFormat::F32,
            source: String::new(),
            pcm: Arc::new(Pcm::from_values(data)),
        },
        60,
        Family::Keys,
    );
    let q = &mut project.patches[id];
    q.points = [0, 0, frames, frames];
    q.attack = 0.;
    q.mode = PlayMode::Loop;
    Ok(Sound::On(Box::new(NoteOn {
        member: None,
        identity: (id, 60),
        articulation: None,
        pitch_curve: None,
        id: u64::MAX - 20,
        channel: None,
        patch_id: id,
        patch: q.clone(),
        sample: project.samples[0].clone(),
        key: 60,
        velocity: 1.,
    })))
}

struct Buffer {
    tracks: Vec<Vec<f32>>,
    inputs: Vec<usize>,
    channels: usize,
    limit: usize,
}
impl Buffer {
    fn new(p: &Plan) -> Result<Self> {
        let limit = p.frames()? * p.passes;
        let mut tracks = Vec::new();
        for _ in &p.inputs {
            let mut data = Vec::new();
            data.try_reserve_exact(limit)?;
            tracks.push(data);
        }
        Ok(Self {
            tracks,
            inputs: p.inputs.clone(),
            channels: p.channels,
            limit,
        })
    }
    fn push<T: cpal::Sample>(&mut self, data: &[T]) -> usize
    where
        f32: cpal::FromSample<T>,
    {
        use cpal::Sample;
        let remaining = self.limit - self.tracks[0].len();
        for frame in data.chunks_exact(self.channels).take(remaining) {
            for (dest, &ch) in self.tracks.iter_mut().zip(&self.inputs) {
                dest.push(f32::from_sample(frame[ch]));
            }
        }
        self.tracks[0].len()
    }
}
pub(crate) struct Recording {
    pub(crate) stop_requested: bool,
    stream: Stream,
    buffer: Arc<Mutex<Buffer>>,
    frames: Arc<AtomicUsize>,
    plan: Plan,
    failure: std::sync::mpsc::Receiver<String>,
    backing: bool,
}

fn arm(app: &mut Studio, plan: Plan, guide: Option<Sound>) -> Result<()> {
    let input = device(plan.device, plan.name.as_deref())?;
    let format = input.default_input_config()?;
    let cfg = format.config();
    ensure!(
        plan.rate == cfg.sample_rate.0 && plan.channels == cfg.channels as usize,
        "{}",
        tr("입력 장치")
    );
    let buffer = Arc::new(Mutex::new(Buffer::new(&plan)?));
    let frames = Arc::new(AtomicUsize::new(0));
    let (tx, failure) = std::sync::mpsc::channel();
    let b = buffer.clone();
    let f = frames.clone();
    macro_rules! open {
        ($t:ty) => {
            input.build_input_stream(
                &cfg,
                move |data: &[$t], _| {
                    if let Ok(mut buf) = b.lock() {
                        f.store(buf.push(data), Ordering::Release);
                    }
                },
                move |e| {
                    let _ = tx.send(e.to_string());
                },
                None,
            )?
        };
    }
    let stream = crate::device_output::with_sample_type!(format.sample_format(), open, "입력");
    stream.play()?;
    let backing = guide.is_some();
    if let Some(sound) = guide {
        app.audio
            .tx
            .send(sound)
            .map_err(|_| anyhow::anyhow!("{}", tr("출력 장치")))?;
    }
    app.recording = Some(Recording {
        stop_requested: false,
        stream,
        buffer,
        frames,
        plan,
        failure,
        backing,
    });
    Ok(())
}

// 입력별로 한 트랙만 만들고 첫 테이크를 활성화한다. 나머지 테이크의 PCM도
// AMM 샘플 목록에 저장하므로 재개방 뒤에도 선택을 바꿀 수 있다.
fn commit(p: &mut Project, buf: Buffer, plan: &Plan) -> Result<Id> {
    let frames = plan.frames()?;
    ensure!(
        buf.tracks.first().is_some_and(|v| v.len() >= 4),
        "{}",
        tr("녹음")
    );
    let mut first = None;
    for (mut data, input) in buf.tracks.into_iter().zip(buf.inputs) {
        let group = rand::random::<u64>().max(1);
        for k in 0..plan.passes {
            let start = k * frames;
            let end = (start + frames).min(data.len());
            if end < start + 4 {
                break;
            }
            let name = format!("IN {} · {} {}", input + 1, tr("테이크"), k + 1);
            let pcm = if plan.passes == 1 {
                std::mem::take(&mut data)
            } else {
                data[start..end].to_vec()
            };
            let sample = Sample {
                rate: plan.rate,
                channels: 1,
                format: PcmFormat::F32,
                source: name.clone(),
                pcm: Arc::new(Pcm::from_values(pcm)),
            };
            let q = audio::store(p, &name, sample, group);
            if k == 0 {
                // 채널 이름은 선택한 테이크가 바뀌어도 정확하도록 입력 번호만 표시한다.
                let t = p.track(&format!("IN {}", input + 1), q);
                let id = audio::place(p, q, plan.at, Some(t));
                first.get_or_insert(id);
            }
        }
    }
    first.context(tr("녹음"))
}
pub(super) fn monitor(app: &mut Studio, state: &mut State, ui: &mut Ui) {
    let rec = app.recording.as_ref().unwrap();
    let pass = rec.plan.frames().unwrap();
    let n = rec.frames.load(Ordering::Acquire);
    let total = pass * rec.plan.passes;
    let error = rec.failure.try_recv().ok();
    let mut stop = rec.stop_requested || n >= total || error.is_some();
    let mut cancel = false;
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!(
            "● {}  {}/{}",
            tr("테이크"),
            (1 + n / pass).min(rec.plan.passes),
            rec.plan.passes
        ));
        ui.add(
            egui::ProgressBar::new(n as f32 / total as f32)
                .desired_width(172.)
                .show_percentage(),
        );
        stop |= ui.button(tr("정지")).clicked();
        cancel = ui.button(tr("취소")).clicked();
    });
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(25));
    let time = SongTime::new(&app.p, 0);
    app.tr.beat = time
        .beat_at_seconds(time.seconds(rec.plan.at) + (n % pass) as f64 / f64::from(rec.plan.rate));
    if !stop && !cancel {
        return;
    }
    let rec = app.recording.take().unwrap();
    drop(rec.stream);
    if rec.backing {
        let _ = app.audio.tx.send(Sound::Clear);
    }
    app.tr.beat = rec.plan.at;
    if !cancel {
        let mut b = rec.buffer.lock().unwrap();
        let buf = Buffer {
            tracks: std::mem::take(&mut b.tracks),
            inputs: std::mem::take(&mut b.inputs),
            channels: b.channels,
            limit: b.limit,
        };
        drop(b);
        match commit(&mut app.p, buf, &rec.plan) {
            Ok(id) => {
                tracks_added(app);
                state.selected = Some(id);
                state.tab = 1;
                select(app, id);
                changed(app, true);
            }
            Err(e) => app.status = Status::Error(e.to_string()),
        }
    }
    if let Some(e) = error {
        app.status = Status::Error(e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn plan() -> Plan {
        Plan {
            device: 0,
            name: None,
            inputs: vec![2, 0],
            passes: 3,
            at: 4.,
            seconds: 0.125,
            rate: 8000,
            channels: 3,
        }
    }
    #[test]
    fn interleaved_multitrack_takes_use_exact_boundaries() -> Result<()> {
        let plan = plan();
        let mut buf = Buffer::new(&plan)?;
        let input: Vec<_> = (0..3500)
            .flat_map(|i| [i as f32 / 8192., 0., -(i as f32) / 8192.])
            .collect();
        for block in input.chunks(127 * 3) {
            buf.push(block);
        }
        assert_eq!(buf.tracks[0].len(), 3000);
        let mut p = Project::studio();
        let n = p.tracks.len();
        let q = p.patches.len();
        let id = commit(&mut p, buf, &plan)?;
        assert_eq!(id, Id::Audio(n, 0));
        assert_eq!((p.tracks.len(), p.patches.len()), (n + 2, q + 6));
        assert_eq!(p.tracks[n].notes[0].at, p.tracks[n + 1].notes[0].at);
        for j in 0..6 {
            let s = &p.samples[p.patches[q + j].sample];
            assert_eq!(s.frames(), 1000);
            assert_eq!(
                s.pcm[12],
                (if j < 3 { -1. } else { 1. }) * ((j % 3 * 1000 + 12) as f32 / 8192.)
            );
        }
        assert_ne!(
            p.patches[q].clip.unwrap().take_group,
            p.patches[q + 3].clip.unwrap().take_group
        );
        p.tracks[n].notes[0].patch = Some(q + 2);
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("takes.amm");
        p.save(&path)?;
        let restored = Project::open(&path)?;
        assert_eq!(restored.tracks[n].notes[0].patch, Some(q + 2));
        assert_eq!(restored.patches[q].clip, restored.patches[q + 2].clip);
        Ok(())
    }
    #[test]
    fn short_stop_and_input_limits() -> Result<()> {
        let mut p = Project::studio();
        let plan = plan();
        let mut buf = Buffer::new(&plan)?;
        buf.push(&vec![0.1f32; 3 * 1456]);
        let base = p.patches.len();
        commit(&mut p, buf, &plan)?;
        assert_eq!(p.patches.len(), base + 4);
        assert_eq!(p.samples[p.patches[base + 1].sample].frames(), 456);
        assert!(
            Plan {
                seconds: 1e10,
                ..plan
            }
            .frames()
            .is_err()
        );
        Ok(())
    }
    #[test]
    fn loop_fills_empty_song() -> Result<()> {
        let Sound::On(v) = backing(Project::studio(), 8000, 1., 2.)? else {
            unreachable!()
        };
        assert_eq!(v.sample.frames(), 16000);
        assert_eq!(v.patch.points, [0, 0, 16000, 16000]);
        Ok(())
    }
}
