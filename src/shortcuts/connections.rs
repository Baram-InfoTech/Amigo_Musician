//! 실제 장치와 프로젝트의 논리 번호 사이의 연결 수명 및 장치별 페달 소유권.
use super::{
    zones::{kind, physical},
    *,
};
use crate::project::{MixParameter, input_zones::DeviceKind};
use std::time::Instant;

impl Config {
    // 장치 번호는 재사용되므로 확인창을 연 뒤 다른 기기가 그 자리를 채웠는지 확인한다.
    fn without_phone(&self, device: Device, id: &str) -> Option<Self> {
        if device.kind != DeviceKind::Phone {
            return None;
        }
        let owner = self
            .slots
            .iter()
            .find(|(key, n)| kind(key) == DeviceKind::Phone && **n == device.number);
        if owner.map_or("", |(key, _)| key.as_str()) != id {
            return None;
        }
        let mut next = self.clone();
        if !id.is_empty() {
            next.slots.remove(id);
            next.aliases.remove(id);
            next.latency_ms.remove(id);
            next.devices.remove(id);
            next.commands.remove_device(id);
        }
        Some(next)
    }

    // 일련번호가 없는 키보드는 포트가 바뀌었을 때 같은 모델이 한 대인 경우에만 이어 받는다.
    pub(crate) fn match_keyboard(&mut self, id: &str, online: &BTreeMap<String, Device>) {
        if self.slots.contains_key(id) || !id.starts_with(PREFIX) {
            return;
        }
        let Some((model, _)) = id.rsplit_once(" · ") else {
            return;
        };
        let mut matches = self
            .slots
            .keys()
            .filter(|name| name.rsplit_once(" · ").is_some_and(|(m, _)| m == model));
        let Some(old) = matches.next().cloned() else {
            return;
        };
        if matches.next().is_some() || online.contains_key(&old) {
            return;
        }
        fn rekey<T>(map: &mut BTreeMap<String, T>, old: &str, id: &str) {
            if let Some(value) = map.remove(old) {
                map.insert(id.to_owned(), value);
            }
        }
        rekey(&mut self.slots, &old, id);
        rekey(&mut self.devices, &old, id);
        self.commands.rekey(&old, id);
        rekey(&mut self.aliases, &old, id);
        rekey(&mut self.latency_ms, &old, id);
    }
}

impl Shortcuts {
    // 페달을 밟은 뒤 대표 채널을 바꿔도 처음 밟은 채널에서 해제한다.
    pub(crate) fn pedal_change(
        &mut self,
        name: &str,
        channel: u8,
        tracks: impl Iterator<Item = usize>,
        pressed: bool,
    ) -> Vec<usize> {
        if pressed {
            let held = self.pedals.entry((name.to_owned(), channel)).or_default();
            return tracks.filter(|&t| held.insert(t)).collect();
        }
        self.pedals
            .remove(&(name.to_owned(), channel))
            .unwrap_or_default()
            .into_iter()
            .filter(|track| !self.pedals.values().any(|held| held.contains(track)))
            .collect()
    }
    pub(crate) fn remove_pedal_track(&mut self, removed: usize) {
        for tracks in self.pedals.values_mut() {
            *tracks = tracks
                .drain()
                .filter(|&t| t != removed)
                .map(|t| if t > removed { t - 1 } else { t })
                .collect();
        }
    }
}

impl Studio {
    pub(crate) fn input_source(&self, name: &str) -> Option<Device> {
        if name == GENERIC {
            Some(Device::default())
        } else {
            self.routes.get(name).copied()
        }
    }
    pub(crate) fn input_latency(&self, name: &str) -> u16 {
        self.shortcuts
            .config
            .latency_ms
            .get(physical(name))
            .copied()
            .unwrap_or(0)
            .min(500)
    }
    pub(super) fn disconnect_phone(&mut self, device: Device, id: &str) {
        if !id.is_empty() {
            if let Some(server) = &self.server {
                server.pairing.disconnect(id);
            }
            // 소켓이 다음 PING을 기다려도 눌린 음과 페달, 녹음은 이 기기만 즉시 정리한다.
            if let Some((session, _)) = self
                .routes
                .iter()
                .find(|(name, d)| **d == device && physical(name) == id)
            {
                self.live(Event::Gone(session.clone()));
            }
        }
        self.shortcuts.lost.remove(&device);
        if self
            .shortcuts
            .recent
            .as_ref()
            .is_some_and(|(d, ..)| *d == device)
        {
            self.shortcuts.recent = None;
        }
    }

    pub(super) fn forget_phone(&mut self, device: Device, id: &str) {
        let Some(config) = self.shortcuts.config.without_phone(device, id) else {
            self.status = Status::Error("장치 배정이 변경되었습니다. 다시 선택하세요.".into());
            return;
        };
        // 저장 실패 시 기존 연결과 곡 배정을 모두 유지한다.
        if !id.is_empty()
            && let Err(err) = config.save()
        {
            self.status = Status::Error(format!("인스트루먼트 설정 제거 실패 · {err}"));
            return;
        }
        self.disconnect_phone(device, id);
        self.shortcuts.config = config;
        let zones = &mut self.p.song_info.input_zones;
        let count = zones.len();
        zones.retain(|zone| zone.device != device);
        if zones.len() != count {
            self.history.mark("인스트루먼트 배정 제거", None);
            self.dirty = true;
        }
        self.status = "인스트루먼트 설정을 제거했습니다.".into();
    }

    pub(crate) fn close_connections(&mut self) {
        self.server = None;
        let sessions: Vec<_> = self
            .routes
            .keys()
            .filter(|s| kind(s) == DeviceKind::Phone)
            .cloned()
            .collect();
        for name in sessions {
            self.live(Event::Gone(name));
        }
    }
    pub(crate) fn disconnect_device(&mut self, name: &str) {
        self.shortcuts.phone_surfaces.remove(name);
        self.shortcuts.midi.disconnect(name);
        self.shortcuts.commands.disconnect(physical(name));
        self.shortcuts.pressed.retain(|(device, _)| device != name);
        let Some(d) = self.input_source(name) else {
            return;
        };
        self.tr.performance.release_source(d, &self.audio.tx);
        let delay = self.input_latency(name);
        // 같은 포트의 서로 다른 서스테인 페달도 독립된 입력이다.
        let channels: Vec<_> = self
            .shortcuts
            .pedals
            .keys()
            .filter(|(port, _)| port == name)
            .map(|(_, c)| *c)
            .collect();
        for ch in channels {
            for track in self
                .shortcuts
                .pedal_change(name, ch, std::iter::empty(), false)
            {
                self.tr.controller_with_latency(
                    track,
                    MixParameter::Pedal,
                    0.,
                    delay,
                    &self.audio.tx,
                );
            }
        }
        self.routes.remove(name);
        self.shortcuts.phone_input.remove(&d);
        if name != GENERIC {
            self.shortcuts.lost.insert(d, Instant::now());
        }
    }

    pub(crate) fn missing_devices(&self) -> BTreeMap<Device, String> {
        let mut missing = BTreeMap::new();
        let online = self.input_devices();
        for (id, &number) in &self.shortcuts.config.slots {
            let d = Device {
                kind: kind(id),
                number,
            };
            if d.kind == DeviceKind::Keyboard && !self.shortcuts.config.separate {
                continue;
            }
            if !online.contains_key(&d) {
                missing.insert(d, id.clone());
            }
        }
        for z in &self.p.song_info.input_zones {
            if !online.contains_key(&z.device) {
                missing.entry(z.device).or_default();
            }
        }
        missing
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn forget_only_the_confirmed_phone_and_reuse_its_number() {
        let mut config = Config::default();
        let phone = Device {
            kind: DeviceKind::Phone,
            number: 1,
        };
        for (key, n) in [("AI-a", 1), ("AI-b", 2), ("MIDI 1", 1)] {
            config.slots.insert(key.into(), n);
            config.aliases.insert(key.into(), "장치".into());
            config.latency_ms.insert(key.into(), 15);
            config.devices.insert(key.into(), Profile::default());
        }
        assert!(config.without_phone(phone, "").is_none());
        assert!(config.without_phone(phone, "AI-b").is_none());
        let next = config.without_phone(phone, "AI-a").unwrap();
        for key in ["AI-a", "AI-b", "MIDI 1"] {
            assert_eq!(next.slots.contains_key(key), key != "AI-a");
            assert_eq!(next.aliases.contains_key(key), key != "AI-a");
            assert_eq!(next.devices.contains_key(key), key != "AI-a");
            assert_eq!(next.latency_ms.contains_key(key), key != "AI-a");
        }
        assert!(next.without_phone(phone, "").is_some());
        assert_eq!(next.slots["AI-b"], 2);
    }

    #[test]
    fn pedal_release_respects_another_source_and_old_destination() {
        for (port, channel) in [("A", 10), ("B", 1)] {
            let mut s = Shortcuts::default();
            s.pedal_change("A", 1, [0, 3].into_iter(), true);
            s.pedal_change(port, channel, [3].into_iter(), true);
            assert_eq!(s.pedal_change("A", 1, [2].into_iter(), false), [0]);
            s.remove_pedal_track(1);
            assert_eq!(
                s.pedal_change(port, channel, std::iter::empty(), false),
                [2]
            );
        }
    }
    #[test]
    fn path_change_preserves_settings_without_stealing_an_active_keyboard() {
        let mut config = Config::default();
        let a = device_id("Keys", "path1");
        let b = device_id("Keys", "path2");
        config.slots.insert(a.clone(), 2);
        config.latency_ms.insert(a.clone(), 35);
        config.aliases.insert(a.clone(), "왼손".into());
        config.match_keyboard(&b, &BTreeMap::from([(a.clone(), Device::default())]));
        assert!(!config.slots.contains_key(&b));
        config.match_keyboard(&b, &BTreeMap::new());
        assert_eq!(config.slots[&b], 2);
        assert_eq!(config.latency_ms[&b], 35);
        assert_eq!(config.aliases[&b], "왼손");
    }
}
