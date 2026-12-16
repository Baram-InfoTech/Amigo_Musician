//! AMM에는 논리 장치와 연주 배정만 저장한다. USB 경로와 앱 명령은 PC 설정에 둔다.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum DeviceKind {
    #[default]
    Keyboard,
    Midi,
    Gamepad,
    Phone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Device {
    pub kind: DeviceKind,
    pub number: u64,
}
impl Default for Device {
    fn default() -> Self {
        Self {
            kind: DeviceKind::Keyboard,
            number: 1,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    #[default]
    Selected,
    Track(usize),
    Patch(usize),
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Layout {
    #[default]
    Piano,
    Drums,
    Chromatic,
    Custom,
    Shortcuts,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    pub name: String,
    pub device: Device,
    pub keys: Vec<String>,
    pub range: [u8; 2],
    /// MIDI 포트 안의 채널(1~16). 생략하면 모든 채널에서 받는다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub midi_channel: Option<u8>,
    pub layout: Layout,
    /// 인스트루먼트의 피아노·드럼 배치를 직접 고정한 경우에만 저장한다.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub layout_locked: bool,
    pub base: u8,
    pub transpose: i8,
    pub strength: f32,
    pub notes: BTreeMap<String, u8>,
    pub targets: Vec<Target>,
}
impl Zone {
    pub fn follows_surface(&self) -> bool {
        self.device.kind == DeviceKind::Phone
            && !self.layout_locked
            && matches!(self.layout, Layout::Piano | Layout::Drums)
    }
    pub fn accepts_channel(&self, channel: u8) -> bool {
        self.midi_channel.is_none_or(|c| c == channel)
    }
    pub fn valid(&self, tracks: usize, patches: usize) -> bool {
        self.device.number > 0
            && self
                .midi_channel
                .is_none_or(|c| self.device.kind == DeviceKind::Midi && (1..=16).contains(&c))
            && (!matches!(self.device.kind, DeviceKind::Keyboard | DeviceKind::Gamepad)
                || !self.keys.is_empty())
            && self.range[0] <= self.range[1]
            && self.range[1] < 128
            && self.base < 128
            && self.notes.values().all(|&n| n < 128)
            && (0.0..=1.).contains(&self.strength)
            && !self.targets.is_empty()
            && self.targets.iter().all(|t| match *t {
                Target::Selected => true,
                Target::Track(i) => i < tracks,
                Target::Patch(i) => i < patches,
            })
    }
}
