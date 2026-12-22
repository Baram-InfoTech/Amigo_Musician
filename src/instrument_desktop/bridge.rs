//! One private studio connection per instrument tab, using the same wire protocol as Android.
use anyhow::{Context, Result, ensure};
use axum::extract::ws::{Message, WebSocket};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    net::SocketAddrV4,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{TcpStream, UdpSocket},
    sync::mpsc,
    task::JoinSet,
    time::timeout,
};

#[derive(Deserialize)]
struct Action {
    action: String,
    args: Vec<Value>,
}
impl Action {
    fn text(&self, i: usize) -> &str {
        self.args.get(i).and_then(Value::as_str).unwrap_or("")
    }
}
async fn emit(ws: &mut WebSocket, message: Value) -> Result<()> {
    ws.send(Message::Text(message.to_string().into())).await?;
    Ok(())
}

fn note_frame(line: &str) -> Option<String> {
    let words: Vec<_> = line.split_ascii_whitespace().collect();
    match words.as_slice() {
        ["LIVE", "ON" | "OFF"] => Some(words.join(" ")),
        ["LIVE", ..] if crate::instrument_surface::LivePress::parse(line).is_some() => {
            Some(format!("{}\n", words.join(" ")))
        }
        ["SURFACE", ..] if crate::instrument_surface::Surface::parse(line).is_some() => {
            Some(format!("{}\n", words.join(" ")))
        }
        ["KEYPAD", ..] if crate::instrument_surface::PadInput::parse(line).is_some() => {
            Some(format!("{}\n", words.join(" ")))
        }
        ["CTRL", cc, value] => {
            let (cc, v) = (cc.parse::<u8>().ok()?, value.parse::<f32>().ok()?);
            (matches!(cc, 1 | 2 | 11 | 64 | 74 | 119) && (0.0..=1.0).contains(&v))
                .then_some(format!("CTRL {cc} {v}\n"))
        }
        ["PRESSURE", value] => {
            let value = value.parse::<f32>().ok()?;
            (0.0..=1.0)
                .contains(&value)
                .then_some(format!("PRESSURE {value}\n"))
        }
        ["NOTE", id, key, strength] => {
            let (id, k, v) = (
                id.parse::<u32>().ok()?,
                key.parse::<u8>().ok()?,
                strength.parse::<f32>().ok()?,
            );
            (k < 128 && (0.0..=1.0).contains(&v)).then_some(format!("NOTE {id} {k} {v}\n"))
        }
        ["UP", id] => Some(format!("UP {}\n", id.parse::<u32>().ok()?)),
        _ => None,
    }
}
type Peers = BTreeMap<SocketAddrV4, (Instant, String)>;
async fn list(ws: &mut WebSocket, peers: &Peers) -> Result<()> {
    let found: Vec<_> = peers
        .iter()
        .map(|(addr, (_, name))| json!({"address":addr.to_string(),"name":name}))
        .collect();
    emit(ws, json!(["studios", found, ""])).await
}
type Connection = (TcpStream, String, SocketAddrV4, String);
async fn pair(address: SocketAddrV4, hello: String) -> Result<Connection> {
    let mut s = timeout(Duration::from_secs(4), TcpStream::connect(address)).await??;
    s.set_nodelay(true)?;
    s.write_all(hello.as_bytes()).await?;
    let mut answer = String::new();
    timeout(
        Duration::from_secs(36),
        BufReader::new((&mut s).take(512)).read_line(&mut answer),
    )
    .await??;
    let (token, name) = answer
        .trim_end()
        .strip_prefix("OK ")
        .and_then(|v| v.split_once(' '))
        .context("연결이 거절되었거나 코드가 맞지 않습니다.")?;
    ensure!(
        token.len() == 32 && token.bytes().all(|b| b.is_ascii_hexdigit()),
        "잘못된 연결 응답"
    );
    Ok((s, name.into(), address, token.into()))
}
async fn reconnect(addr: SocketAddrV4, token: String, instance: String) -> Result<Connection> {
    let hello = format!("AMIGO-RESUME/3 {token} {instance}\n");
    let mut wait = 1;
    timeout(Duration::from_secs(60), async {
        loop {
            tokio::time::sleep(Duration::from_secs(wait)).await;
            if let Ok(Ok(link)) = timeout(Duration::from_secs(5), pair(addr, hello.clone())).await {
                return link;
            }
            wait = (wait * 2).min(8);
        }
    })
    .await
    .context("재연결 시간 초과 · 뮤지션에 다시 연결하세요.")
}

async fn exchange(
    s: TcpStream,
    mut notes: mpsc::Receiver<String>,
    screens: mpsc::Sender<String>,
) -> Result<()> {
    let (read, mut write) = s.into_split();
    let mut read = BufReader::new(read);
    let mut ping = tokio::time::interval(Duration::from_millis(1200));
    let mut live = false;
    let mut last = Instant::now();
    let mut response = Vec::new();
    loop {
        let remaining = 128_000usize.saturating_sub(response.len());
        ensure!(remaining > 0, "화면 정보가 너무 큽니다.");
        let mut limited = (&mut read).take(remaining as u64);
        tokio::select! {
            frame = notes.recv() => {
                let Some(frame) = frame else { break };
                if matches!(frame.as_str(),"LIVE ON"|"LIVE OFF") {
                    live=frame=="LIVE ON";
                    ping = tokio::time::interval(Duration::from_millis(if live {120}else{1200}));
                    ping.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                } else {
                    write.write_all(frame.as_bytes()).await?;
                }
            }
            _ = ping.tick() => {
                ensure!(last.elapsed() < Duration::from_secs(6), "뮤지션 응답 시간 초과");
                write.write_all(if live{b"PING LIVE\n"}else{b"PING\n"}).await?;
            }
            n = limited.read_until(b'\n', &mut response) => {
                if response == b"CLOSED\n" { return Ok(()); }
                ensure!(n? > 0 && response.ends_with(b"\n"), "뮤지션 연결 종료");
                if let Some(frame)=response.strip_prefix(b"PONG ") {
                    if live {
                        // 느린 WebView를 기다리느라 연주 입력을 늦추지 않는다.
                        let _=screens.try_send(std::str::from_utf8(frame)?.to_owned());
                    }
                } else { ensure!(response == b"PONG\n", "뮤지션 연결 종료"); }
                response.clear();
                last = Instant::now();
            }
        }
    }
    Ok(())
}

fn discovered(
    line: &[u8],
    source: std::net::SocketAddr,
    nonce: &str,
) -> Option<(SocketAddrV4, String)> {
    let std::net::IpAddr::V4(ip) = source.ip() else {
        return None;
    };
    let mut fields = std::str::from_utf8(line).ok()?.splitn(4, ' ');
    if fields.next()? != "AMIGO-STUDIO/3" || fields.next()? != nonce {
        return None;
    }
    let port = fields.next()?.parse::<u16>().ok()?;
    let name = fields.next()?;
    if port == 0 || name.is_empty() || name.chars().any(char::is_control) {
        return None;
    }
    Some((SocketAddrV4::new(ip, port), name.to_owned()))
}

async fn handshake(
    cmd: &Action,
    peers: &Peers,
    nonce: &str,
    instance: &str,
    ws: &mut WebSocket,
) -> Result<(SocketAddrV4, String)> {
    let addr = cmd
        .text(0)
        .parse::<SocketAddrV4>()
        .context("IPv4 주소와 포트를 확인하세요.")?;
    let hello = if cmd.action == "request" {
        ensure!(
            peers
                .get(&addr)
                .is_some_and(|(at, _)| at.elapsed() < Duration::from_secs(7)),
            "검색 목록을 확인하세요."
        );
        let pin = format!("{:06}", rand::random::<u32>() % 1_000_000);
        emit(ws, json!(["approval", pin])).await?;
        format!("AMIGO-PAIR/3 {nonce} {pin} {instance}\n")
    } else {
        let pin = cmd.text(1);
        ensure!(
            pin.len() == 6 && pin.bytes().all(|c| c.is_ascii_digit()),
            "여섯 자리 코드를 확인하세요."
        );
        format!("AMIGO/3 {pin} {instance}\n")
    };
    Ok((addr, hello))
}
// 열린 탭마다 서로 다른 번호를 점유한다. 탭을 닫으면 이후 실행에서 그 번호를 재사용한다.
fn tab_identity(dir: &std::path::Path) -> Result<(std::fs::File, String)> {
    use std::io::{Read, Seek, Write};
    for i in 1..=u64::MAX {
        let mut file = std::fs::File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(dir.join(format!("input-{i}.id")))?;
        match file.try_lock() {
            Err(std::fs::TryLockError::WouldBlock) => continue,
            Err(e) => return Err(e.into()),
            Ok(()) => {}
        }
        let mut id = String::new();
        Read::by_ref(&mut file).take(33).read_to_string(&mut id)?;
        if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            id = format!("{:032x}", rand::random::<u128>());
            file.rewind()?;
            file.set_len(0)?;
            file.write_all(id.as_bytes())?;
        }
        return Ok((file, id));
    }
    anyhow::bail!("연결 가능한 인스트루먼트 번호가 없습니다.")
}

#[test]
fn desktop_tabs_keep_distinct_reusable_ids() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (first, a) = tab_identity(dir.path())?;
    let (_second, b) = tab_identity(dir.path())?;
    assert_ne!(a, b);
    drop(first);
    assert_eq!(tab_identity(dir.path())?.1, a);
    Ok(())
}

pub async fn session(mut ws: WebSocket) -> Result<()> {
    let udp = UdpSocket::bind("0.0.0.0:0").await?;
    udp.set_broadcast(true)?;
    let nonce = format!("{:032x}", rand::random::<u128>());
    let (_slot, instance) = tab_identity(&crate::single_instance::directory("instrument")?)?;
    let query = format!("AMIGO-DISCOVER/3 {nonce} Amigo Desktop");
    let mut tick = tokio::time::interval(Duration::from_millis(1500));
    let mut buf = [0u8; 512];
    let mut peers = Peers::new();
    let mut searching = false;
    let mut pending = JoinSet::new();
    let mut active = JoinSet::new();
    let mut resume = None;
    let mut notes: Option<mpsc::Sender<String>> = None;
    let mut screens = mpsc::channel::<String>(1).1;
    loop {
        tokio::select! {
            Some(frame)=screens.recv(),if notes.is_some() => {
                emit(&mut ws,json!(["live",frame])).await?;
            }
            message = ws.recv() => {
                let Some(Ok(message)) = message else { break };
                let text = match message {
                    Message::Text(text) => text,
                    Message::Close(_) => break,
                    _ => continue,
                };
                let cmd: Action = serde_json::from_str(&text)?;
                match cmd.action.as_str() {
                    "discover" => {
                        searching = cmd.args.first().and_then(Value::as_bool) == Some(true);
                        if searching { tick.reset_immediately(); }
                    }
                    "disconnect" => {
                        pending.shutdown().await;
                        active.shutdown().await;
                        notes = None;
                        resume = None;
                        emit(&mut ws,json!(["link", false, "연결 해제", false])).await?;
                    }
                    "request" | "connect" => {
                        match handshake(&cmd, &peers, &nonce, &instance, &mut ws).await {
                            Ok((addr,hello)) => {
                                pending.shutdown().await;
                                active.shutdown().await;
                                notes = None;
                                resume = None;
                                pending.spawn(pair(addr,hello));
                            }
                            Err(e) => emit(&mut ws,json!(["link",false,e.to_string()])).await?,
                        }
                    }
                    "note" => {
                        if let (Some(tx), Some(frame)) = (&notes, note_frame(cmd.text(0)))
                            && let Err(mpsc::error::TrySendError::Full(_))=tx.try_send(frame){
                                active.abort_all();
                            }
                    }
                    _ => {}
                }
            }
            done = pending.join_next(), if !pending.is_empty() => {
                match done.unwrap()? {
                    Ok((socket,name,addr,token)) => {
                        resume=Some((addr,token));
                        let (tx,rx) = mpsc::channel(256);
                        notes = Some(tx);
                        let (views, incoming)=mpsc::channel(1);
                        screens=incoming;
                        active.spawn(exchange(socket,rx,views));
                        emit(&mut ws,json!(["link",true,name])).await?;
                    }
                    Err(e) => emit(&mut ws,json!(["link",false,e.to_string()])).await?,
                }
            }
            ended = active.join_next(), if !active.is_empty() => {
                notes = None;
                if matches!(ended, Some(Ok(Ok(())))) {
                    resume = None;
                    emit(&mut ws,json!(["link",false,"뮤지션에서 연결을 닫았습니다."])).await?;
                } else if let Some((addr,token))=resume.take(){
                    let reason = match ended {
                        Some(Ok(Err(e))) => e.to_string(),
                        _ => "연주 메시지 전송이 중단되었습니다.".into(),
                    };
                    emit(&mut ws,json!(["retry",reason])).await?;
                    pending.spawn(reconnect(addr,token,instance.clone()));
                }
            }
            _ = tick.tick(), if searching => {
                peers.retain(|_,(at,_)| at.elapsed() < Duration::from_secs(7));
                for addr in ["255.255.255.255:45827","127.0.0.1:45827"] {
                    let _ = udp.send_to(query.as_bytes(),addr).await;
                }
                list(&mut ws,&peers).await?;
            }
            packet = udp.recv_from(&mut buf), if searching => {
                let (length, source) = packet?;
                if let Some((addr,name)) = discovered(&buf[..length], source, &nonce)
                    && (peers.len() < 64 || peers.contains_key(&addr)) {
                    peers.insert(addr,(Instant::now(),name));
                    list(&mut ws,&peers).await?;
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn desktop_resumes_after_transient_link_loss() -> Result<()> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        let token = format!("{:032x}", 123);
        let instance = format!("{:032x}", 456);
        let expected = format!("AMIGO-RESUME/3 {token} {instance}\n");
        let reply = format!("OK {token} Phone 2\n");
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut hello = String::new();
            BufReader::new(&mut stream)
                .read_line(&mut hello)
                .await
                .unwrap();
            assert_eq!(hello, expected);
            stream.write_all(reply.as_bytes()).await.unwrap();
        });
        let (_, name, _, returned) = timeout(
            Duration::from_secs(6),
            reconnect(addr.to_string().parse()?, token.clone(), instance),
        )
        .await??;
        server.await?;
        assert_eq!(name, "Phone 2");
        assert_eq!(returned, token);
        Ok(())
    }

    #[tokio::test]
    async fn live_pad_poll_returns_one_frame_without_echo() -> Result<()> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let stream = TcpStream::connect(listener.local_addr()?).await?;
        let (server, _) = listener.accept().await?;
        let (tx, rx) = mpsc::channel(4);
        let (boards, mut frames) = mpsc::channel(4);
        tx.send("LIVE ON".into()).await?;
        let job = tokio::spawn(exchange(stream, rx, boards));
        let mut stream = BufReader::new(server);
        let mut s = String::new();
        for _ in 0..3 {
            s.clear();
            timeout(Duration::from_secs(3), stream.read_line(&mut s)).await??;
            if s == "PING LIVE\n" {
                break;
            }
            assert_eq!(s, "PING\n");
            stream.get_mut().write_all(b"PONG\n").await?;
        }
        assert_eq!(s, "PING LIVE\n");
        stream.get_mut().write_all(b"PONG null\n").await?;
        assert_eq!(
            timeout(Duration::from_secs(3), frames.recv())
                .await?
                .unwrap()
                .trim(),
            "null"
        );
        assert!(frames.try_recv().is_err());
        stream.get_mut().write_all(b"CLOSED\n").await?;
        timeout(Duration::from_secs(3), job).await???;
        Ok(())
    }

    #[test]
    fn discovery_uses_sender_ip_and_requires_matching_nonce() {
        let source = "127.0.0.1:39999".parse().unwrap();
        let reply = b"AMIGO-STUDIO/3 test 1234 Studio One";
        assert_eq!(
            discovered(reply, source, "test"),
            Some(("127.0.0.1:1234".parse().unwrap(), "Studio One".into()))
        );
        assert!(discovered(reply, source, "expired").is_none());
        assert!(discovered(b"AMIGO-STUDIO/3 test 0 Room", source, "test").is_none());
    }
    #[test]
    fn controller_notes_round_trip_without_extra_protocol_commands() {
        assert_eq!(
            note_frame("NOTE 31 60 0.75").as_deref(),
            Some("NOTE 31 60 0.75\n")
        );
        assert_eq!(note_frame("UP 31").as_deref(), Some("UP 31\n"));
        assert_eq!(
            note_frame("CTRL 74 0.25").as_deref(),
            Some("CTRL 74 0.25\n")
        );
        assert_eq!(
            note_frame("PRESSURE 0.8").as_deref(),
            Some("PRESSURE 0.8\n")
        );
        assert_eq!(
            note_frame("KEYPAD 128 fader 0.375").as_deref(),
            Some("KEYPAD 128 fader 0.375\n")
        );
        for bad in [
            "LIVE 12 1 1\nPING",
            "LIVE 12 GAIN 3 101",
            "LIVE 12 GAIN - 1",
            "LIVE OFF extra",
            "KEYPAD 0 press 1",
            "KEYPAD 1 toggle 0.7",
            "KEYPAD 129 fader 0",
            "KEYPAD 1 press 1\nPING",
            "KEYPAD 4 fader NaN",
            "KEYPAD 1 save 1",
        ] {
            assert!(note_frame(bad).is_none());
        }
        assert!(note_frame("PRESSURE NaN").is_none());
        assert!(note_frame("PRESSURE 1.1").is_none());
        assert!(note_frame("NOTE 31 200 0.8").is_none());
        assert!(note_frame("UP 31\nPING").is_none());
        assert_eq!(
            note_frame("SURFACE drums 36 38 42 45").as_deref(),
            Some("SURFACE drums 36 38 42 45\n")
        );
        for invalid in [
            "SURFACE drums 128",
            "SURFACE drums 36 36",
            "SURFACE keys\nPING",
            "SURFACE invalid",
        ] {
            assert!(note_frame(invalid).is_none());
        }
    }
}
