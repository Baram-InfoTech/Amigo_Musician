//! 같은 입력의 화면 표시, 미리 듣기, 녹음이 공통으로 사용하는 배정 규칙.
use super::*;
use crate::input::{LOWER_ROW, UPPER_ROW};
use crate::instrument_surface::Surface;
use crate::project::{MixParameter, Project, input_zones::*};
use std::time::Instant;

pub(super) const PAD: &[&str] = &[
    "South",
    "East",
    "West",
    "North",
    "LeftTrigger",
    "RightTrigger",
    "LeftTrigger2",
    "RightTrigger2",
    "LeftThumb",
    "RightThumb",
    "DPadUp",
    "DPadDown",
    "DPadLeft",
    "DPadRight",
    "Start",
    "Select",
    "Mode",
    "C",
    "Z",
];
pub(super) const AXES: &[&str] = &[
    "LeftStickX",
    "LeftStickY",
    "RightStickX",
    "RightStickY",
    "LeftZ",
    "RightZ",
    "DPadX",
    "DPadY",
];

pub(super) fn kind(name: &str) -> DeviceKind {
    if name.starts_with("Phone ") || name.starts_with("AI-") {
        DeviceKind::Phone
    } else if name.starts_with("Gamepad ") {
        DeviceKind::Gamepad
    } else if name.starts_with("MIDI ") {
        DeviceKind::Midi
    } else {
        DeviceKind::Keyboard
    }
}
pub(super) fn label(d: Device) -> String {
    let name = match d.kind {
        DeviceKind::Keyboard => "키보드",
        DeviceKind::Gamepad => "게임패드",
        DeviceKind::Midi => "MIDI",
        DeviceKind::Phone => "인스트루먼트",
    };
    format!("{} {}", crate::i18n::tr(name), d.number)
}
pub(super) fn physical(name: &str) -> &str {
    // 연결마다 달라지는 세션 번호와 장치에 저장한 임의 식별자를 분리한다.
    if name.starts_with("Phone ")
        && let Some((_, key)) = name.split_once(" · ")
    {
        key
    } else {
        name
    }
}
pub(super) fn named_keys(k: DeviceKind) -> bool {
    matches!(k, DeviceKind::Gamepad | DeviceKind::Keyboard)
}
pub(super) fn default_zone(device: Device, lower: bool) -> Zone {
    let (name, keys, base) = match device.kind {
        DeviceKind::Keyboard if lower => ("Z줄", &LOWER_ROW[..], 48),
        DeviceKind::Keyboard => ("Q줄", &UPPER_ROW[..], 60),
        DeviceKind::Gamepad => ("버튼", PAD, 36),
        _ => ("전체", &[][..], 0),
    };
    Zone {
        name: name.into(),
        device,
        keys: keys.iter().map(|k| k.to_string()).collect(),
        range: [0, 127],
        midi_channel: None,
        base,
        layout_locked: false,
        layout: if device.kind == DeviceKind::Gamepad {
            Layout::Drums
        } else {
            Layout::Piano
        },
        strength: 1.,
        transpose: 0,
        notes: Default::default(),
        targets: vec![Target::Selected],
    }
}
pub(super) fn target(
    p: &Project,
    t: Target,
    selected: usize,
    patch: Option<usize>,
) -> Option<(usize, usize)> {
    match t {
        Target::Selected => Some((selected, patch.unwrap_or(p.tracks[selected].patch))),
        Target::Track(i) => Some((i, p.tracks.get(i)?.patch)),
        Target::Patch(i) => p
            .tracks
            .iter()
            .position(|t| t.patch == i)
            .or(patch.map(|_| selected))
            .map(|track| (track, i)),
    }
}
pub(super) fn make_channels(p: &mut Project, zones: &mut [Zone]) {
    for t in zones.iter_mut().flat_map(|z| &mut z.targets) {
        if let Target::Patch(i) = *t {
            let track = p
                .tracks
                .iter()
                .position(|t| t.patch == i)
                .unwrap_or_else(|| p.track(&p.patches[i].name.clone(), i));
            *t = Target::Track(track);
        }
    }
}
fn key_rank(key: &str) -> usize {
    // 패드는 흰 건반에 먼저 배치한다. Z X C V만으로 기본 드럼 네 음을 모두 친다.
    [
        "Z", "X", "C", "V", "B", "N", "M", "Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P",
    ]
    .iter()
    .position(|&s| s == key)
    .unwrap_or(99)
}
pub(super) fn zone_note(
    z: &Zone,
    key: &str,
    pitch: Option<u8>,
    p: &Project,
    patch: usize,
    tech: u8,
    surface: Option<&Surface>,
) -> Option<u8> {
    let surface = surface.filter(|_| z.follows_surface());
    let layout = match surface {
        Some(Surface::Drums(_)) => Layout::Drums,
        // 건반·현·관악기는 터치면이 계산한 실제 음을 그대로 사용한다.
        Some(Surface::Keys | Surface::Strings | Surface::Wind) => Layout::Piano,
        _ => z.layout,
    };
    let index = if named_keys(z.device.kind) {
        z.keys.iter().position(|s| s == key)?
    } else {
        let n = pitch?;
        if !(z.range[0]..=z.range[1]).contains(&n) {
            return None;
        }
        usize::from(n - z.range[0])
    };
    let n = if let Some(&n) = z.notes.get(key) {
        n as i32
    } else {
        match layout {
            Layout::Shortcuts | Layout::Custom => return None,
            Layout::Drums => {
                let index = if z.device.kind == DeviceKind::Keyboard {
                    // 정렬한 벡터를 매 입력마다 만들지 않고 앞선 키 수만 센다.
                    let rank = (key_rank(key), index);
                    z.keys
                        .iter()
                        .enumerate()
                        .filter(|(i, k)| (key_rank(k), *i) < rank)
                        .count()
                } else {
                    index
                };
                let instrument = &p.patches[patch];
                let mut pads = crate::piano::playable_notes(instrument, instrument.technique(tech));
                // 폰의 터치면은 패드 순번이 아니라 실제 음 번호(예: 킥 36)를 보낸다.
                // 일치하는 음이 없을 때만 기존의 연속 번호 배정을 사용한다.
                if z.device.kind == DeviceKind::Phone
                    && let Some(key) = pitch
                    && pads.clone().any(|n| n == key)
                {
                    i32::from(key)
                } else {
                    // 직접 만든 패드의 음이 없으면 입력 음역 안의 패드 순번으로 연결한다.
                    let index = if let Some(Surface::Drums(keys)) = surface {
                        keys.binary_search(&pitch?).ok()?
                            - keys.partition_point(|&k| k < z.range[0])
                    } else {
                        index
                    };
                    i32::from(pads.nth(index)?)
                }
            }
            Layout::Piano if !named_keys(z.device.kind) => i32::from(pitch?),
            Layout::Piano if z.device.kind == DeviceKind::Keyboard => {
                let offset = |k: &str| {
                    LOWER_ROW
                        .iter()
                        .chain(UPPER_ROW.iter())
                        .position(|&s| s == k)
                };
                let low = z.keys.iter().filter_map(|k| offset(k)).min();
                let steps = match (offset(key), low) {
                    (Some(n), Some(first)) => n - first,
                    _ => index,
                };
                i32::from(z.base) + i32::try_from(steps).ok()?
            }
            _ => i32::from(z.base) + i32::try_from(index).ok()?,
        }
    };
    let out = n + i32::from(z.transpose);
    (0..128).contains(&out).then_some(out as u8)
}

pub(super) type Hit = (usize, usize, u8, f32);
pub(super) struct Routing<'a> {
    pub project: &'a Project,
    pub selected: usize,
    pub audition: Option<usize>,
    pub surface: Option<&'a Surface>,
}
impl Routing<'_> {
    pub fn notes(
        &self,
        d: Device,
        channel: u8,
        key: &str,
        pitch: Option<u8>,
        strength: f32,
        technique: impl Fn(usize) -> u8,
    ) -> Option<Vec<Hit>> {
        let mut result = vec![];
        let mut assigned = false;
        for z in self
            .project
            .song_info
            .input_zones
            .iter()
            .filter(|z| z.device == d)
        {
            assigned = true;
            if z.layout == Layout::Shortcuts || !z.accepts_channel(channel) {
                continue;
            }
            for &t in &z.targets {
                let Some((track, patch)) = target(self.project, t, self.selected, self.audition)
                else {
                    continue;
                };
                if let Some(note) = zone_note(
                    z,
                    key,
                    pitch,
                    self.project,
                    patch,
                    technique(track),
                    self.surface,
                ) && !result
                    .iter()
                    .any(|&(i, j, n, _)| (i, j, n) == (track, patch, note))
                {
                    result.push((track, patch, note, strength * z.strength));
                }
            }
        }
        assigned.then_some(result)
    }
}

fn choose_slot(
    slots: &BTreeMap<String, u64>,
    name: &str,
    available: impl Fn(u64) -> bool,
) -> Option<u64> {
    let k = kind(name);
    slots
        .get(physical(name))
        .copied()
        .filter(|&n| n > 0 && available(n))
        .or_else(|| {
            let reserved: HashSet<_> = slots
                .iter()
                .filter(|(id, _)| kind(id) == k)
                .map(|(_, &number)| number)
                .collect();
            (1..=u64::MAX).find(|n| !reserved.contains(n) && available(*n))
        })
}

impl Studio {
    pub(crate) fn drum_surface(&self, name: &str) -> bool {
        matches!(
            self.shortcuts.phone_surfaces.get(name),
            Some(Surface::Drums(_))
        )
    }
    pub(crate) fn connect_device(&mut self, name: String) {
        if self.routes.contains_key(&name) {
            return;
        }
        let k = kind(&name);
        // 해제·재접속 직전에 대기열에 들어간 이전 세션이 배정을 되살리지 않게 한다.
        if k == DeviceKind::Phone
            && !self
                .server
                .as_ref()
                .is_some_and(|s| s.pairing.can_resume(physical(&name), Some(&name)))
        {
            return;
        }
        // 같은 앱이 재접속하면 이전 소켓이 완전히 닫히기 전에 새 연결이 올 수 있다.
        if k == DeviceKind::Phone
            && let Some(old) = self
                .routes
                .keys()
                .find(|s| physical(s) == physical(&name))
                .cloned()
        {
            self.live(Event::Gone(old));
        }
        let config = &mut self.shortcuts.config;
        let id = physical(&name);
        let new_device = !config.slots.contains_key(id);
        config.match_keyboard(id, &self.routes);
        let available = |number| {
            !self
                .routes
                .values()
                .any(|d| *d == Device { kind: k, number })
        };
        // 재연결을 기다리는 장치의 번호를 새로 접속한 다른 장치가 가져가지 않게 한다.
        let Some(slot) = choose_slot(&config.slots, &name, available) else {
            return;
        };
        let d = Device {
            kind: k,
            number: slot,
        };
        if config.slots.insert(id.to_owned(), slot) != Some(slot) || new_device {
            if let Err(e) = config.save() {
                self.status = Status::Error(e.to_string());
            }
            if let Some(editor) = &mut self.shortcuts.editor {
                editor.sync_devices(config);
            }
        }
        self.shortcuts.lost.remove(&d);
        self.routes.insert(name, d);
        if self.tr.record {
            self.tr
                .armed
                .extend(self.destinations(d).into_iter().map(|(t, ..)| t));
        }
    }
    pub(crate) fn input_devices(&self) -> BTreeMap<Device, String> {
        let mut result: BTreeMap<_, _> = self.routes.iter().map(|(s, d)| (*d, s.clone())).collect();
        if !self.shortcuts.separate() {
            result.insert(Device::default(), GENERIC.into());
        }
        result
    }
    pub(crate) fn device_title(&self, d: Device, name: &str) -> String {
        match self
            .shortcuts
            .config
            .aliases
            .get(physical(name))
            .filter(|s| !s.trim().is_empty())
        {
            Some(alias) => format!("{} · {alias}", label(d)),
            None => label(d),
        }
    }
    pub(crate) fn update_surface(&mut self, name: String, surface: Surface) {
        // 닫힌 이전 소켓이 새 연결의 배치를 덮어쓰지 않도록 세션 이름까지 확인한다.
        let Some(&d) = self.routes.get(&name) else {
            return;
        };
        if d.kind != DeviceKind::Phone {
            return;
        }
        self.shortcuts.phone_input.remove(&d);
        if surface == Surface::Gallery {
            self.shortcuts.phone_surfaces.remove(&name);
        } else {
            self.shortcuts.phone_surfaces.insert(name, surface);
        }
    }
    fn routing(&self) -> Routing<'_> {
        Routing {
            project: &self.p,
            selected: self.track,
            audition: (self.mode == 0).then_some(self.patch),
            surface: None,
        }
    }
    pub(crate) fn all_zones(&self) -> bool {
        self.mode != 0 || !self.shortcuts.single
    }
    fn device_hits(
        &self,
        name: &str,
        channel: u8,
        key: &str,
        pitch: Option<u8>,
        velocity: f32,
    ) -> Option<Vec<Hit>> {
        if !self.all_zones() {
            return None;
        }
        let d = self.routes.get(name).copied().unwrap_or_default();
        let mut routing = self.routing();
        routing.surface = self.shortcuts.phone_surfaces.get(name);
        routing.notes(d, channel, key, pitch, velocity, |t| {
            self.tr.performance.technique(t)
        })
    }
    pub(crate) fn destinations(&self, d: Device) -> Vec<(usize, usize, String, Option<usize>)> {
        self.channel_destinations(d, None)
    }
    fn channel_destinations(
        &self,
        d: Device,
        channel: Option<u8>,
    ) -> Vec<(usize, usize, String, Option<usize>)> {
        let mut routes = vec![];
        let r = self.routing();
        let mut assigned = false;
        for (index, z) in self
            .p
            .song_info
            .input_zones
            .iter()
            .enumerate()
            .filter(|(_, z)| z.device == d)
        {
            assigned = true;
            if z.layout == Layout::Shortcuts || channel.is_some_and(|ch| !z.accepts_channel(ch)) {
                continue;
            }
            for &t in &z.targets {
                if let Some((i, j)) = target(&self.p, t, self.track, r.audition) {
                    let name = if t == Target::Selected {
                        format!("{} · {}", z.name, crate::i18n::tr("대표"))
                    } else {
                        z.name.clone()
                    };
                    let name = match z.midi_channel {
                        Some(ch) => format!("CH {ch:02} · {name}"),
                        None => name,
                    };
                    routes.push((i, j, name, Some(index)));
                }
            }
        }
        if !assigned {
            routes.push((
                self.track,
                self.current_patch(),
                crate::i18n::tr("대표").into(),
                None,
            ));
        }
        routes
    }
    pub(crate) fn input_tracks(&self) -> HashSet<usize> {
        let mut tracks = HashSet::from([self.track]);
        for &d in self.input_devices().keys() {
            tracks.extend(self.destinations(d).into_iter().map(|(i, ..)| i));
        }
        tracks
    }
    pub(crate) fn input_labels(&self) -> BTreeMap<usize, Vec<String>> {
        let mut labels = BTreeMap::<usize, Vec<String>>::new();
        if self.mode == 0 {
            return labels;
        }
        for (d, name) in self.input_devices() {
            let mut grouped = BTreeMap::<usize, Vec<String>>::new();
            for (t, _, zone, _) in self.destinations(d) {
                grouped.entry(t).or_default().push(zone);
            }
            for (t, names) in grouped {
                labels.entry(t).or_default().push(format!(
                    "{} · {}",
                    self.device_title(d, &name),
                    names.join(" + ")
                ));
            }
        }
        labels
    }
    pub(crate) fn route_control(&mut self, name: &str, channel: u8, param: MixParameter, v: f32) {
        let mut targets = Vec::new();
        if let MixParameter::KeyPressure(k) = param {
            if let Some(hits) = self.device_hits(name, channel, &k.to_string(), Some(k), 1.) {
                targets.extend(
                    hits.into_iter()
                        .map(|(i, _, note, _)| (i, MixParameter::KeyPressure(note))),
                );
            } else if let Binding::Note(n) = self.shortcuts.midi_binding(name, k) {
                targets.push((self.track, MixParameter::KeyPressure(n)));
            }
        } else if self.all_zones()
            && let Some(&d) = self.routes.get(name)
        {
            for (t, ..) in self.channel_destinations(d, Some(channel)) {
                if !targets.contains(&(t, param)) {
                    targets.push((t, param));
                }
            }
        } else {
            targets.push((self.track, param));
        }
        if param == MixParameter::Pedal {
            let tracks = targets.iter().map(|&(t, _)| t);
            targets = self
                .shortcuts
                .pedal_change(name, channel, tracks, v >= 0.5)
                .into_iter()
                .map(|t| (t, param))
                .collect();
        }
        let latency = self.input_latency(name);
        for (t, parameter) in targets {
            self.tr
                .controller_with_latency(t, parameter, v * 100., latency, &self.audio.tx);
        }
    }
    pub(super) fn stroke(
        &mut self,
        name: String,
        id: u32,
        key: String,
        pitch: Option<u8>,
        velocity: f32,
        commands: bool,
    ) {
        let d = self.routes.get(&name).copied().unwrap_or_default();
        let channel = midi::note_channel(&name, id);
        self.shortcuts.recent = Some((d, key.clone(), channel, Instant::now()));
        if self.shortcuts.identify {
            self.shortcuts.identify = false;
            self.status = Status::Message(format!("{} · {} · {key}", label(d), display(&name)));
            return;
        }
        if self.shortcuts.open || self.shortcuts.editor.is_some() {
            return;
        }
        let profile = self.shortcuts.config.devices.get(&name);
        let binding = profile
            .and_then(|p| p.bindings.get(&key))
            .copied()
            .unwrap_or_default();
        if !matches!(binding, Binding::Default | Binding::Note(_)) {
            if commands {
                self.shortcut_action(binding);
            }
            return;
        }
        if let Some(notes) = self.device_hits(&name, channel, &key, pitch, velocity) {
            if d.kind == DeviceKind::Phone
                && let Some(k) = pitch
            {
                self.shortcuts.phone_input.insert(
                    d,
                    (k, notes.first().map(|&(track, _, note, _)| (track, note))),
                );
            }
            self.play_input(name, id, notes);
            return;
        }
        let n = match d.kind {
            DeviceKind::Keyboard => profile.unwrap_or(&Profile::default()).resolve(
                &key,
                &self.map,
                self.keyboard_octave(),
            ),
            DeviceKind::Gamepad if binding == Binding::Default => self
                .map
                .buttons
                .get(&key)
                .copied()
                .map_or(Binding::Disabled, Binding::Note),
            DeviceKind::Gamepad => binding,
            _ => pitch.map_or(Binding::Disabled, |k| self.shortcuts.midi_binding(&name, k)),
        };
        if let Binding::Note(n @ 0..=127) = n {
            if d.kind == DeviceKind::Phone
                && let Some(k) = pitch
            {
                self.shortcuts
                    .phone_input
                    .insert(d, (k, Some((self.track, n))));
            }
            self.live(Event::Down(name, id, n, velocity));
        }
    }

    pub(crate) fn piano_shortcuts(
        &self,
        track: usize,
        patch: usize,
    ) -> (BTreeMap<u8, Vec<String>>, Option<u8>) {
        let mut labels = BTreeMap::<u8, Vec<String>>::new();
        let mut anchor = None;
        for (d, name) in self.input_devices() {
            if d.kind != DeviceKind::Keyboard {
                continue;
            }
            let default = Profile::default();
            let profile = self.shortcuts.config.devices.get(&name).unwrap_or(&default);
            let mut keys: std::collections::BTreeSet<_> = self
                .map
                .keys
                .keys()
                .chain(profile.bindings.keys())
                .collect();
            for z in self
                .p
                .song_info
                .input_zones
                .iter()
                .filter(|z| z.device == d)
            {
                keys.extend(&z.keys);
            }
            let octave = self.keyboard_octave();
            for key in keys {
                if profile
                    .bindings
                    .get(key)
                    .is_some_and(|b| !matches!(b, Binding::Note(_) | Binding::Default))
                {
                    continue;
                }
                let mut show = |n| {
                    if anchor.is_none() || key == "Q" {
                        anchor = Some(n);
                    }
                    let k = key.strip_prefix("Num").unwrap_or(key);
                    let label = if self.shortcuts.devices.len() > 1 {
                        format!("{}·{k}", d.number)
                    } else {
                        k.to_owned()
                    };
                    labels.entry(n).or_default().push(label);
                };
                if let Some(notes) = self.device_hits(&name, 0, key, None, 1.) {
                    for (t, p, n, _) in notes {
                        if (t, p) == (track, patch) {
                            show(n);
                        }
                    }
                } else if (track, patch) == (self.track, self.current_patch())
                    && let Binding::Note(n) = profile.resolve(key, &self.map, octave)
                {
                    show(n);
                }
            }
        }
        (labels, anchor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{edit_history::History, transport::Transport};
    fn fixed(device: Device, lower: bool, i: usize) -> Zone {
        Zone {
            targets: vec![Target::Track(i)],
            ..default_zone(device, lower)
        }
    }
    #[test]
    fn phone_auto_switches_layout_without_changing_the_score() {
        let mut p = Project::studio();
        let phone = Device {
            kind: DeviceKind::Phone,
            number: 1,
        };
        let mut zone = fixed(phone, false, 3);
        zone.notes.insert("67".into(), 45);
        p.song_info.input_zones.push(zone.clone());
        let drums = Surface::Drums(vec![60, 62, 65, 67]);
        let routed = |surface| {
            let routing = Routing {
                project: &p,
                selected: 0,
                audition: None,
                surface,
            };
            let key = |n: u8| {
                routing
                    .notes(phone, 0, &n.to_string(), Some(n), 0.8, |_| 0)
                    .unwrap()[0]
            };
            [key(62), key(67)]
        };
        assert_eq!(routed(Some(&drums)), [(3, 3, 38, 0.8), (3, 3, 45, 0.8)]);
        for surface in [
            None,
            Some(&Surface::Keys),
            Some(&Surface::Strings),
            Some(&Surface::Wind),
        ] {
            assert_eq!(routed(surface), [(3, 3, 62, 0.8), (3, 3, 45, 0.8)]);
        }
        assert_eq!(p.song_info.input_zones, [zone.clone()]);
        zone.layout = Layout::Drums;
        assert_eq!(
            zone_note(&zone, "60", Some(60), &p, 3, 0, Some(&Surface::Keys)),
            Some(60)
        );
        zone.layout_locked = true;
        assert_eq!(
            zone_note(&zone, "60", Some(60), &p, 3, 0, Some(&Surface::Keys)),
            None
        );
        zone.layout = Layout::Piano;
        assert_eq!(
            zone_note(&zone, "62", Some(62), &p, 3, 0, Some(&drums)),
            Some(62)
        );
        zone.layout_locked = false;
        zone.range = [62, 67];
        zone.transpose = 1;
        assert_eq!(
            zone_note(&zone, "65", Some(65), &p, 3, 0, Some(&drums)),
            Some(39)
        );
        for kind in [Layout::Custom, Layout::Chromatic, Layout::Shortcuts] {
            zone.layout = kind;
            assert!(!zone.follows_surface());
        }
    }
    #[test]
    fn phone_drums_play_and_record_the_four_studio_kit_sounds() {
        let mut p = Project::studio();
        let phone = Device {
            kind: DeviceKind::Phone,
            number: 1,
        };
        let mut zone = fixed(phone, false, 3);
        zone.layout = Layout::Drums;
        let drums = Surface::Drums(vec![36, 38, 42, 45]);
        p.song_info.input_zones = vec![zone];
        let mut tr = Transport::default();
        let (tx, rx) = std::sync::mpsc::channel();
        tr.start(&p, true, HashSet::from([0, 3]), &tx);
        // 선택 채널은 피아노인 채로 폰의 네 패드를 악기 모드와 연주 모드에서 친다.
        for (i, key) in [36u8, 38, 42, 45].into_iter().enumerate() {
            let id = i as u64 + 1;
            for audition in [Some(0), None] {
                let routing = Routing {
                    project: &p,
                    selected: 0,
                    audition,
                    surface: Some(&drums),
                };
                let hits = routing
                    .notes(phone, 0, &key.to_string(), Some(key), 0.8, |_| 0)
                    .unwrap();
                assert_eq!(hits, [(3, 3, key, 0.8)]);
                let (track, patch, note, strength) = hits[0];
                if audition.is_none() {
                    assert_eq!(tr.down(id, track, note, strength), i == 0);
                }
                tr.performance.live(
                    &p,
                    amm_runtime::performance::NoteInput {
                        id,
                        track,
                        channel: audition.is_none().then_some(track),
                        instrument: patch,
                        key: note,
                        strength,
                    },
                    None,
                    audition.is_some(),
                    &tx,
                );
                let mut mixer = amm_runtime::mixer::Mixer::new(44100, 2);
                let events: Vec<_> = rx.try_iter().collect();
                assert!(
                    events.iter().any(
                        |e| matches!(e, crate::audio::Sound::On(note) if note.patch_id == 3+i)
                    )
                );
                mixer.apply(events);
                let mut peak = 0f32;
                mixer.render(4096, |_, frame| peak = peak.max(frame[0].abs()));
                assert!(peak > 0.001, "silent drum {key}");
                tr.performance.off(id, &tx);
            }
            tr.advance(&p, 0.2, &tx);
            tr.up(id);
        }
        tr.stop(&mut p, &tx);
        assert!(p.tracks[..3].iter().all(|t| t.notes.is_empty()));
        assert_eq!(
            p.tracks[3].notes.iter().map(|n| n.key).collect::<Vec<_>>(),
            [36, 38, 42, 45]
        );
        let zone = &p.song_info.input_zones[0];
        assert_eq!(zone_note(zone, "1", Some(1), &p, 3, 0, None), Some(38));
        assert_eq!(zone_note(zone, "37", Some(37), &p, 3, 0, None), None);
        let mut custom = zone.clone();
        custom.notes.insert("36".into(), 42);
        assert_eq!(zone_note(&custom, "36", Some(36), &p, 3, 0, None), Some(42));
        custom.range = [38, 45];
        assert_eq!(zone_note(&custom, "36", Some(36), &p, 3, 0, None), None);
    }
    #[test]
    fn dual_keyboard_split_records_independent_tracks_and_restores() -> anyhow::Result<()> {
        let mut p = Project::studio();
        p.tracks[1].name = "바이올린".into();
        let mut history = History::new(&p);
        let a = Device::default();
        let b = Device { number: 2, ..a };
        let mut drums = fixed(b, true, 3);
        drums.layout = Layout::Drums;
        p.song_info.input_zones = vec![
            fixed(a, false, 0),
            fixed(a, true, 0),
            fixed(b, false, 1),
            drums,
        ];
        history.mark("연주 영역 설정", None);
        history.finish(&p);
        assert!(history.restore(0)?.song_info.input_zones.is_empty());
        assert_eq!(
            history.restore(1)?.song_info.input_zones,
            p.song_info.input_zones
        );

        let mut tr = Transport::default();
        let (tx, _rx) = std::sync::mpsc::channel();
        tr.start(&p, true, HashSet::from([0, 1, 3]), &tx);
        let keys = [
            (a, "Q", 0, 60),
            (a, "Z", 0, 48),
            (b, "Q", 1, 60),
            (b, "Z", 3, 36),
            (b, "X", 3, 38),
            (b, "C", 3, 42),
            (b, "V", 3, 45),
        ];
        for (id, (d, key, t, k)) in keys.iter().copied().enumerate() {
            for audition in [Some(2), None] {
                let r = Routing {
                    project: &p,
                    selected: 2,
                    audition,
                    surface: None,
                };
                let hits = r.notes(d, 0, key, None, 0.8, |_| 0).unwrap();
                assert_eq!(hits, [(t, t, k, 0.8)]);
                if audition.is_none() {
                    assert_eq!(tr.down(id as u64, t, k, 0.8), id == 0);
                }
            }
        }
        tr.advance(&p, 0.4, &tx);
        for id in 0..keys.len() {
            tr.up(id as u64);
        }
        tr.stop(&mut p, &tx);
        assert_eq!(
            p.tracks.iter().map(|t| t.notes.len()).collect::<Vec<_>>(),
            [2, 1, 0, 4]
        );
        let temp = tempfile::tempdir()?;
        let file = temp.path().join("split.amm");
        p.save(&file)?;
        let loaded = Project::open(&file)?;
        assert_eq!(loaded.song_info.input_zones, p.song_info.input_zones);
        assert_eq!(loaded.tracks, p.tracks);
        Ok(())
    }
    #[test]
    fn device_numbers_grow_beyond_u16_and_reuse_freed_numbers() {
        let mut slots = (1..=65535).map(|n| (format!("AI-{n}"), n)).collect();
        assert_eq!(
            choose_slot(&slots, "Phone 1 · AI-new", |_| true),
            Some(65536)
        );
        slots.remove("AI-23");
        assert_eq!(choose_slot(&slots, "Phone 1 · AI-new", |_| true), Some(23));
    }

    #[test]
    fn reconnect_preserves_hardware_slots_without_exposing_session_ids() {
        let slots = BTreeMap::from([("AI-abc".to_owned(), 1)]);
        assert_eq!(choose_slot(&slots, "Phone 2 · AI-def", |_| true), Some(2));
        assert_eq!(choose_slot(&slots, "Phone 3 · AI-abc", |_| true), Some(1));
        assert_eq!(choose_slot(&slots, "MIDI 0 · keys", |_| true), Some(1));
        assert_eq!(display("Phone 3 · AI-abc"), "Phone 3");
    }

    #[test]
    fn midi_channels_split_keys_and_pads_and_roundtrip() -> anyhow::Result<()> {
        let mut p = Project::studio();
        let d = Device {
            kind: DeviceKind::Midi,
            number: 1,
        };
        let mut keys = fixed(d, false, 0);
        keys.midi_channel = Some(1);
        let mut pads = fixed(d, false, 3);
        pads.midi_channel = Some(10);
        pads.layout = Layout::Drums;
        pads.range = [36, 43];
        p.song_info.input_zones = vec![keys, pads];
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("midi.amm");
        p.save(&path)?;
        let loaded = Project::open(&path)?;
        assert_eq!(p.song_info.input_zones, loaded.song_info.input_zones);
        let r = Routing {
            project: &loaded,
            selected: 1,
            audition: None,
            surface: None,
        };
        let notes = |ch, k: u8| r.notes(d, ch, &k.to_string(), Some(k), 0.8, |_| 0).unwrap();
        assert_eq!(notes(1, 36), [(0, 0, 36, 0.8)]);
        for (i, n) in [36, 38, 42, 45].into_iter().enumerate() {
            assert_eq!(notes(10, i as u8 + 36), [(3, 3, n, 0.8)]);
        }
        assert!(notes(2, 36).is_empty());
        Ok(())
    }

    #[test]
    fn midi_and_phone_split_layers_selection_and_velocity() {
        let mut p = Project::studio();
        for kind in [DeviceKind::Midi, DeviceKind::Phone] {
            let d = Device { kind, number: 1 };
            let mut lower = fixed(d, false, 1);
            lower.range = [36, 59];
            lower.transpose = 12;
            lower.strength = 0.5;
            let mut upper = fixed(d, false, 0);
            upper.range = [60, 96];
            upper.targets.push(Target::Selected);
            p.song_info.input_zones = vec![lower, upper];
            let r = Routing {
                project: &p,
                selected: 2,
                audition: None,
                surface: None,
            };
            let notes = |k| r.notes(d, 1, "", Some(k), 0.8, |_| 0).unwrap();
            assert_eq!(notes(59), [(1, 1, 71, 0.4)]);
            assert_eq!(notes(60), [(0, 0, 60, 0.8), (2, 2, 60, 0.8)]);
            assert!(notes(97).is_empty());
            assert!(
                r.notes(Device { number: 2, ..d }, 1, "", Some(60), 1., |_| 0)
                    .is_none()
            );
        }
    }
    #[test]
    fn gamepad_named_and_raw_keys_auto_channels_and_deletion() {
        let mut p = Project::studio();
        let d = Device {
            kind: DeviceKind::Gamepad,
            number: 1,
        };
        let mut z = fixed(d, false, 3);
        assert_eq!(zone_note(&z, "South", None, &p, 3, 0, None), Some(36));
        z.keys.push("Button 444".into());
        z.notes.insert("Button 444".into(), 42);
        assert_eq!(zone_note(&z, "Button 444", None, &p, 3, 0, None), Some(42));
        z.targets = vec![Target::Patch(4), Target::Patch(0)];
        make_channels(&mut p, std::slice::from_mut(&mut z));
        assert_eq!(p.tracks.len(), 5);
        assert_eq!(z.targets, [Target::Track(4), Target::Track(0)]);
        p.song_info.input_zones.push(z);
        p.remove_track(0);
        assert_eq!(
            p.song_info.input_zones[0].targets,
            [Target::Track(3), Target::Patch(0)]
        );
        p.remove_patch(0, 2);
        assert_eq!(
            p.song_info.input_zones[0].targets,
            [Target::Track(3), Target::Patch(1)]
        );
        p.validate().unwrap();
    }
}
