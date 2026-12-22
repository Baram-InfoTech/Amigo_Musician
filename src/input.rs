use anyhow::{Context, Result, ensure};
use std::{
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream, UdpSocket},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
    thread,
    time::{Duration, Instant},
};
#[derive(Debug)]
pub enum Event {
    Keypad(String, crate::instrument_surface::PadInput),
    Pad(String, u32, String),
    Axis(String, String, f32),
    Device(String),
    Surface(String, crate::instrument_surface::Surface),
    Down(String, u32, u8, f32),
    Up(String, u32),
    Gone(String),
    Control(String, crate::project::MixParameter, f32),
    // MIDI CC는 매핑을 먼저 검사한 다음 일반 연주 명령으로 변환한다.
    MidiCc(String, u8, u8, u8),
    MidiExpression(String, u8, crate::project::MixParameter, f32),
}
pub type Bus = Sender<(Instant, Event)>;
pub fn post(tx: &Bus, e: Event) {
    let _ = tx.send((Instant::now(), e));
}
#[derive(Clone, serde::Deserialize)]
#[serde(default)]
pub struct Mapping {
    #[serde(skip)]
    key_offset: i16,
    pub strength_axis: Option<String>,
    pub keys: std::collections::BTreeMap<String, u8>,
    pub buttons: std::collections::BTreeMap<String, u8>,
}
// Physical egui key names in chromatic order, starting at each row's C.
pub const UPPER_ROW: [&str; 17] = [
    "Q", "Num2", "W", "Num3", "E", "R", "Num5", "T", "Num6", "Y", "Num7", "U", "I", "Num9", "O",
    "Num0", "P",
];
pub const LOWER_ROW: [&str; 12] = ["Z", "S", "X", "D", "C", "V", "G", "B", "H", "N", "J", "M"];

impl Default for Mapping {
    fn default() -> Self {
        let mut keys = std::collections::BTreeMap::new();
        for (base, row) in [(60, UPPER_ROW.as_slice()), (48, LOWER_ROW.as_slice())] {
            for (offset, key) in row.iter().enumerate() {
                keys.insert(key.to_string(), base + offset as u8);
            }
        }
        Self {
            key_offset: 0,
            strength_axis: None,
            keys,
            buttons: [("South", 36), ("East", 38), ("West", 42), ("North", 45)]
                .into_iter()
                .map(|(k, v)| (k.into(), v))
                .collect(),
        }
    }
}
pub const Q_OCTAVES: std::ops::RangeInclusive<u8> = 2..=8;

impl Mapping {
    pub fn set_q_octave(&mut self, octave: u8) {
        if Q_OCTAVES.contains(&octave)
            && let Some(&q) = self.keys.get("Q")
        {
            self.key_offset = i16::from(12 * (octave + 1)) - i16::from(q);
        }
    }

    pub fn keyboard_pitch(&self, name: &str, octave: Option<u8>) -> Option<u8> {
        let offset = octave
            .zip(self.keys.get("Q"))
            .map_or(self.key_offset, |(o, q)| {
                12 * (i16::from(o) + 1) - i16::from(*q)
            });
        let pitch = i16::from(*self.keys.get(name)?) + offset;
        (0..=127).contains(&pitch).then_some(pitch as u8)
    }
}

#[test]
fn moving_q_transposes_both_rows_from_the_original_mapping() {
    let mut map = Mapping::default();
    map.keys.insert("Space".into(), 127);
    map.set_q_octave(1);
    assert_eq!(map.keyboard_pitch("Q", None), Some(60));
    for octave in [2, 3, 5, 6, 7, 8, 4] {
        map.set_q_octave(octave);
        let q = 12 * (octave + 1);
        for (key, pitch) in [
            ("Q", q),
            ("Num2", q + 1),
            ("P", q + 16),
            ("Z", q - 12),
            ("M", q - 1),
        ] {
            assert_eq!(map.keyboard_pitch(key, None), Some(pitch));
        }
        assert_eq!(map.keyboard_pitch("Space", None).is_some(), octave <= 4);
        assert_eq!(map.buttons["South"], 36);
    }
}
#[test]
fn midi_channels_and_cc_values_survive_decoding() {
    use crate::project::MixParameter;
    for i in 0..16 {
        let name = "MIDI · keys";
        let id = u32::from(i) * 128 + 36;
        assert!(matches!(midi_event(name,&[0x90+i,36,75]),Some(Event::Down(_,k,36,_)) if k==id));
        assert!(matches!(midi_event(name,&[0x90+i,36,0]),Some(Event::Up(_,k)) if k==id));
        assert!(
            matches!(midi_event(name,&[0xb0+i,10,65]),Some(Event::MidiCc(_,ch,10,65)) if ch==i+1)
        );
        assert!(
            matches!(midi_event(name,&[0xe0+i,0,64]),Some(Event::MidiExpression(_,ch,MixParameter::Bend,_)) if ch==i+1)
        );
        assert!(
            matches!(midi_event(name,&[0xd0+i,33]),Some(Event::MidiExpression(_,ch,MixParameter::Pressure,_)) if ch==i+1)
        );
    }
}
fn midi_event(name: &str, bytes: &[u8]) -> Option<Event> {
    use crate::project::{MixParameter, bend_value};
    let (&status, data) = bytes.split_first()?;
    let channel = (status & 15) + 1;
    let controller =
        |parameter, value| Event::MidiExpression(name.to_owned(), channel, parameter, value);
    if let (13, [pressure]) = (status >> 4, data) {
        return Some(controller(
            MixParameter::Pressure,
            f32::from(*pressure) / 127.,
        ));
    }
    let &[key, value] = data else {
        return None;
    };
    let id = u32::from(status & 15) * 128 + u32::from(key);
    let normalized = f32::from(value) / 127.;
    match status >> 4 {
        8 => Some(Event::Up(name.to_owned(), id)),
        9 if value == 0 => Some(Event::Up(name.to_owned(), id)),
        9 => Some(Event::Down(name.to_owned(), id, key, normalized)),
        10 => Some(controller(MixParameter::KeyPressure(key), normalized)),
        11 if key < 120 => Some(Event::MidiCc(name.to_owned(), channel, key, value)),
        14 => Some(controller(
            MixParameter::Bend,
            bend_value(u16::from(key) | u16::from(value) << 7),
        )),
        _ => None,
    }
}

pub fn hardware(tx: Bus) {
    let bus = tx.clone();
    thread::spawn(move || midi_ports(bus, || true));
    thread::spawn(move || gamepads(tx));
}

// OS가 붙인 열거 순번은 설정 키가 아니다. 동일 모델을 동시에 쓰면 빈 순번만 부여한다.
fn unique_name(base: String, occupied: impl Fn(&str) -> bool) -> String {
    if !occupied(&base) {
        return base;
    }
    (2..)
        .map(|i| format!("{base} #{i}"))
        .find(|s| !occupied(s))
        .unwrap()
}

fn midi_name(label: &str, id: &str) -> String {
    // ALSA 끝의 "client:port"는 절전 복귀 후 달라질 수 있다.
    let label = label
        .strip_suffix(id)
        .and_then(|s| s.strip_suffix(' '))
        .unwrap_or(label);
    format!("MIDI · {label}")
}

fn midi_ports(tx: Bus, running: impl Fn() -> bool) {
    use midir::{MidiInput, MidiInputConnection};
    use std::collections::BTreeMap;
    let mut active = BTreeMap::<String, (String, MidiInputConnection<()>)>::new();
    let mut scanner = None;
    while running() {
        if scanner.is_none() {
            scanner = MidiInput::new("Amigo monitor").ok();
        }
        if let Some(input) = &scanner {
            let found: BTreeMap<_, _> = input
                .ports()
                .into_iter()
                .filter_map(|p| {
                    let label = input.port_name(&p).ok()?;
                    let id = p.id();
                    let base = midi_name(&label, &id);
                    Some((format!("{id}\0{label}"), (p, base)))
                })
                .collect();
            // 콜백이 끝난 다음 Gone을 보내야 이전 연결의 이벤트가 새 연결로 넘어가지 않는다.
            for id in active
                .keys()
                .filter(|id| !found.contains_key(*id))
                .cloned()
                .collect::<Vec<_>>()
            {
                let (name, port) = active.remove(&id).unwrap();
                drop(port);
                post(&tx, Event::Gone(name));
            }
            for (id, (p, base)) in found {
                if active.contains_key(&id) {
                    continue;
                }
                let name = unique_name(base, |candidate| {
                    active.values().any(|(n, _)| n == candidate)
                });
                let Ok(m) = MidiInput::new("Amigo") else {
                    continue;
                };
                let bus = tx.clone();
                let source = name.clone();
                // 드라이버가 connect 도중 보낸 데이터는 등록이 끝난 뒤부터만 전달한다.
                let ready = Arc::new(AtomicBool::new(false));
                let gate = ready.clone();
                if let Ok(port) = m.connect(
                    &p,
                    "amigo",
                    move |_, bytes, _| {
                        if gate.load(Ordering::Acquire)
                            && let Some(event) = midi_event(&source, bytes)
                        {
                            post(&bus, event);
                        }
                    },
                    (),
                ) {
                    post(&tx, Event::Device(name.clone()));
                    active.insert(id, (name, port));
                    ready.store(true, Ordering::Release);
                }
            }
        }
        thread::sleep(Duration::from_millis(750));
    }
}

fn pad_name(pad: gilrs::Gamepad<'_>, occupied: impl Fn(&str) -> bool) -> String {
    unique_name(
        format!(
            "Gamepad · {} · {:032x}",
            pad.os_name(),
            u128::from_be_bytes(pad.uuid())
        ),
        occupied,
    )
}

#[test]
fn hardware_names_do_not_depend_on_enumeration_order() {
    assert_eq!(
        midi_name("Synth:Keys 22:0", "22:0"),
        midi_name("Synth:Keys 81:0", "81:0")
    );
    let base = midi_name("Synth:Keys 22:0", "22:0");
    assert_eq!(
        unique_name(base.clone(), |s| s == base),
        "MIDI · Synth:Keys #2"
    );
    assert_eq!(unique_name(base.clone(), |s| s.ends_with("#2")), base);
}

fn gamepads(tx: Bus) {
    use gilrs::EventType::*;
    let mut pads = loop {
        if let Ok(pads) = gilrs::Gilrs::new() {
            break pads;
        }
        thread::sleep(Duration::from_secs(3));
    };
    let mut names = std::collections::HashMap::new();
    for (id, pad) in pads.gamepads() {
        let name = pad_name(pad, |s| names.values().any(|n| n == s));
        names.insert(id, name.clone());
        post(&tx, Event::Device(name));
    }
    loop {
        while let Some(e) = pads.next_event() {
            if !names.contains_key(&e.id) {
                if matches!(e.event, Disconnected) {
                    continue;
                }
                let name = pad_name(pads.gamepad(e.id), |s| names.values().any(|n| n == s));
                post(&tx, Event::Device(name.clone()));
                names.insert(e.id, name);
            }
            let name = names[&e.id].clone();
            let event = match e.event {
                ButtonPressed(b, code) => {
                    // 매핑 표에 없는 조이스틱 버튼은 원래 코드로 서로 구분한다.
                    let button = if b == gilrs::Button::Unknown {
                        format!("Button {}", code.into_u32())
                    } else {
                        format!("{b:?}")
                    };
                    Event::Pad(name, code.into_u32(), button)
                }
                ButtonReleased(_, code) => Event::Up(name, code.into_u32()),
                AxisChanged(axis, value, code) => {
                    let axis = if axis == gilrs::Axis::Unknown {
                        format!("Axis {}", code.into_u32())
                    } else {
                        format!("{axis:?}")
                    };
                    Event::Axis(name, axis, value)
                }
                Connected => continue,
                Disconnected => {
                    names.remove(&e.id);
                    Event::Gone(name)
                }
                _ => continue,
            };
            if tx.send((Instant::now(), event)).is_err() {
                return;
            }
        }
        thread::sleep(Duration::from_millis(5));
    }
}
pub struct Server {
    last_issue: Arc<std::sync::Mutex<Option<String>>>,
    pub address: String,
    pub pin: String,
    pub pairing: Arc<crate::pairing::Pairing>,
    pub discovery_error: Option<String>,
    discovery: Option<thread::JoinHandle<()>>,
    active: Arc<AtomicBool>,
}
impl Drop for Server {
    fn drop(&mut self) {
        self.active.store(false, Ordering::Release);
        if let Some(worker) = self.discovery.take() {
            let _ = worker.join();
        }
    }
}
impl Server {
    pub fn last_issue(&self) -> Option<String> {
        self.last_issue.lock().unwrap().clone()
    }

    pub fn start(tx: Bus) -> Result<Self> {
        let socket = TcpListener::bind(("0.0.0.0", 0))?;
        let port = socket.local_addr()?.port();
        socket.set_nonblocking(true)?;
        let ip = UdpSocket::bind("0.0.0.0:0")
            .and_then(|s| {
                s.connect("192.0.2.1:80")?;
                s.local_addr()
            })
            .map(|a| a.ip().to_string())
            .unwrap_or_else(|_| "127.0.0.1".into());
        let active = Arc::new(AtomicBool::new(true));
        let flag = active.clone();
        let pin = format!("{:06}", rand::random::<u32>() % 1000000);
        let code = pin.clone();
        let pairing = Arc::new(crate::pairing::Pairing::default());
        let (discovery, discovery_error) = match pairing.listen(port, active.clone()) {
            Ok(t) => (Some(t), None),
            Err(e) => (None, Some(e.to_string())),
        };
        let approvals = pairing.clone();
        let last_issue = Arc::new(std::sync::Mutex::new(None));
        let issues = last_issue.clone();
        thread::spawn(move || {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
            while flag.load(Ordering::Acquire) {
                match socket.accept() {
                    Ok((s, peer)) => {
                        let client_issues = issues.clone();
                        let mut id = format!("Phone {}", NEXT.fetch_add(1, Ordering::Relaxed));
                        let approvals = approvals.clone();
                        let b = tx.clone();
                        let p = code.clone();
                        let f = flag.clone();
                        if let Err(e) = thread::Builder::new().spawn(move || {
                            if let Err(err) = client(s, &p, &mut id, &b, &f, &approvals)
                                && f.load(Ordering::Acquire)
                            {
                                // 장치 고유 키, 인증 번호, 재연결 토큰은 진단에 노출하지 않는다.
                                let session = id.split(" · ").next().unwrap_or_default();
                                *client_issues.lock().unwrap() = Some(format!(
                                    "{session} · {} · {}",
                                    peer.ip(),
                                    link_error(&err)
                                ));
                            }
                            post(&b, Event::Gone(id));
                        }) {
                            *issues.lock().unwrap() = Some(format!("연결 작업 시작 실패 · {e}"));
                        }
                    }
                    Err(_) => thread::sleep(Duration::from_millis(25)),
                }
            }
        });
        Ok(Self {
            last_issue,
            address: format!("{ip}:{port}"),
            pin,
            active,
            pairing,
            discovery,
            discovery_error,
        })
    }
}
fn link_error(err: &anyhow::Error) -> String {
    use std::io::ErrorKind;
    match err.downcast_ref::<std::io::Error>().map(|e| e.kind()) {
        Some(ErrorKind::TimedOut | ErrorKind::WouldBlock) => "응답 시간 초과".into(),
        Some(ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted | ErrorKind::BrokenPipe) => {
            "상대 기기와 통신이 끊겼습니다.".into()
        }
        Some(_) => format!("통신 오류 · {err}"),
        None => err.to_string(),
    }
}
fn client(
    mut s: TcpStream,
    pin: &str,
    session: &mut String,
    tx: &Bus,
    flag: &AtomicBool,
    pairing: &crate::pairing::Pairing,
) -> Result<()> {
    // Windows에서는 리스너의 논블로킹 설정을 이어받는다. 연결별 스레드는
    // 승인 응답 뒤 폰의 첫 PING과 이후 입력을 제한 시간까지 기다려야 한다.
    s.set_nonblocking(false)?;
    s.set_nodelay(true)?;
    s.set_read_timeout(Some(Duration::from_secs(6)))?;
    s.set_write_timeout(Some(Duration::from_secs(6)))?;
    let mut r = BufReader::new(s.try_clone()?);
    let mut buf = String::new();
    use std::io::Read;
    fn line(r: &mut BufReader<TcpStream>, buf: &mut String) -> Result<()> {
        buf.clear();
        let n = r.take(512).read_line(buf)?;
        ensure!(n > 0, "상대 기기가 연결을 닫았습니다.");
        ensure!(buf.ends_with('\n'), "불완전하거나 너무 긴 입력 메시지");
        Ok(())
    }
    line(&mut r, &mut buf)?;
    // 앱이 만든 난수는 배정 복원에만 쓰고 연결은 기존 승인 또는 PIN으로 확인한다.
    let (request, key) = buf
        .trim_end()
        .rsplit_once(' ')
        .context("장치 식별자 누락")?;
    ensure!(
        key.len() == 32 && key.bytes().all(|b| b.is_ascii_hexdigit()),
        "잘못된 인스트루먼트 식별자"
    );
    let resume = request.strip_prefix("AMIGO-RESUME/3 ");
    if resume.is_none() {
        if let Some(fields) = request.strip_prefix("AMIGO-PAIR/3 ") {
            let (nonce, code) = fields.split_once(' ').context("연결 요청 형식 오류")?;
            ensure!(r.buffer().is_empty(), "승인 전 연주 입력");
            pairing.approve(&mut s, session, nonce, code, flag)?;
        } else if request != format!("AMIGO/3 {pin}") {
            writeln!(s, "DENIED")?;
            anyhow::bail!("수동 연결 코드가 일치하지 않습니다.");
        }
    }
    ensure!(flag.load(Ordering::Acquire), "server closed");
    let key = format!("AI-{key}");
    let id = format!("{session} · {key}");
    let Some((token, active)) = pairing.connect(&key, &id, resume) else {
        writeln!(s, "DENIED")?;
        anyhow::bail!("재연결 거절 · 승인이 만료되었거나 일치하지 않습니다.");
    };
    // 이 표시가 있는 상대에게만 인스트루먼트가 SURFACE를 보낸다.
    writeln!(s, "OK {token} +surface +live {session}")?;
    *session = id;
    let id = session.as_str();
    let pad = pairing.pad(&key, id).context("세션이 교체되었습니다.")?;
    post(tx, Event::Device(id.into()));
    let mut closing = None;
    loop {
        let received = line(&mut r, &mut buf);
        if !flag.load(Ordering::Acquire) || !active.load(Ordering::Acquire) {
            // Android는 PING 직후에만 응답을 읽는다. 닫는 중의 터치는 무시하되
            // 확인 메시지 없이 계속 입력을 보내는 연결도 정리한다.
            let since = closing.get_or_insert_with(Instant::now);
            if received.is_err()
                || buf.split_ascii_whitespace().next() == Some("PING")
                || since.elapsed() >= Duration::from_secs(2)
            {
                break;
            }
            continue;
        }
        received?;
        let mut w = buf.split_whitespace();
        match w.next() {
            Some("SURFACE") => {
                let surface = crate::instrument_surface::Surface::parse(&buf)
                    .context("잘못된 인스트루먼트 배치")?;
                post(tx, Event::Surface(id.into(), surface));
            }
            Some("KEYPAD") => {
                let input = crate::instrument_surface::PadInput::parse(&buf)
                    .context("잘못된 키패드 입력")?;
                post(tx, Event::Keypad(id.into(), input));
            }
            Some("PRESSURE") => {
                let v: f32 = w.next().context("pressure")?.parse()?;
                ensure!((0.0..=1.).contains(&v), "invalid pressure");
                post(
                    tx,
                    Event::Control(id.into(), crate::project::MixParameter::Pressure, v),
                );
            }
            Some("CTRL") => {
                let cc: u8 = w.next().context("controller")?.parse()?;
                let v: f32 = w.next().context("value")?.parse()?;
                ensure!((0.0..=1.).contains(&v), "invalid control");
                if cc == 119 {
                    post(
                        tx,
                        Event::Control(id.into(), crate::project::MixParameter::Technique, v),
                    );
                } else if let Some(param) = crate::project::MixParameter::from_cc(cc) {
                    post(tx, Event::Control(id.into(), param, v));
                }
            }
            Some("LIVE") => {
                let press = crate::instrument_surface::LivePress::parse(&buf)
                    .context("잘못된 라이브 패드 입력")?;
                pad.press(press);
            }
            Some("PING") => {
                if !pairing.heartbeat(&key, id) {
                    break;
                }
                if w.next() == Some("LIVE") {
                    writeln!(s, "PONG {}", pad.frame())?
                } else {
                    writeln!(s, "PONG")?
                }
            }
            Some("NOTE") => {
                let finger = w.next().context("finger")?.parse()?;
                let k: u8 = w.next().context("note")?.parse()?;
                let value = w.next().context("strength")?;
                let v = value.parse::<f32>()?;
                ensure!(k < 128 && (0.0..=1.).contains(&v), "invalid note");
                post(tx, Event::Down(id.into(), finger, k, v))
            }
            Some("UP") => post(
                tx,
                Event::Up(id.into(), w.next().context("finger")?.parse()?),
            ),
            _ => anyhow::bail!("지원하지 않는 연주 메시지"),
        }
    }
    // 명시적 해제는 인스트루먼트가 자동 재접속하지 않도록 정상 종료로 응답한다.
    writeln!(s, "CLOSED")?;
    Ok(())
}
#[test]
fn approved_instrument_survives_nonblocking_accept_and_idle_heartbeat() -> Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let mut phone = TcpStream::connect(listener.local_addr()?)?;
    phone.set_read_timeout(Some(Duration::from_secs(3)))?;
    let (stream, addr) = listener.accept()?;
    // Linux에서도 Windows와 같이 논블로킹 상태를 물려받은 연결로 시험한다.
    stream.set_nonblocking(true)?;
    let pairing = Arc::new(crate::pairing::Pairing::default());
    let nonce = format!("{:032x}", 1);
    let key = format!("{:032x}", 2);
    let query = format!("AMIGO-DISCOVER/3 {nonce} Android");
    assert_eq!(pairing.see(addr, &query), Some(nonce.as_str()));
    writeln!(phone, "AMIGO-PAIR/3 {nonce} 123456 {key}")?;
    let (tx, rx) = std::sync::mpsc::channel();
    let server = pairing.clone();
    let active = Arc::new(AtomicBool::new(true));
    let flag = active.clone();
    let worker = thread::spawn(move || {
        let mut session = String::from("Phone 1");
        client(stream, "000000", &mut session, &tx, &flag, &server)
    });
    let deadline = Instant::now() + Duration::from_secs(2);
    while pairing.first().is_none() {
        ensure!(Instant::now() < deadline, "approval request timed out");
        thread::sleep(Duration::from_millis(5));
    }
    pairing.decide("Phone 1", true);
    let mut replies = BufReader::new(phone.try_clone()?).lines();
    let ok = replies.next().context("missing approval")??;
    assert!(ok.starts_with("OK ") && ok.ends_with(" +surface +live Phone 1"));
    let id = format!("Phone 1 · AI-{key}");
    let next = || rx.recv_timeout(Duration::from_secs(2)).unwrap().1;
    assert!(matches!(next(), Event::Device(d) if d == id));

    writeln!(phone, "PING LIVE")?;
    assert_eq!(replies.next().transpose()?.as_deref(), Some("PONG null"));
    writeln!(phone, "LIVE 1 2 3")?;
    // 승인 직후와 다음 PING 전까지 입력이 없어도 소켓이 살아 있어야 한다.
    thread::sleep(Duration::from_millis(50));
    writeln!(phone, "PING")?;
    assert_eq!(replies.next().transpose()?.as_deref(), Some("PONG"));
    thread::sleep(Duration::from_millis(1200));
    writeln!(
        phone,
        "SURFACE drums 36 38 42 45\nSURFACE keys\nNOTE 1 60 0.75\nUP 1\nSURFACE keypad\nKEYPAD 3 press 1\nKEYPAD 3 press 0\nKEYPAD 8 toggle 1\nKEYPAD 9 fader 0.375\nPING"
    )?;
    assert_eq!(replies.next().transpose()?.as_deref(), Some("PONG"));
    use crate::instrument_surface::Surface;
    assert!(
        matches!(next(), Event::Surface(d, Surface::Drums(keys)) if d == id && keys == [36,38,42,45])
    );
    assert!(matches!(next(), Event::Surface(d, Surface::Keys) if d == id));
    assert!(matches!(next(), Event::Down(d, 1, 60, 0.75) if d == id));
    assert!(matches!(next(), Event::Up(d, 1) if d == id));
    assert!(matches!(next(),Event::Surface(d,Surface::Keypad) if d==id));
    use crate::instrument_surface::{PadInput, PadKind::*};
    for (number, kind, value) in [
        (3, Press, 1.),
        (3, Press, 0.),
        (8, Toggle, 1.),
        (9, Fader, 0.375),
    ] {
        assert!(matches!(next(),Event::Keypad(d,p) if d==id && p==(PadInput{number,kind,value})));
    }
    active.store(false, Ordering::Release);
    writeln!(phone, "PING")?;
    assert_eq!(replies.next().transpose()?.as_deref(), Some("CLOSED"));
    worker.join().unwrap()
}

#[test]
fn two_instrument_sessions_route_the_same_finger_independently() -> Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let addr = listener.local_addr()?;
    let (tx, rx) = std::sync::mpsc::channel();
    let mut workers = vec![];
    let mut phones = vec![];
    let pairing = Arc::new(crate::pairing::Pairing::default());
    for i in [1, 2] {
        let mut remote = TcpStream::connect(addr)?;
        remote.set_read_timeout(Some(Duration::from_secs(2)))?;
        let (s, _) = listener.accept()?;
        let bus = tx.clone();
        let shared = pairing.clone();
        workers.push(thread::spawn(move || {
            let mut session = format!("Phone {i}");
            let _ = client(
                s,
                "123456",
                &mut session,
                &bus,
                &AtomicBool::new(true),
                &shared,
            );
            post(&bus, Event::Gone(session));
        }));
        writeln!(remote, "AMIGO/3 123456 {i:032x}")?;
        let mut answer = String::new();
        BufReader::new(&remote).read_line(&mut answer)?;
        assert!(answer.starts_with("OK ") && answer.ends_with(&format!(" Phone {i}\n")));
        let name = format!("Phone {i} · AI-{i:032x}");
        let next = || rx.recv_timeout(Duration::from_secs(2)).unwrap().1;
        assert!(matches!(next(),Event::Device(d) if d==name));
        writeln!(remote, "NOTE 1 60 0.75\nCTRL 64 1\nUP 1")?;
        assert!(matches!(next(),Event::Down(d,1,60,0.75) if d==name));
        assert!(
            matches!(next(),Event::Control(d,crate::project::MixParameter::Pedal,1.) if d==name)
        );
        assert!(matches!(next(),Event::Up(d,1) if d==name));
        phones.push(remote);
    }
    // 첫 기기의 뒤늦은 터치는 무시하고, 같은 손가락 번호를 쓰는 다른 기기는 계속 연주한다.
    pairing.disconnect(&format!("AI-{:032x}", 1));
    let next = || rx.recv_timeout(Duration::from_secs(2)).unwrap().1;
    for (i, phone) in phones.iter_mut().enumerate() {
        writeln!(phone, "NOTE 1 42 0.8\nPING")?;
        let mut reply = String::new();
        BufReader::new(phone).read_line(&mut reply)?;
        assert_eq!(reply, if i == 0 { "CLOSED\n" } else { "PONG\n" });
        if i == 0 {
            assert!(matches!(next(), Event::Gone(d) if d.starts_with("Phone 1 ")));
        } else {
            assert!(matches!(next(), Event::Down(d, 1, 42, 0.8) if d.starts_with("Phone 2 ")));
        }
    }
    drop(phones);
    for worker in workers {
        worker.join().unwrap();
    }
    Ok(())
}

#[test]
fn resume_accepts_only_the_approved_device_and_active_server() -> Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let addr = listener.local_addr()?;
    let pairing = Arc::new(crate::pairing::Pairing::default());
    let (tx, rx) = std::sync::mpsc::channel();
    let connect = |hello: &str, i: u16| -> Result<String> {
        let mut r = TcpStream::connect(addr)?;
        r.set_read_timeout(Some(Duration::from_secs(2)))?;
        let (s, _) = listener.accept()?;
        s.set_nonblocking(true)?;
        writeln!(r, "{hello}")?;
        let approved = pairing.clone();
        let sender = tx.clone();
        let task = thread::spawn(move || {
            let mut id = format!("Phone {i}");
            let _ = client(
                s,
                "123456",
                &mut id,
                &sender,
                &AtomicBool::new(true),
                &approved,
            );
        });
        let mut answer = String::new();
        let mut replies = BufReader::new(r.try_clone()?);
        replies.read_line(&mut answer)?;
        if answer.starts_with("OK ") {
            writeln!(r, "PING")?;
            let mut pong = String::new();
            replies.read_line(&mut pong)?;
            assert_eq!(pong, "PONG\n");
        }
        drop(replies);
        drop(r);
        task.join().unwrap();
        Ok(answer)
    };
    let key = format!("{:032x}", 99);
    let answer = connect(&format!("AMIGO/3 123456 {key}"), 1)?;
    let token = answer.split_whitespace().nth(1).unwrap();
    assert_eq!(
        connect(&format!("AMIGO-RESUME/3 {token} {:032x}", 98), 2)?,
        "DENIED\n"
    );
    assert_eq!(
        connect(&format!("AMIGO-RESUME/3 bogus {key}"), 3)?,
        "DENIED\n"
    );
    let ok = connect(&format!("AMIGO-RESUME/3 {token} {key}"), 4)?;
    assert!(ok.ends_with("Phone 4\n"));
    assert_eq!(rx.try_iter().count(), 2);
    assert!(
        crate::pairing::Pairing::default()
            .connect(&format!("AI-{key}"), "Phone 5", Some(token))
            .is_none()
    );
    pairing.disconnect(&format!("AI-{key}"));
    assert_eq!(
        connect(&format!("AMIGO-RESUME/3 {token} {key}"), 5)?,
        "DENIED\n"
    );
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "실제 ALSA sequencer와 가상 포트 생성 권한 필요"]
fn virtual_midi_hotplug() -> Result<()> {
    use midir::{MidiOutput, os::unix::VirtualOutput};
    let (tx, rx) = std::sync::mpsc::channel();
    let running = Arc::new(AtomicBool::new(true));
    let worker = running.clone();
    let task = thread::spawn(move || midi_ports(tx, || worker.load(Ordering::Acquire)));
    let next = || -> Result<Event> {
        let until = Instant::now() + Duration::from_secs(5);
        loop {
            let (_, event) = rx.recv_timeout(until.saturating_duration_since(Instant::now()))?;
            let source = match &event {
                Event::Device(s) | Event::Gone(s) | Event::Down(s, ..) | Event::MidiCc(s, ..) => s,
                _ => continue,
            };
            if source.contains("Amigo Test Keys") {
                return Ok(event);
            }
        }
    };
    let open = || {
        MidiOutput::new("Amigo Test Keys")
            .unwrap()
            .create_virtual("Split Keys")
            .unwrap()
    };
    thread::sleep(Duration::from_millis(900));
    let mut first = open();
    let Event::Device(name) = next()? else {
        panic!()
    };
    first.send(&[0x90, 60, 96])?;
    first.send(&[0xb0, 64, 127])?;
    first.send(&[0x99, 60, 64])?;
    first.send(&[0xbf, 10, 95])?;
    assert!(matches!(next()?, Event::Down(_, 60, 60, _)));
    assert!(matches!(next()?, Event::MidiCc(_, 1, 64, 127)));
    assert!(matches!(next()?, Event::Down(_, 1212, 60, _)));
    assert!(matches!(next()?, Event::MidiCc(_, 16, 10, 95)));
    drop(first);
    assert!(matches!(next()?,Event::Gone(id) if id==name));
    // 첫 번째 포트의 ALSA 번호를 다른 가상 장치로 차지한다.
    let _other = MidiOutput::new("Amigo Spacer")
        .unwrap()
        .create_virtual("Reserve")
        .unwrap();
    let mut second = open();
    assert!(matches!(next()?,Event::Device(id) if id==name));
    second.send(&[0x90, 67, 117])?;
    assert!(matches!(next()?,Event::Down(id,_,67,_) if id==name));
    running.store(false, Ordering::Release);
    task.join().unwrap();
    Ok(())
}
