//! Route only this application's stream on PulseAudio or PipeWire-Pulse desktops.
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::Value;
use std::{collections::HashMap, process::Command};

type Properties = HashMap<String, Value>;

fn number(value: &Value) -> Option<u32> {
    value
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .or_else(|| value.as_str()?.parse().ok())
}

fn optional_index<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<u32>, D::Error> {
    Ok(number(&Value::deserialize(d)?))
}

#[derive(Deserialize)]
pub struct Sink {
    pub index: u32,
    pub name: String,
    description: Option<String>,
    #[serde(default)]
    channel_map: String,
    #[serde(default)]
    properties: Properties,
    active_port: Option<String>,
    #[serde(skip)]
    monitor: Option<String>,
}

impl Sink {
    pub fn label(&self) -> &str {
        self.monitor
            .as_deref()
            .or(self.description.as_deref())
            .filter(|s| !s.is_empty() && *s != "(null)")
            .unwrap_or(&self.name)
    }
}

#[derive(Deserialize)]
struct Card {
    properties: Properties,
    ports: HashMap<String, Port>,
}

#[derive(Deserialize)]
struct Port {
    properties: Properties,
}

#[derive(Deserialize)]
struct Client {
    index: u32,
    properties: HashMap<String, serde_json::Value>,
}

#[derive(Deserialize)]
struct Stream {
    index: u32,
    #[serde(default, deserialize_with = "optional_index")]
    client: Option<u32>,
    sink: u32,
    properties: HashMap<String, serde_json::Value>,
}

fn pactl(args: &[&str]) -> Result<Vec<u8>> {
    let output = Command::new("pactl")
        .env("LC_ALL", "C.UTF-8")
        .args(args)
        .output()
        .context("pactl 실행 실패 (pulseaudio-utils)")?;
    ensure!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(output.stdout)
}

fn belongs_to_app(properties: &Properties) -> bool {
    ["application.process.id", "pipewire.sec.pid"]
        .iter()
        .any(|key| properties.get(*key).and_then(number) == Some(std::process::id()))
}

fn app_stream() -> Result<Stream> {
    let streams: Vec<Stream> =
        serde_json::from_slice(&pactl(&["-f", "json", "list", "sink-inputs"])?)?;
    let clients: Vec<Client> = serde_json::from_slice(&pactl(&["-f", "json", "list", "clients"])?)?;
    streams
        .into_iter()
        .find(|s| {
            belongs_to_app(&s.properties)
                || clients
                    .iter()
                    .any(|c| Some(c.index) == s.client && belongs_to_app(&c.properties))
        })
        .context("이 앱의 스트림을 찾을 수 없습니다. 시스템 소리 설정에서 ALSA 출력을 확인하세요.")
}

// Pulse의 스트림 채널 수가 아닌 실제 연결된 싱크의 스피커 구성을 사용한다.
pub fn speaker_channels() -> Result<usize> {
    let current = app_stream()?.sink;
    let sinks: Vec<Sink> = serde_json::from_slice(&pactl(&["-f", "json", "list", "sinks"])?)?;
    sinks
        .iter()
        .find(|sink| sink.index == current)
        .map(|sink| {
            sink.channel_map
                .split(',')
                .filter(|s| !s.trim().is_empty())
                .count()
        })
        .filter(|count| *count > 0)
        .context("스피커 구성을 확인할 수 없습니다")
}

pub struct OutputRoutes {
    pub sinks: Vec<Sink>,
    pub current: u32,
}

impl OutputRoutes {
    pub fn read() -> Result<Self> {
        let mut sinks: Vec<Sink> =
            serde_json::from_slice(&pactl(&["-f", "json", "list", "sinks"])?)?;
        // Some backends publish monitor names only on the card's port.
        if let Some(cards) = pactl(&["-f", "json", "list", "cards"])
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Vec<Card>>(&bytes).ok())
        {
            for sink in &mut sinks {
                let Some(card_id) = sink.properties.get("alsa.card").and_then(number) else {
                    continue;
                };
                sink.monitor = cards
                    .iter()
                    .find(|card| card.properties.get("alsa.card").and_then(number) == Some(card_id))
                    .and_then(|card| card.ports.get(sink.active_port.as_deref()?))
                    .and_then(|port| port.properties.get("device.product.name")?.as_str())
                    .filter(|s| !s.is_empty() && *s != "(null)")
                    .map(str::to_owned);
            }
        }
        Ok(Self {
            sinks,
            current: app_stream()?.sink,
        })
    }

    pub fn select(name: &str) -> Result<Self> {
        let stream = app_stream()?;
        pactl(&["move-sink-input", &stream.index.to_string(), name])?;
        Self::read()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pulse_stream_client_ids_accept_numbers_strings_and_missing_ids() {
        for (id, expected) in [
            (Value::from("1697"), Some(1697)),
            (Value::from(1697), Some(1697)),
            (Value::from("n/a"), None),
            (Value::Null, None),
        ] {
            let stream: Stream = serde_json::from_value(serde_json::json!({
                "index": 1698, "sink": 5460, "client": id, "properties": {}
            }))
            .unwrap();
            assert_eq!(stream.client, expected);
        }
    }
}
