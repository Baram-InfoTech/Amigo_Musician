//! winit 0.30 emits DroppedFile on X11 but has no Wayland data-device handler.
//! Share the window's display so drag offers are routed to the actual application surface.
use raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
use std::{
    collections::{HashMap, VecDeque},
    io::{self, Read},
    os::{fd::AsFd, unix::net::UnixStream},
    path::PathBuf,
    sync::{
        atomic::{AtomicU8, Ordering},
        mpsc,
    },
};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, delegate_noop, event_created_child,
    protocol::{wl_data_device, wl_data_device_manager, wl_data_offer, wl_registry, wl_seat},
};
use wl_data_device_manager::DndAction;

const URI_LIST: &str = "text/uri-list";
const PORTAL: &str = "application/vnd.portal.filetransfer";
const MAX_LIST: u64 = 1024 * 1024;

fn offered_mime(flags: u8, sandboxed: bool) -> Option<&'static str> {
    if flags & 2 != 0 && (sandboxed || flags & 1 == 0) {
        Some(PORTAL)
    } else if flags & 1 != 0 {
        Some(URI_LIST)
    } else {
        None
    }
}

type DropResult = io::Result<(Vec<PathBuf>, (f64, f64))>;

pub(crate) struct Receiver {
    queue: EventQueue<State>,
    state: State,
    // Keep the foreign display alive until both queue and proxies have dropped.
    _display: winit::event_loop::OwnedDisplayHandle,
}

impl Receiver {
    pub(crate) fn new(owner: winit::event_loop::OwnedDisplayHandle) -> Option<Self> {
        let RawDisplayHandle::Wayland(display) = owner.display_handle().ok()?.as_raw() else {
            return None;
        };
        // SAFETY: _display owns the connection and is the last field dropped.
        let backend = unsafe {
            wayland_backend::client::Backend::from_foreign_display(display.display.as_ptr().cast())
        };
        let conn = Connection::from_backend(backend);
        let mut queue = conn.new_event_queue();
        conn.display().get_registry(&queue.handle(), ());
        let mut state = State::default();
        // KWin sends drag offers to the first data device on the seat. Bind
        // before eframe starts its clipboard integration on this same display.
        queue.roundtrip(&mut state).ok()?;
        conn.flush().ok()?;
        Some(Self {
            queue,
            state,
            _display: owner,
        })
    }

    pub(crate) fn poll(&mut self) -> Option<DropResult> {
        self.queue.dispatch_pending(&mut self.state).ok()?;
        let result = self.state.read_transfer();
        let _ = self.queue.flush();
        result
    }
}

#[derive(Default)]
struct State {
    positions: HashMap<u32, (f64, f64)>,
    manager: Option<wl_data_device_manager::WlDataDeviceManager>,
    seats: HashMap<u32, wl_seat::WlSeat>,
    devices: HashMap<u32, wl_data_device::WlDataDevice>,
    entered: HashMap<u32, (wl_data_offer::WlDataOffer, &'static str)>,
    transfers: VecDeque<Transfer>,
    error: Option<io::Error>,
}

struct Transfer {
    pos: (f64, f64),
    offer: wl_data_offer::WlDataOffer,
    receiver: mpsc::Receiver<io::Result<Vec<PathBuf>>>,
}

impl Drop for Transfer {
    fn drop(&mut self) {
        self.offer.destroy();
    }
}

impl State {
    fn read_transfer(&mut self) -> Option<DropResult> {
        if let Some(error) = self.error.take() {
            return Some(Err(error));
        }
        let transfer = self.transfers.front()?;
        let result = match transfer.receiver.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(error) => Err(io::Error::other(error)),
        };
        // 전송을 끝내면 파일 관리자가 포털 키를 회수할 수 있으므로 경로를 먼저 받는다.
        if transfer.offer.version() >= 3 {
            transfer.offer.finish();
        }
        let pos = transfer.pos;
        self.transfers.pop_front();
        Some(result.map(|paths| (paths, pos)))
    }
}

fn read_offer(socket: UnixStream, mime: &str) -> io::Result<Vec<PathBuf>> {
    let mut data = Vec::new();
    socket.take(MAX_LIST + 1).read_to_end(&mut data)?;
    if data.len() as u64 > MAX_LIST {
        return Err(io::Error::other("드롭한 파일 목록이 너무 큽니다"));
    }
    if mime == URI_LIST {
        return local_files(&data);
    }
    let key = std::str::from_utf8(&data)
        .map_err(io::Error::other)?
        .trim_end_matches('\0');
    let bus = zbus::blocking::Connection::session().map_err(io::Error::other)?;
    let options = HashMap::<&str, zbus::zvariant::Value>::new();
    let reply = bus
        .call_method(
            Some("org.freedesktop.portal.Documents"),
            "/org/freedesktop/portal/documents",
            Some("org.freedesktop.portal.FileTransfer"),
            "RetrieveFiles",
            &(key, options),
        )
        .map_err(io::Error::other)?;
    let paths: Vec<String> = reply.body().deserialize().map_err(io::Error::other)?;
    if paths.is_empty() {
        return Err(io::Error::other("포털에서 전송된 파일이 없습니다"));
    }
    Ok(paths.into_iter().map(PathBuf::from).collect())
}

fn local_files(data: &[u8]) -> io::Result<Vec<PathBuf>> {
    let text = std::str::from_utf8(data).map_err(io::Error::other)?;
    let paths: Vec<_> = text
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| url::Url::parse(line).ok())
        .filter(|uri| uri.scheme() == "file")
        .filter_map(|uri| uri.to_file_path().ok())
        .collect();
    if paths.is_empty() {
        Err(io::Error::other(
            "드롭한 항목에서 로컬 파일을 찾을 수 없습니다",
        ))
    } else {
        Ok(paths)
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } => match interface.as_str() {
                "wl_data_device_manager" => {
                    state.manager = Some(registry.bind(name, version.min(3), qh, ()));
                }
                "wl_seat" => {
                    state
                        .seats
                        .insert(name, registry.bind(name, version.min(5), qh, ()));
                }
                _ => return,
            },
            wl_registry::Event::GlobalRemove { name } => {
                if let Some((offer, _)) = state.entered.remove(&name) {
                    offer.destroy();
                }
                if let Some(device) = state.devices.remove(&name)
                    && device.version() >= 2
                {
                    device.release();
                }
                if let Some(seat) = state.seats.remove(&name)
                    && seat.version() >= 5
                {
                    seat.release();
                }
                return;
            }
            _ => return,
        }
        if let Some(manager) = &state.manager {
            for (&name, seat) in &state.seats {
                state
                    .devices
                    .entry(name)
                    .or_insert_with(|| manager.get_data_device(seat, qh, name));
            }
        }
    }
}

delegate_noop!(State: ignore wl_seat::WlSeat);
delegate_noop!(State: ignore wl_data_device_manager::WlDataDeviceManager);

impl Dispatch<wl_data_offer::WlDataOffer, AtomicU8> for State {
    fn event(
        _: &mut Self,
        _: &wl_data_offer::WlDataOffer,
        event: wl_data_offer::Event,
        supports_uri: &AtomicU8,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_data_offer::Event::Offer { mime_type } = event {
            let flag = match mime_type.as_str() {
                URI_LIST => 1,
                PORTAL => 2,
                _ => 0,
            };
            supports_uri.fetch_or(flag, Ordering::Relaxed);
        }
    }
}

impl Dispatch<wl_data_device::WlDataDevice, u32> for State {
    event_created_child!(State, wl_data_device::WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (wl_data_offer::WlDataOffer, AtomicU8::new(0))
    ]);
    fn event(
        state: &mut Self,
        _: &wl_data_device::WlDataDevice,
        event: wl_data_device::Event,
        seat: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_device::Event::Enter {
                serial,
                x,
                y,
                id: Some(offer),
                ..
            } => {
                state.positions.insert(*seat, (x, y));
                let flags = offer
                    .data::<AtomicU8>()
                    .map_or(0, |v| v.load(Ordering::Relaxed));
                let mime = offered_mime(flags, std::env::var_os("FLATPAK_ID").is_some());
                offer.accept(serial, mime.map(str::to_owned));
                if let Some(mime) = mime {
                    if offer.version() >= 3 {
                        offer.set_actions(DndAction::Copy, DndAction::Copy);
                    }
                    state.entered.insert(*seat, (offer, mime));
                } else {
                    offer.destroy();
                }
            }
            wl_data_device::Event::Motion { x, y, .. } => {
                state.positions.insert(*seat, (x, y));
            }
            wl_data_device::Event::Leave => {
                if let Some((offer, _)) = state.entered.remove(seat) {
                    offer.destroy();
                }
            }
            wl_data_device::Event::Drop => {
                if let Some((offer, mime)) = state.entered.remove(seat) {
                    match UnixStream::pair().and_then(|(reader, writer)| {
                        let (send, receive) = mpsc::channel();
                        std::thread::Builder::new()
                            .name("amigo-file-drop".into())
                            .spawn(move || {
                                let _ = send.send(read_offer(reader, mime));
                            })?;
                        offer.receive(mime.into(), writer.as_fd());
                        Ok(receive)
                    }) {
                        Ok(receiver) => state.transfers.push_back(Transfer {
                            offer,
                            receiver,
                            pos: state.positions.get(seat).copied().unwrap_or_default(),
                        }),
                        Err(e) => {
                            offer.destroy();
                            state.error = Some(e);
                        }
                    }
                }
            }
            wl_data_device::Event::Selection { id: Some(offer) } => offer.destroy(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flatpak_prefers_portal_paths_and_native_windows_prefer_file_uris() {
        assert_eq!(offered_mime(3, true), Some(PORTAL));
        assert_eq!(offered_mime(3, false), Some(URI_LIST));
        assert_eq!(offered_mime(1, true), Some(URI_LIST));
        assert_eq!(offered_mime(2, false), Some(PORTAL));
    }

    #[test]
    fn uri_list_keeps_local_files_in_order_and_decodes_paths() {
        let list = "# comment\r\nhttps://localhost/skip\r\nfile:///tmp/%EB%8F%84%20%23.amm\r\nfile:///tmp/second.mid\r\n";
        assert_eq!(
            local_files(list.as_bytes()).unwrap(),
            [
                PathBuf::from("/tmp/도 #.amm"),
                PathBuf::from("/tmp/second.mid")
            ]
        );
        assert!(local_files(b"file://elsewhere/song.amm").is_err());
    }
}
