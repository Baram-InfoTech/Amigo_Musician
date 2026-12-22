//! LAN discovery is opt-in. A search identifies a phone but does not authorize notes.
use anyhow::{Result, ensure};
use std::{
    collections::{HashMap, VecDeque},
    io::{ErrorKind, Write},
    net::{IpAddr, SocketAddr, TcpStream, UdpSocket},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

pub const PORT: u16 = 45827;
const FRESH: Duration = Duration::from_secs(8);
const RESUME: Duration = Duration::from_secs(75);
const WAIT: Duration = Duration::from_secs(30);

#[derive(Clone)]
struct Phone {
    source: SocketAddr,
    nonce: String,
    name: String,
    seen: Instant,
}
#[derive(Clone)]
pub struct Request {
    pub id: String,
    pub name: String,
    pub ip: IpAddr,
    pub code: String,
    nonce: String,
    answer: mpsc::Sender<bool>,
}

struct Grant {
    pad: crate::live_pad::Peer,
    token: String,
    seen: Instant,
    session: String,
    active: Arc<AtomicBool>,
}

// 만료, 같은 기기의 재연결, 수동 해제 모두 이전 소켓의 입력 권한을 거둔다.
impl Drop for Grant {
    fn drop(&mut self) {
        self.active.store(false, Ordering::Release);
    }
}

#[derive(Default)]
pub struct Pairing {
    phones: Mutex<Vec<Phone>>,
    resumes: Mutex<HashMap<String, Grant>>,
    pending: Mutex<VecDeque<Request>>,
}

impl Pairing {
    // 임시 키는 이 연결 서버 메모리에서만 유효하며 디스크·검색 패킷에 기록하지 않는다.
    // 재접속 확인과 세션 교체는 같은 잠금에서 처리한다. 해제한 토큰으로는 되살릴 수 없다.
    pub fn connect(
        &self,
        id: &str,
        session: &str,
        resume: Option<&str>,
    ) -> Option<(String, Arc<AtomicBool>)> {
        let mut entries = self.resumes.lock().unwrap();
        entries.retain(|_, grant| grant.seen.elapsed() < RESUME);
        let token = match resume {
            Some(token) if entries.get(id)?.token == token => token.to_owned(),
            Some(_) => return None,
            None => format!("{:032x}", rand::random::<u128>()),
        };
        let active = Arc::new(AtomicBool::new(true));
        // 재승인 없이 권한을 이어받을 수 있는 것은 유효한 재연결뿐이다.
        // 입력 큐와 아직 전송하지 않은 화면은 세션마다 새로 만든다.
        let resume_id = resume.and_then(|_| entries.get(id).map(|g| g.pad.id));
        let grant = Grant {
            pad: crate::live_pad::Peer::new(resume_id),
            token: token.clone(),
            seen: Instant::now(),
            session: session.into(),
            active: active.clone(),
        };
        entries.insert(id.into(), grant);
        Some((token, active))
    }

    pub fn heartbeat(&self, id: &str, session: &str) -> bool {
        let mut entries = self.resumes.lock().unwrap();
        let Some(grant) = entries.get_mut(id) else {
            return false;
        };
        if grant.session != session || grant.seen.elapsed() >= RESUME {
            return false;
        }
        grant.seen = Instant::now();
        true
    }

    pub fn can_resume(&self, id: &str, session: Option<&str>) -> bool {
        self.resumes.lock().unwrap().get(id).is_some_and(|grant| {
            grant.seen.elapsed() < RESUME && session.is_none_or(|s| s == grant.session)
        })
    }

    pub fn pad(&self, id: &str, session: &str) -> Option<crate::live_pad::Peer> {
        let entries = self.resumes.lock().unwrap();
        let grant = entries.get(id)?;
        (grant.session == session).then(|| grant.pad.clone())
    }

    pub fn pads(&self) -> Vec<(String, crate::live_pad::Peer)> {
        self.resumes
            .lock()
            .unwrap()
            .values()
            .filter(|grant| grant.seen.elapsed() < RESUME)
            .map(|g| (g.session.clone(), g.pad.clone()))
            .collect()
    }

    pub fn disconnect(&self, id: &str) {
        self.resumes.lock().unwrap().remove(id);
    }

    pub fn listen(
        self: &Arc<Self>,
        port: u16,
        active: Arc<AtomicBool>,
    ) -> Result<thread::JoinHandle<()>> {
        let socket = UdpSocket::bind(("0.0.0.0", PORT))?;
        socket.set_read_timeout(Some(Duration::from_millis(100)))?;
        let state = self.clone();
        let host = std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .ok()
            .or_else(|| std::fs::read_to_string("/etc/hostname").ok())
            .unwrap_or_else(|| "Amigo Musician".into());
        let host: String = host
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(64)
            .collect();
        Ok(thread::spawn(move || {
            let mut buf = [0; 512];
            while active.load(Ordering::Acquire) {
                let (n, src) = match socket.recv_from(&mut buf) {
                    Ok(packet) => packet,
                    Err(e)
                        if matches!(
                            e.kind(),
                            ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::Interrupted
                        ) =>
                    {
                        continue;
                    }
                    Err(_) => break,
                };
                let Ok(msg) = std::str::from_utf8(&buf[..n]) else {
                    continue;
                };
                if let Some(nonce) = state.see(src, msg) {
                    let _ = socket.send_to(
                        format!("AMIGO-STUDIO/3 {nonce} {port} {host}").as_bytes(),
                        src,
                    );
                }
            }
        }))
    }

    pub(crate) fn see<'a>(&self, source: SocketAddr, message: &'a str) -> Option<&'a str> {
        let (nonce, name) = message.strip_prefix("AMIGO-DISCOVER/3 ")?.split_once(' ')?;
        if nonce.len() != 32
            || !nonce.bytes().all(|b| b.is_ascii_hexdigit())
            || name.trim().is_empty()
            || name.len() > 192
            || name.chars().any(char::is_control)
        {
            return None;
        }
        let mut phones = self.phones.lock().unwrap();
        phones.retain(|p| p.seen.elapsed() < FRESH);
        if let Some(p) = phones
            .iter_mut()
            .find(|p| p.source.ip() == source.ip() && p.nonce == nonce)
        {
            p.seen = Instant::now();
        } else {
            phones.push(Phone {
                source,
                nonce: nonce.into(),
                name: name.into(),
                seen: Instant::now(),
            });
        }
        Some(nonce)
    }

    pub fn nearby(&self) -> Vec<String> {
        self.phones
            .lock()
            .unwrap()
            .iter()
            .filter(|p| p.seen.elapsed() < FRESH)
            .map(|p| format!("{} · {}", p.name, p.source.ip()))
            .collect()
    }
    pub fn first(&self) -> Option<Request> {
        self.pending.lock().unwrap().front().cloned()
    }
    pub fn decide(&self, id: &str, allow: bool) {
        let mut requests = self.pending.lock().unwrap();
        if let Some(i) = requests.iter().position(|r| r.id == id) {
            let _ = requests.remove(i).unwrap().answer.send(allow);
        }
    }

    pub fn approve(
        &self,
        s: &mut TcpStream,
        id: &str,
        nonce: &str,
        code: &str,
        active: &AtomicBool,
    ) -> Result<()> {
        ensure!(
            code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit()),
            "잘못된 확인 번호 형식"
        );
        let ip = s.peer_addr()?.ip();
        let name = self
            .phones
            .lock()
            .unwrap()
            .iter()
            .find(|p| p.source.ip() == ip && p.nonce == nonce && p.seen.elapsed() < FRESH)
            .map(|p| p.name.clone());
        let Some(name) = name else {
            writeln!(s, "DENIED")?;
            anyhow::bail!("기기 검색 유효 시간 만료")
        };
        let (answer, rx) = mpsc::channel();
        s.set_read_timeout(Some(Duration::from_millis(100)))?;
        {
            let mut queue = self.pending.lock().unwrap();
            if queue.iter().any(|r| r.ip == ip && r.nonce == nonce) {
                drop(queue);
                writeln!(s, "BUSY")?;
                anyhow::bail!("이미 승인을 기다리는 연결 요청입니다.")
            }
            queue.push_back(Request {
                id: id.into(),
                name,
                ip,
                nonce: nonce.into(),
                code: code.into(),
                answer,
            });
        }
        let deadline = Instant::now() + WAIT;
        let mut allowed = false;
        while Instant::now() < deadline && active.load(Ordering::Acquire) {
            if let Ok(decision) = rx.try_recv() {
                allowed = decision;
                break;
            }
            match s.peek(&mut [0]) {
                Err(e)
                    if matches!(
                        e.kind(),
                        ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::Interrupted
                    ) => {}
                _ => break, // Closed or sent input before approval.
            }
        }
        self.pending.lock().unwrap().retain(|r| r.id != id);
        if !allowed || !active.load(Ordering::Acquire) {
            writeln!(s, "DENIED")?;
            if Instant::now() >= deadline {
                anyhow::bail!("연결 승인 시간 초과");
            }
            anyhow::bail!("연결 요청 거절 또는 취소");
        }
        s.set_read_timeout(Some(Duration::from_secs(6)))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovery_requires_a_search_token_and_expires_per_phone() {
        let pairing = Pairing::default();
        let addr = "127.0.0.1:43210".parse().unwrap();
        let nonce = "123456789abcdef0123456789abcdef0";
        assert!(pairing.see(addr, "AMIGO-DISCOVER/3 bogus phone").is_none());
        let query = format!("AMIGO-DISCOVER/3 {nonce} 폰 A");
        for _ in 0..2 {
            assert_eq!(pairing.see(addr, &query), Some(nonce));
        }
        assert_eq!(pairing.nearby(), ["폰 A · 127.0.0.1"]);
        pairing.phones.lock().unwrap()[0].seen -= FRESH;
        assert!(pairing.nearby().is_empty());
        assert!(pairing.see(addr, &query).is_some());
        assert_eq!(pairing.nearby().len(), 1);
    }

    #[test]
    fn independent_discoveries_and_approvals_grow_past_the_old_limits() -> Result<()> {
        use std::net::TcpListener;
        let pairing = Arc::new(Pairing::default());
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?;
        let mut requests = vec![];
        for n in 1..=72 {
            let nonce = format!("{n:032x}");
            let query = format!("AMIGO-DISCOVER/3 {nonce} Phone {n}");
            assert!(pairing.see(addr, &query).is_some());
            if n <= 12 {
                let remote = TcpStream::connect(addr)?;
                let (mut socket, _) = listener.accept()?;
                let shared = pairing.clone();
                let worker = thread::spawn(move || {
                    shared.approve(
                        &mut socket,
                        &format!("Phone {n}"),
                        &nonce,
                        "123456",
                        &AtomicBool::new(true),
                    )
                });
                requests.push((remote, worker));
            }
        }
        assert_eq!(pairing.nearby().len(), 72);
        let deadline = Instant::now() + Duration::from_secs(4);
        while pairing.pending.lock().unwrap().len() < requests.len() {
            ensure!(Instant::now() < deadline, "승인 요청 누락");
            thread::sleep(Duration::from_millis(5));
        }
        for n in 1..=requests.len() {
            pairing.decide(&format!("Phone {n}"), true);
        }
        for (_remote, worker) in requests {
            worker.join().unwrap()?;
        }
        assert!(pairing.first().is_none());
        Ok(())
    }

    #[test]
    fn replacing_one_session_invalidates_only_its_previous_socket() {
        let pairing = Pairing::default();
        let (token, first) = pairing.connect("AI-a", "first", None).unwrap();
        let (_, other) = pairing.connect("AI-b", "other", None).unwrap();
        let (_, second) = pairing.connect("AI-a", "second", Some(&token)).unwrap();
        assert!(!first.load(Ordering::Acquire));
        assert!(!pairing.can_resume("AI-a", Some("first")));
        assert!(pairing.can_resume("AI-a", Some("second")));
        pairing.disconnect("AI-a");
        assert!(!second.load(Ordering::Acquire));
        assert!(!pairing.can_resume("AI-a", None));
        assert!(other.load(Ordering::Acquire));
        assert!(pairing.heartbeat("AI-b", "other"));
    }

    #[test]
    fn pending_requests_are_independent_and_decided_only_once() {
        let pairing = Pairing::default();
        let mut replies = vec![];
        for id in ["A", "B"] {
            let (answer, rx) = mpsc::channel();
            pairing.pending.lock().unwrap().push_back(Request {
                id: id.into(),
                nonce: id.into(),
                name: "Phone".into(),
                ip: "127.0.0.1".parse().unwrap(),
                code: "123456".into(),
                answer,
            });
            replies.push(rx);
        }
        pairing.decide("B", false);
        assert_eq!(replies[1].try_recv(), Ok(false));
        assert!(replies[0].try_recv().is_err());
        assert_eq!(pairing.first().unwrap().id, "A");
        pairing.decide("A", true);
        pairing.decide("A", false);
        assert_eq!(replies[0].try_recv(), Ok(true));
        assert!(pairing.first().is_none());
    }
}
