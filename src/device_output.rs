//! 데스크톱 두 앱의 출력 장치 선택과 입출력 샘플 형식 변환을 한 곳에서 관리한다.
use amm_runtime::spatial::Layout;
use anyhow::{Context, Result};
use cpal::{
    Device, SampleFormat, SupportedStreamConfig,
    traits::{DeviceTrait, HostTrait},
};

// 스트림을 열 때 한 번만 정수·실수 형식을 분기한다. 장치 콜백 안에서는 정적 타입을 쓴다.
macro_rules! with_sample_type {
    ($format:expr, $open:ident, $direction:literal) => {{
        use cpal::SampleFormat::*;
        match $format {
            F32 => $open!(f32),
            F64 => $open!(f64),
            I8 => $open!(i8),
            U8 => $open!(u8),
            I16 => $open!(i16),
            U16 => $open!(u16),
            I32 => $open!(i32),
            U32 => $open!(u32),
            I64 => $open!(i64),
            U64 => $open!(u64),
            other => anyhow::bail!("지원하지 않는 {} 형식 {:?}", $direction, other),
        }
    }};
}
pub(crate) use with_sample_type;

use cpal::{SampleRate, SupportedStreamConfigRange as Range};
use eframe::egui::{self, Ui};
use std::path::Path;

const LAYOUTS: [Layout; 5] = [
    Layout::Mono,
    Layout::Stereo,
    Layout::Quad,
    Layout::Surround51,
    Layout::Surround71,
];
const RATES: &[u32] = &[
    8000, 11025, 12000, 16000, 22050, 24000, 32000, 44100, 48000, 64000, 88200, 96000, 176400,
    192000, 352800, 384000,
];
// CPAL 스트림에 실제로 쓸 수 있는 형식이다. 내부 믹서의 연산은 항상 f32다.
const FORMATS: &[SampleFormat] = {
    use SampleFormat::*;
    &[I16, F32, I32, F64, I8, U8, U16, U32, I64, U64]
};

fn precision(format: SampleFormat) -> String {
    let kind = if format.is_float() {
        "실수"
    } else if format.is_uint() {
        "부호 없는 정수"
    } else {
        "정수"
    };
    format!("{}비트 {kind}", format.sample_size() * 8)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub layout: Layout,
    pub rate: u32,
    pub format: SampleFormat,
}
impl Settings {
    pub fn label(self) -> String {
        format!(
            "{} · {} Hz · {}",
            self.layout.label(),
            self.rate,
            precision(self.format)
        )
    }
    pub fn read(dir: &Path) -> Option<Self> {
        let Ok(text) = std::fs::read_to_string(dir.join("output-format")) else {
            // 기존에 스피커만 선택했다면 나머지는 장치 기본값을 사용한다.
            let old = std::fs::read_to_string(dir.join("output-channels")).ok()?;
            let layout = Layout::from_channels(old.trim().parse().ok()?)?;
            let caps = Capabilities::query(&device().ok()?).ok()?;
            return FORMATS
                .iter()
                .copied()
                .map(|format| Settings {
                    layout,
                    format,
                    ..caps.default
                })
                .filter(|s| caps.config(*s).is_some())
                .min_by_key(|s| {
                    (
                        s.format != caps.default.format,
                        s.format != SampleFormat::F32,
                    )
                });
        };
        let mut fields = text.split_whitespace();
        let layout = Layout::from_channels(fields.next()?.parse().ok()?)?;
        let rate = fields.next()?.parse().ok()?;
        let name = fields.next()?;
        let format = *FORMATS.iter().find(|f| f.to_string() == name)?;
        Some(Self {
            layout,
            rate,
            format,
        })
    }
    pub fn save(self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        std::fs::write(
            dir.join("output-format"),
            format!("{} {} {}\n", self.layout.channels(), self.rate, self.format),
        )
    }
}

struct Capabilities {
    default: Settings,
    ranges: Vec<Range>,
    speakers: Option<usize>,
}
impl Capabilities {
    fn query(device: &Device) -> Result<Self> {
        let cfg = device.default_output_config()?;
        let mut ranges: Vec<_> = device
            .supported_output_configs()
            .into_iter()
            .flatten()
            .filter(|r| {
                Layout::from_channels(r.channels()).is_some()
                    && FORMATS.contains(&r.sample_format())
            })
            .collect();
        // 열거가 불완전한 드라이버에서도 기본 스트림은 사용할 수 있다.
        if Layout::from_channels(cfg.channels()).is_some() && FORMATS.contains(&cfg.sample_format())
        {
            ranges.insert(
                0,
                Range::new(
                    cfg.channels(),
                    cfg.sample_rate(),
                    cfg.sample_rate(),
                    *cfg.buffer_size(),
                    cfg.sample_format(),
                ),
            );
        }
        let default = ranges
            .iter()
            .filter_map(|r| {
                let min = r.min_sample_rate().0.max(8000);
                let max = r.max_sample_rate().0.min(384000);
                (min <= max).then(|| Settings {
                    layout: Layout::from_channels(r.channels()).unwrap(),
                    rate: cfg.sample_rate().0.clamp(min, max),
                    format: r.sample_format(),
                })
            })
            .min_by_key(|s| {
                (
                    s.layout.channels() != cfg.channels() as usize,
                    s.layout != Layout::Stereo,
                    s.rate != cfg.sample_rate().0,
                    s.format != cfg.sample_format(),
                )
            })
            .context("사용할 수 있는 출력 형식이 없습니다")?;
        Ok(Self {
            default,
            ranges,
            speakers: None,
        })
    }
    // 세 항목을 각각 지원하더라도 그 조합을 지원하지 않을 수 있다.
    fn config(&self, s: Settings) -> Option<SupportedStreamConfig> {
        if !(8000..=384000).contains(&s.rate) {
            return None;
        }
        self.ranges
            .iter()
            .filter(|r| {
                r.channels() as usize == s.layout.channels() && r.sample_format() == s.format
            })
            .find_map(|r| r.try_with_sample_rate(SampleRate(s.rate)))
    }
    fn warning(&self, s: Settings, speakers: bool) -> Option<&'static str> {
        if self.config(s).is_none() {
            Some(
                "이 장치에서 사용할 수 없는 조합입니다. 다른 채널 수, 샘플레이트 또는 정밀도를 선택하세요.",
            )
        } else if speakers && self.speakers.is_some_and(|n| n < s.layout.channels()) {
            Some(
                "현재 스피커 수보다 채널이 많아 시스템에서 일부 채널을 합치거나 생략할 수 있습니다.",
            )
        } else {
            None
        }
    }
    fn fields(&self, ui: &mut Ui, s: &mut Settings) {
        let rates = self.rates(s.rate);
        egui::Grid::new("output-fields")
            .spacing([12., 8.])
            .show(ui, |ui| {
                let base = *s;
                field(
                    ui,
                    "스피커",
                    &mut s.layout,
                    &LAYOUTS,
                    |l| l.label().to_owned(),
                    |layout| self.warning(Settings { layout, ..base }, true),
                );
                let base = *s;
                field(
                    ui,
                    "샘플레이트",
                    &mut s.rate,
                    &rates,
                    |r| format!("{r} Hz"),
                    |rate| self.warning(Settings { rate, ..base }, false),
                );
                let base = *s;
                field(
                    ui,
                    "정밀도",
                    &mut s.format,
                    FORMATS,
                    precision,
                    |format| self.warning(Settings { format, ..base }, false),
                );
            });
    }
    fn rates(&self, current: u32) -> Vec<u32> {
        let mut rates = RATES.to_vec();
        rates.extend([current, self.default.rate]);
        for r in &self.ranges {
            rates.extend([r.min_sample_rate().0, r.max_sample_rate().0]);
        }
        rates.retain(|n| (8000..=384000).contains(n));
        // 가장 자주 쓰는 두 값은 작은 창에서도 스크롤 없이 고를 수 있게 둔다.
        rates.sort_unstable_by_key(|&n| (!matches!(n, 44100 | 48000), n));
        rates.dedup();
        rates
    }
}

pub struct DeviceOutput {
    pub device: Device,
    pub config: SupportedStreamConfig,
    pub layout: Layout,
}
fn device() -> Result<Device> {
    cpal::default_host()
        .default_output_device()
        .context("출력 장치 없음")
}
pub fn select(request: Option<Settings>) -> Result<DeviceOutput> {
    let device = device()?;
    let caps = Capabilities::query(&device)?;
    let s = request.unwrap_or(caps.default);
    let config = caps
        .config(s)
        .context("장치가 선택한 출력 조합을 지원하지 않습니다")?;
    Ok(DeviceOutput {
        device,
        config,
        layout: s.layout,
    })
}

#[derive(Default)]
pub struct Dialog {
    task: Option<crate::busy::Task<Capabilities>>,
    result: Option<Result<Capabilities>>,
    draft: Option<Settings>,
}

impl Dialog {
    pub fn open(&mut self, active: Option<Settings>) {
        self.draft = active;
        self.result = None;
        match crate::busy::Task::start("output-formats", || {
            let device = device()?;
            let mut caps = Capabilities::query(&device)?;
            // 가상 오디오 서버는 실제 스피커보다 많은 채널을 광고하기도 한다.
            caps.speakers = Some(caps.default.layout.channels());
            if cfg!(target_os = "linux")
                && let Ok(n) = crate::output::speaker_channels()
            {
                caps.speakers = Some(n);
            }
            Ok(caps)
        }) {
            Ok(job) => self.task = Some(job),
            Err(e) => self.result = Some(Err(e)),
        }
    }
    pub fn show(&mut self, ctx: &egui::Context, enabled: bool) -> Option<Settings> {
        if self.result.is_none() {
            self.result = self.task.as_ref()?.poll();
            if self.result.is_some() {
                self.task = None;
            }
        }
        let mut apply = None;
        let mut close = false;
        let dismissed = crate::dialogs::modal(ctx, "재생 출력 설정", |ui| {
            ui.strong("재생 출력 설정");
            match &self.result {
                None => {
                    ui.spinner();
                }
                Some(Err(e)) => {
                    ui.label(e.to_string());
                    let mut s = self.draft.unwrap_or(Settings {
                        layout: Layout::Stereo,
                        rate: 48000,
                        format: SampleFormat::F32,
                    });
                    Capabilities {
                        default: s,
                        ranges: vec![],
                        speakers: None,
                    }
                    .fields(ui, &mut s);
                }
                Some(Ok(caps)) => {
                    let s = self.draft.get_or_insert(caps.default);
                    caps.fields(ui, s);
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.button("장치 기본값").clicked() {
                            *s = caps.default;
                        }
                        if ui
                            .add_enabled(
                                enabled && caps.config(*s).is_some(),
                                egui::Button::new("적용"),
                            )
                            .clicked()
                        {
                            apply = Some(*s);
                        }
                        close = ui.button("취소").clicked();
                    });
                    return;
                }
            }
            close = ui.button("닫기").clicked();
        });
        if close || dismissed || apply.is_some() {
            *self = Self::default();
        }
        apply
    }
}
fn field<T: Copy + PartialEq>(
    ui: &mut Ui,
    name: &str,
    current: &mut T,
    values: &[T],
    label: impl Fn(T) -> String,
    warning: impl Fn(T) -> Option<&'static str>,
) {
    ui.label(name);
    let text = |value, reason: Option<&str>| {
        let mut text = label(value);
        if reason.is_some() {
            text.push_str("  ⚠");
        }
        text
    };
    let reason = warning(*current);
    let response = egui::ComboBox::from_id_salt(name)
        .width(174.)
        .height((ui.ctx().content_rect().height() * 0.45).min(220.))
        .selected_text(text(*current, reason))
        .show_ui(ui, |ui| {
            for &value in values {
                let warning = warning(value);
                let row = ui.selectable_value(current, value, text(value, warning));
                if let Some(reason) = warning {
                    row.on_hover_text(reason);
                }
            }
        })
        .response;
    if let Some(reason) = reason {
        response.on_hover_text(reason);
    }
    ui.end_row();
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpal::SampleFormat::{F32, I16};

    #[test]
    fn distinguishes_speaker_downmix_from_invalid_device_combinations() {
        let stereo = Settings {
            layout: Layout::Stereo,
            rate: 48000,
            format: F32,
        };
        let range = |ch, min, max, fmt| {
            Range::new(
                ch,
                SampleRate(min),
                SampleRate(max),
                cpal::SupportedBufferSize::Unknown,
                fmt,
            )
        };
        let caps = Capabilities {
            default: stereo,
            speakers: Some(2),
            ranges: vec![
                range(2, 44100, 48000, F32),
                range(2, 96000, 96000, I16),
                range(8, 48000, 48000, F32),
                range(1, 32001, 32001, I16),
            ],
        };
        let surround = Settings {
            layout: Layout::Surround71,
            ..stereo
        };
        assert_eq!(caps.config(surround).unwrap().channels(), 8);
        assert!(caps.warning(surround, true).is_some());
        assert!(caps.warning(surround, false).is_none());
        assert!(caps.warning(stereo, true).is_none());
        let high = Settings {
            rate: 96000,
            ..stereo
        };
        assert!(caps.config(high).is_none());
        let cfg = caps
            .config(Settings {
                format: I16,
                ..high
            })
            .unwrap();
        assert_eq!((cfg.sample_rate().0, cfg.sample_format()), (96000, I16));
        assert!(caps.rates(48000).contains(&32001));
        assert!(caps.rates(48000).contains(&192000));
        assert!(
            caps.config(Settings {
                layout: Layout::Quad,
                ..stereo
            })
            .is_none()
        );
    }

    #[test]
    fn output_preferences_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        for &format in FORMATS {
            let s = Settings {
                layout: Layout::Surround51,
                rate: 88200,
                format,
            };
            s.save(dir.path()).unwrap();
            assert_eq!(Settings::read(dir.path()), Some(s));
        }
    }
}
