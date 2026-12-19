//! 데스크톱 두 앱의 출력 장치 선택과 입출력 샘플 형식 변환을 한 곳에서 관리한다.
#[path = "device_output/mix.rs"]
mod mix;
#[path = "device_output/routes.rs"]
mod routes;
use amm_runtime::spatial::Layout;
use anyhow::{Context, Result};
use cpal::{
    Device, SampleFormat, SupportedStreamConfig,
    traits::{DeviceTrait, HostTrait},
};
pub use routes::Streams;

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
    format!(
        "{} bit · {}",
        format.sample_size() * 8,
        crate::i18n::tr(kind)
    )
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

fn device() -> Result<Device> {
    cpal::default_host()
        .default_output_device()
        .context("출력 장치 없음")
}

#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub settings: Settings,
    // 빈 목록은 OS의 기본 출력을 하나만 따라간다. 장치 이름은 노래에 저장하지 않는다.
    pub devices: Vec<String>,
}
impl Request {
    pub fn read(dir: &Path) -> Option<Self> {
        let settings = Settings::read(dir)?;
        let devices = std::fs::read_to_string(dir.join("output-devices.json5"))
            .ok()
            .and_then(|s| json5::from_str(&s).ok())
            .unwrap_or_default();
        Some(Self { settings, devices })
    }
    // 헤드폰처럼 다음 실행 때 빠질 수 있는 장치만 건너뛴다.
    // 저장된 원본 목록은 사용자가 설정을 다시 적용할 때만 바꾼다.
    pub fn startup(dir: &Path) -> Option<Self> {
        let mut request = Self::read(dir)?;
        if !request.devices.is_empty()
            && let Ok(list) = routes::choices()
        {
            request.retain_available(&list);
        }
        Some(request)
    }
    fn retain_available(&mut self, list: &[routes::Choice]) {
        self.devices
            .retain(|key| list.iter().any(|c| &c.key == key));
    }
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        self.settings.save(dir)?;
        std::fs::write(
            dir.join("output-devices.json5"),
            serde_json::to_vec(&self.devices)?,
        )
    }
    pub fn resolve(request: Option<&Self>) -> Result<Settings> {
        let caps = Capabilities::query(&device()?)?;
        let s = request.map_or(caps.default, |r| r.settings);
        caps.config(s)
            .context("장치가 선택한 출력 조합을 지원하지 않습니다")?;
        Ok(s)
    }
}

struct Catalog {
    caps: Capabilities,
    choices: Vec<routes::Choice>,
}

#[derive(Default)]
pub struct Dialog {
    task: Option<crate::busy::Task<Catalog>>,
    result: Option<Result<Catalog>>,
    draft: Option<Settings>,
    selected: Vec<String>,
    initial: Vec<String>,
    default_route: bool,
}

impl Dialog {
    pub fn open(&mut self, active: Option<Settings>, streams: Option<&Streams>) {
        self.draft = active;
        self.selected = streams.map(Streams::selected).unwrap_or_default();
        self.default_route = self.selected.is_empty();
        self.refresh();
    }
    fn refresh(&mut self) {
        self.result = None;
        match crate::busy::Task::start("output-formats", || {
            let caps = Capabilities::query(&device()?)?;
            let choices = routes::choices().unwrap_or_default();
            Ok(Catalog { caps, choices })
        }) {
            Ok(job) => self.task = Some(job),
            Err(e) => self.result = Some(Err(e)),
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, format_enabled: bool) -> Option<Request> {
        use crate::i18n::tr;
        if self.result.is_none() {
            self.result = self.task.as_ref()?.poll();
            if self.result.is_some() {
                self.task = None;
                if let Some(Ok(catalog)) = &self.result {
                    if self.default_route {
                        self.initial = catalog
                            .choices
                            .iter()
                            .find(|c| c.current)
                            .map(|c| vec![c.key.clone()])
                            .unwrap_or_default();
                        self.selected.clone_from(&self.initial);
                    } else {
                        self.selected
                            .retain(|key| catalog.choices.iter().any(|c| &c.key == key));
                    }
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(40));
            }
        }
        let mut apply = None;
        let mut close = false;
        let mut refresh = false;
        let dismissed = crate::dialogs::modal(ctx, "재생 출력 설정", |ui| {
            let area = ctx.content_rect();
            ui.set_width((area.width() - 40.).clamp(120., 390.));
            ui.strong(tr("재생 출력 설정"));
            match &mut self.result {
                None => {
                    ui.spinner();
                }
                Some(Err(e)) => {
                    ui.label(e.to_string());
                }
                Some(Ok(Catalog { caps, choices })) => {
                    let s = self.draft.get_or_insert(caps.default);
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(tr("동시 출력"));
                        ui.weak(format!(
                            "× {}",
                            if choices.is_empty() {
                                1
                            } else {
                                self.selected.len()
                            }
                        ));
                        refresh = ui.small_button(tr("새로 고침")).clicked();
                    });
                    egui::ScrollArea::vertical()
                        .max_height((area.height() - 155.).max(72.))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            for choice in choices.iter() {
                                let mut checked = self.selected.contains(&choice.key);
                                if ui
                                    .checkbox(&mut checked, &choice.label)
                                    .on_hover_text(&choice.key)
                                    .changed()
                                {
                                    if checked {
                                        self.selected.push(choice.key.clone());
                                    } else {
                                        self.selected.retain(|key| key != &choice.key);
                                    }
                                }
                            }
                            if choices.is_empty() {
                                ui.weak(tr("장치 기본값"));
                            }
                            caps.speakers = choices
                                .iter()
                                .filter(|c| self.selected.contains(&c.key))
                                .filter_map(|c| c.speakers)
                                .min()
                                .or(Some(caps.default.layout.channels()));
                            ui.separator();
                            ui.add_enabled_ui(format_enabled, |ui| caps.fields(ui, s));
                            if !format_enabled {
                                ui.weak(tr("연주를 멈춘 뒤 변경할 수 있습니다."));
                            }
                        });
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(tr("장치 기본값")).clicked() {
                            if format_enabled {
                                *s = caps.default;
                            }
                            self.default_route = true;
                            self.initial = choices
                                .iter()
                                .find(|c| c.current)
                                .map(|c| vec![c.key.clone()])
                                .unwrap_or_default();
                            self.selected.clone_from(&self.initial);
                        }
                        let follow = self.default_route && self.selected == self.initial;
                        let valid = follow || !self.selected.is_empty();
                        if ui
                            .add_enabled(
                                valid && caps.config(*s).is_some(),
                                egui::Button::new(tr("적용")),
                            )
                            .clicked()
                        {
                            apply = Some(Request {
                                settings: *s,
                                devices: if follow {
                                    vec![]
                                } else {
                                    self.selected.clone()
                                },
                            });
                        }
                        close = ui.button(tr("취소")).clicked();
                    });
                    return;
                }
            }
            close = ui.button(tr("닫기")).clicked();
        });
        if close || dismissed || apply.is_some() {
            *self = Self::default();
        } else if refresh {
            self.default_route = self.default_route && self.selected == self.initial;
            self.refresh();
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
    ui.label(crate::i18n::tr(name));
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
    fn device_preferences_are_independent_from_the_song() {
        let dir = tempfile::tempdir().unwrap();
        let r = Request {
            settings: Settings {
                layout: Layout::Stereo,
                rate: 48000,
                format: F32,
            },
            devices: vec!["pulse:모니터".into(), "cpal:1:USB \"Headphones\"".into()],
        };
        r.save(dir.path()).unwrap();
        let mut loaded = Request::read(dir.path()).unwrap();
        assert_eq!(loaded, r);
        loaded.retain_available(&[routes::Choice {
            key: r.devices[1].clone(),
            label: "USB".into(),
            current: false,
            speakers: Some(2),
        }]);
        assert_eq!(loaded.devices, &r.devices[1..]);
        assert_eq!(Request::read(dir.path()), Some(r));
    }
    #[test]
    fn multilingual_device_picker() {
        let ctx = egui::Context::default();
        ctx.set_fonts(crate::fonts::definitions());
        let settings = Settings {
            layout: Layout::Stereo,
            rate: 48000,
            format: F32,
        };
        let mut dialog = Dialog {
            result: Some(Ok(Catalog {
                caps: Capabilities {
                    default: settings,
                    speakers: Some(2),
                    ranges: vec![],
                },
                choices: (0..5)
                    .map(|i| routes::Choice {
                        key: format!("cpal:{i}"),
                        label: format!("USB Headphones {i} (High Definition Audio Controller)"),
                        speakers: Some(2),
                        current: i == 0,
                    })
                    .collect(),
            })),
            ..Default::default()
        };
        crate::i18n::check_layouts(&ctx, &[(480., 280.), (760., 510.)], |ui| {
            dialog.show(ui.ctx(), true);
        });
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
