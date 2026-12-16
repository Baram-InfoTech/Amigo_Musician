use super::{Stroke, device_id, key_name};
use evdev::{Device, EventType, KeyCode};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Reader(BTreeMap<String, Device>);

impl Reader {
    pub fn scan(&mut self) -> Vec<String> {
        // 같은 장치의 기존 파일을 유지해 검색 도중 들어온 키를 잃지 않는다.
        let mut previous = std::mem::take(&mut self.0);
        // 매크로 패드도 지원하도록 매핑 가능한 키가 있는 장치를 연주 대상으로 취급한다. 독점 획득은 하지 않는다.
        for (path, dev) in evdev::enumerate() {
            if !dev.supported_keys().is_some_and(|keys| {
                (2..=194).any(|code| key_name(code).is_some() && keys.contains(KeyCode(code)))
            }) {
                continue;
            }
            if dev.set_nonblocking(true).is_err() {
                continue;
            }
            let port = dev
                .physical_path()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| path.to_str().unwrap_or(""));
            let label = dev.name().unwrap_or("Keyboard");
            let unique = dev.unique_name().filter(|s| !s.is_empty());
            // 고유 ID가 있으면 다른 포트에서도 유지하고, 동일 모델의 다른 ID와 합치지 않는다.
            let mut name = match unique {
                Some(serial) => device_id(label, serial).replacen(super::PREFIX, "키보드 ID · ", 1),
                None => device_id(label, port),
            };
            if self.0.contains_key(&name) {
                name = device_id(label, port);
            }
            let dev = previous.remove(&name).unwrap_or(dev);
            self.0.insert(name, dev);
        }
        self.0.keys().cloned().collect()
    }
    pub fn pause(&mut self) {
        self.0.clear();
    }
    pub fn poll(&mut self, out: &mut Vec<Stroke>) -> Vec<String> {
        let mut lost = Vec::new();
        for (name, dev) in &mut self.0 {
            match dev.fetch_events() {
                Ok(events) => {
                    for e in events {
                        if e.event_type() == EventType::KEY
                            && matches!(e.value(), 0 | 1)
                            && let Some(key) = key_name(e.code())
                        {
                            out.push((name.clone(), key, e.value() == 1));
                        }
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(_) => lost.push(name.clone()),
            }
        }
        for name in &lost {
            self.0.remove(name);
        }
        lost
    }
}
