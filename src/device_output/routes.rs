//! 앱의 출력 스트림만 연결한다. 시스템 기본 장치와 다른 앱의 경로는 건드리지 않는다.
use super::{
    Capabilities, Settings, device,
    mix::{Mix, Reader},
    with_sample_type,
};
use anyhow::{Context, Result};
use cpal::{
    Device, Stream,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

pub(super) struct Choice {
    pub key: String,
    pub label: String,
    pub speakers: Option<usize>,
    pub current: bool,
}

fn native_devices() -> Result<Vec<(String, String, Device)>> {
    let mut seen = std::collections::HashMap::new();
    let mut devices = Vec::new();
    for dev in cpal::default_host().output_devices()? {
        let Ok(name) = dev.name() else { continue };
        let n = seen.entry(name.clone()).or_insert(0);
        *n += 1;
        let label = if *n > 1 {
            format!("{name} ({n})")
        } else {
            name.clone()
        };
        devices.push((format!("cpal:{n}:{name}"), label, dev));
    }
    Ok(devices)
}

pub(super) fn choices() -> Result<Vec<Choice>> {
    if cfg!(target_os = "linux")
        && let Ok(routes) = crate::output::OutputRoutes::read()
        && !routes.sinks.is_empty()
    {
        return Ok(routes
            .sinks
            .iter()
            .map(|s| Choice {
                key: format!("pulse:{}", s.name),
                label: s.label().to_owned(),
                speakers: s.channels(),
                current: Some(s.index) == routes.current,
            })
            .collect());
    }
    let default = device()?;
    let mut result = vec![];
    for (key, label, dev) in native_devices()? {
        #[cfg(windows)]
        let current = matches!((dev.as_inner(),default.as_inner()),
            (cpal::platform::DeviceInner::Wasapi(a),cpal::platform::DeviceInner::Wasapi(b)) if a==b);
        #[cfg(not(windows))]
        let current = label == default.name()?;
        let speakers = dev
            .default_output_config()
            .ok()
            .map(|cfg| cfg.channels() as usize);
        result.push(Choice {
            key,
            label,
            speakers,
            current,
        });
    }
    Ok(result)
}

struct Endpoint {
    key: String,
    id: usize,
    active: Arc<AtomicBool>,
    _stream: Stream,
}

impl Drop for Endpoint {
    fn drop(&mut self) {
        self.active.store(false, Ordering::Release);
    }
}

pub struct Streams {
    mix: Arc<Mix>,
    next_id: usize,
    live: Vec<Endpoint>,
    errors: mpsc::Receiver<(usize, String)>,
    tx: mpsc::Sender<(usize, String)>,
}
impl Streams {
    pub fn new(
        settings: Settings,
        devices: &[String],
        render: impl FnMut(&mut [f32]) + Send + 'static,
    ) -> Result<Self> {
        let (tx, errors) = mpsc::channel();
        let mut streams = Self {
            mix: Arc::new(Mix::new(settings, render)),
            next_id: 1,
            live: vec![],
            tx,
            errors,
        };
        streams.replace(devices)?;
        Ok(streams)
    }

    #[allow(dead_code)]
    pub fn output_count(&self) -> usize {
        self.live.len()
    }

    pub fn selected(&self) -> Vec<String> {
        self.live
            .iter()
            .filter(|p| !p.key.is_empty())
            .map(|p| p.key.clone())
            .collect()
    }

    fn open(&mut self, key: &str) -> Result<Endpoint> {
        let pulse = key.strip_prefix("pulse:");
        let device = if key.is_empty() || pulse.is_some() {
            device()?
        } else {
            native_devices()?
                .into_iter()
                .find(|(k, _, _)| k == key)
                .context("Output device unavailable")?
                .2
        };
        let caps = Capabilities::query(&device)?;
        let preferred = self.mix.settings;
        let settings = if caps.config(preferred).is_some() {
            preferred
        } else {
            caps.default
        };
        let supported = caps.config(settings).context("Unsupported output format")?;
        let mut cfg = supported.config();
        // ALSA 기본 100ms 큐는 두 장치 사이의 시작 편차가 커질 수 있다.
        // Pulse 가상 출력에서만 약 20ms의 동일한 큐를 요청한다.
        if pulse.is_some()
            && let cpal::SupportedBufferSize::Range { min, max } = supported.buffer_size()
        {
            let frames = (settings.rate / 50).next_power_of_two();
            if (*min..=*max).contains(&frames) {
                cfg.buffer_size = cpal::BufferSize::Fixed(frames);
            }
        }
        let id = self.next_id;
        self.next_id += 1;
        let active = Arc::new(AtomicBool::new(false));
        let enabled = active.clone();
        let mix = self.mix.clone();
        let tx = self.tx.clone();
        let mut reader = Reader::default();
        let before = pulse.map(|_| crate::output::stream_ids()).transpose()?;
        macro_rules! open {
            ($t:ty) => {
                device.build_output_stream(
                    &cfg,
                    move |data: &mut [$t], _| {
                        if enabled.load(Ordering::Acquire) {
                            reader.read(&mix, id, settings, data);
                        } else {
                            data.fill(<$t as cpal::Sample>::EQUILIBRIUM);
                        }
                    },
                    move |e| {
                        let _ = tx.send((id, e.to_string()));
                    },
                    None,
                )?
            };
        }
        let stream = with_sample_type!(settings.format, open, "출력");
        stream.play()?;
        if let (Some(sink), Some(ids)) = (pulse, before) {
            crate::output::route_new(&ids, sink)?;
        }
        Ok(Endpoint {
            key: key.to_owned(),
            id,
            active,
            _stream: stream,
        })
    }

    pub fn replace(&mut self, keys: &[String]) -> Result<()> {
        let mut wanted: Vec<_> = keys.iter().map(String::as_str).collect();
        if wanted.is_empty() {
            wanted.push("");
        }
        // 새 장치가 모두 열리기 전까지 기존 출력을 유지하고 새 스트림은 무음으로 둔다.
        let mut added = Vec::<Endpoint>::new();
        for key in &wanted {
            if !self.live.iter().chain(&added).any(|e| e.key == *key) {
                added.push(self.open(key).with_context(|| {
                    format!(
                        "{} · {key}",
                        crate::i18n::tr("출력 설정을 적용할 수 없습니다.")
                    )
                })?);
            }
        }
        self.live.extend(added);
        let leader = self
            .live
            .iter()
            .find(|e| wanted.contains(&e.key.as_str()))
            .unwrap();
        self.mix.promote(
            leader.id,
            self.live
                .iter()
                .filter(|e| wanted.contains(&e.key.as_str()))
                .count()
                > 1,
        );
        for e in &self.live {
            e.active
                .store(wanted.contains(&e.key.as_str()), Ordering::Release);
        }
        self.live.retain(|e| wanted.contains(&e.key.as_str()));
        Ok(())
    }

    // 분리된 장치의 지연 오류는 무시하고, 기준 장치가 끊기면 남은 장치에 클록을 넘긴다.
    pub fn error(&mut self) -> Option<String> {
        while let Ok((id, error)) = self.errors.try_recv() {
            if let Some(i) = self.live.iter().position(|e| e.id == id) {
                let key = self.live.remove(i).key.clone();
                if let Some(first) = self.live.first() {
                    self.mix.promote(first.id, self.live.len() > 1);
                }
                return Some(format!("{key} {error}"));
            }
        }
        None
    }
    pub fn empty(&self) -> bool {
        self.live.is_empty()
    }
}

#[cfg(all(test, target_os = "linux"))]
#[test]
#[ignore = "Requires two isolated PipeWire null sinks named AmigoTestA and AmigoTestB"]
fn two_virtual_sinks() -> Result<()> {
    use std::time::Duration;
    let a = "pulse:AmigoTestA".to_string();
    let b = "pulse:AmigoTestB".to_string();
    let list = choices()?;
    assert_eq!(list.len(), 2);
    for key in [&a, &b] {
        assert!(list.iter().any(|d| &d.key == key));
    }
    let s = Settings {
        layout: amm_runtime::spatial::Layout::Stereo,
        rate: 48000,
        format: cpal::SampleFormat::F32,
    };
    let mut t = 0.;
    let start = Arc::new(AtomicBool::new(false));
    let ready = start.clone();
    let mut streams = Streams::new(s, &[], move |pcm| {
        if !ready.load(Ordering::Acquire) {
            pcm.fill(0.);
            return;
        }
        for f in pcm.as_chunks_mut::<2>().0 {
            f.fill(0.1 * f32::sin(t));
            t += std::f32::consts::TAU * 440. / 48000.;
        }
    })?;
    streams.replace(&[a.clone(), b.clone(), b.clone()])?;
    assert_eq!(streams.selected(), [a.clone(), b.clone()]);
    std::thread::sleep(Duration::from_millis(100));
    start.store(true, Ordering::Release);
    std::thread::sleep(Duration::from_millis(900));
    assert_eq!(crate::output::stream_ids()?.len(), 2);
    assert!(streams.replace(&["pulse:no-such-sink".to_owned()]).is_err());
    assert_eq!(streams.selected(), [a, b.clone()]);
    streams.replace(std::slice::from_ref(&b))?;
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(crate::output::stream_ids()?.len(), 1);
    assert!(streams.error().is_none());
    Ok(())
}
