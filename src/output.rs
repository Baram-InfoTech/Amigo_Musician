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

fn app_streams() -> Result<Vec<Stream>> {
    let streams: Vec<Stream> =
        serde_json::from_slice(&pactl(&["-f", "json", "list", "sink-inputs"])?)?;
    let clients: Vec<Client> = serde_json::from_slice(&pactl(&["-f", "json", "list", "clients"])?)?;
    Ok(streams
        .into_iter()
        .filter(|s| {
            belongs_to_app(&s.properties)
                || clients
                    .iter()
                    .any(|c| Some(c.index) == s.client && belongs_to_app(&c.properties))
        })
        .collect())
}

// 같은 프로세스의 다른 장치나 이전 출력 형식의 스트림을 옮기지 않도록
// 새 CPAL 스트림을 열기 전과 후의 차집합만 사용한다.
pub fn stream_ids() -> Result<Vec<u32>> {
    Ok(app_streams()?.iter().map(|s| s.index).collect())
}

pub fn route_new(before: &[u32], sink: &str) -> Result<()> {
    let sinks: Vec<Sink> = serde_json::from_slice(&pactl(&["-f", "json", "list", "sinks"])?)?;
    let target = sinks
        .iter()
        .find(|s| s.name == sink)
        .context("Output disconnected")?
        .index;
    let mut moved = false;
    for _ in 0..10 {
        let streams = app_streams()?;
        let mut new = streams.iter().filter(|s| !before.contains(&s.index));
        if let Some(stream) = new.next() {
            ensure!(new.next().is_none(), "Ambiguous audio stream");
            // 일부 서버는 이동 명령을 먼저 승인하고 실제 연결을 나중에 바꾼다.
            if stream.sink == target && moved {
                return Ok(());
            }
            if !moved {
                pactl(&["move-sink-input", &stream.index.to_string(), sink])?;
                moved = true;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    anyhow::bail!("PulseAudio route not confirmed")
}

impl Sink {
    pub fn channels(&self) -> Option<usize> {
        let n = self
            .channel_map
            .split(',')
            .filter(|s| !s.trim().is_empty())
            .count();
        (n > 0).then_some(n)
    }
}

pub struct OutputRoutes {
    pub sinks: Vec<Sink>,
    pub current: Option<u32>,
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
        let current = pactl(&["get-default-sink"])
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .and_then(|default| {
                sinks
                    .iter()
                    .find(|s| s.name == default.trim())
                    .map(|s| s.index)
            });
        Ok(Self { sinks, current })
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
