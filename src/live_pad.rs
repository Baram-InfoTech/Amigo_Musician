//! 악기 연결마다 작은 명령 큐와 마지막 화면 한 장만 유지한다.
//! 재연결은 배정만 이어받는다. 끊기기 전 누른 버튼은 새 연결에서 재생하지 않는다.
use crate::{app::Studio, i18n::tr, instrument_surface::LivePress};
use eframe::egui::{self, Ui};
use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const FRESH: Duration = Duration::from_secs(1);
const DELAY: Duration = Duration::from_millis(350);
const FRAME_LIMIT: usize = 120_000;

#[derive(Clone, Copy, Default, PartialEq)]
enum Access {
    #[default]
    Disabled,
    All,
    Track(usize),
}
type Cell = (usize, usize, String, u32);
#[derive(Default)]
struct Board {
    levels: Vec<u8>,
    tracks: Vec<String>,
    scenes: Vec<String>,
    cells: Vec<Cell>,
    revision: u32,
    beat: f64,
    bpm: f64,
}

impl Board {
    fn permits(&self, access: Access, p: LivePress) -> bool {
        if access == Access::Disabled
            || p.revision != self.revision
            || matches!(access, Access::Track(t) if p.track != Some(t))
            || p.scene.is_some_and(|s| s >= self.scenes.len())
            || p.track.is_some_and(|t| t >= self.tracks.len())
        {
            return false;
        }
        match (p.scene, p.track) {
            (Some(s), Some(t)) => self.cells.iter().any(|c| c.0 == s && c.1 == t),
            _ => true,
        }
    }

    // 직렬화와 소켓 쓰기는 사용자 인터페이스·오디오 스레드 밖에서 실행한다.
    fn frame(&self, access: Access) -> String {
        if access == Access::Disabled {
            return "null".into();
        }
        let include = |t| access == Access::All || access == Access::Track(t);
        let tracks: Vec<_> = self
            .tracks
            .iter()
            .enumerate()
            .filter(|(t, _)| include(*t))
            .map(|(t, name)| (t, name, self.levels[t]))
            .collect();
        let cells: Vec<_> = self.cells.iter().filter(|c| include(c.1)).collect();
        let message = serde_json::json!({
            "revision": self.revision, "beat": self.beat, "bpm": self.bpm,
            "all": access == Access::All, "scenes":self.scenes, "tracks":tracks, "cells":cells,
        })
        .to_string();
        if message.len() > FRAME_LIMIT {
            "false".into()
        } else {
            message
        }
    }
}

#[derive(Default)]
struct Mailbox {
    board: Option<(Instant, Access, Arc<Board>)>,
    presses: VecDeque<(Instant, LivePress)>,
}
#[derive(Clone)]
pub(crate) struct Peer {
    pub id: u64,
    mailbox: Arc<Mutex<Mailbox>>,
}

impl Peer {
    pub fn new(previous: Option<u64>) -> Self {
        Self {
            id: previous.unwrap_or_else(rand::random),
            mailbox: Default::default(),
        }
    }

    pub fn frame(&self) -> String {
        let view = self.mailbox.lock().unwrap().board.clone();
        match view {
            Some((stamp, scope, board)) if stamp.elapsed() < FRESH => board.frame(scope),
            _ => "null".into(),
        }
    }

    pub fn press(&self, press: LivePress) {
        let mut m = self.mailbox.lock().unwrap();
        if m.presses.len() < 32
            && m.board.as_ref().is_some_and(|(at, scope, board)| {
                at.elapsed() < FRESH && board.permits(*scope, press)
            })
        {
            m.presses.push_back((Instant::now(), press));
        }
    }

    fn sync(
        &self,
        published: Option<Instant>,
        board: &Arc<Board>,
        scope: Access,
        out: &mut Vec<(Instant, LivePress)>,
    ) {
        let mut m = self.mailbox.lock().unwrap();
        m.board = published
            .filter(|t| t.elapsed() < FRESH && scope != Access::Disabled)
            .map(|at| (at, scope, board.clone()));
        if m.board.is_some() {
            // 배정·곡이 바뀌는 순간 또는 UI가 오래 멈춘 경우 이전 명령을 실행하지 않는다.
            out.extend(
                m.presses
                    .drain(..)
                    .filter(|(stamp, p)| stamp.elapsed() < DELAY && board.permits(scope, *p)),
            );
        } else {
            m.presses.clear();
        }
    }
}

#[derive(Default)]
pub(crate) struct State {
    board: Arc<Board>,
    published: Option<Instant>,
    access: HashMap<u64, Access>,
}

impl State {
    // 아직 제어를 허용하지 않은 폰도 배정 목록에 쓸 채널 정보가 필요하다.
    pub(crate) fn has_peers(&self) -> bool {
        !self.access.is_empty()
    }
}

pub(crate) fn publish(
    app: &mut Studio,
    tracks: Vec<String>,
    scenes: Vec<String>,
    cells: Vec<Cell>,
    beat: f64,
    bpm: f64,
) {
    let state = &mut app.live_pad;
    let old = &state.board;
    // 화면에서 색/상태만 바뀌어도 동시에 눌린 다른 폰의 명령은 유효하다.
    let same = old.tracks == tracks
        && old.scenes == scenes
        && old
            .cells
            .iter()
            .map(|c| (c.0, c.1, &c.2))
            .eq(cells.iter().map(|c| (c.0, c.1, &c.2)));
    let revision = if same { old.revision } else { rand::random() };
    if old.tracks != tracks {
        // 채널 순서 변경으로 새 악기를 잘못 제어하지 않도록 제한 배정을 해제한다.
        state.access.retain(|_, a| *a == Access::All);
    }
    let levels = (0..tracks.len())
        .map(|t| (app.live.gain(t) * 100.).round() as u8)
        .collect();
    state.board = Arc::new(Board {
        levels,
        tracks,
        scenes,
        cells,
        revision,
        beat,
        bpm,
    });
    state.published = Some(Instant::now());
}

pub(crate) fn update(app: &mut Studio) {
    let Some(server) = &app.server else {
        app.live_pad.published = None;
        app.live_pad.access.clear();
        return;
    };
    let peers = server.pairing.pads();
    let state = &mut app.live_pad;
    if app.mode != crate::layout::LIVE_MODE {
        state.published = None;
    }
    if peers.is_empty() {
        state.published = None;
        state.access.clear();
        return;
    }
    let mut commands = Vec::new();
    state
        .access
        .retain(|id, _| peers.iter().any(|(_, p)| p.id == *id));
    for (_, peer) in peers {
        let scope = state.access.get(&peer.id).copied().unwrap_or_default();
        peer.sync(state.published, &state.board, scope, &mut commands);
    }
    commands.sort_by_key(|(stamp, _)| *stamp);
    for (_, p) in commands {
        if let (Some(level), Some(track)) = (p.volume, p.track) {
            crate::live::pad_volume(app, track, f32::from(level) / 100.);
        } else {
            crate::live::pad(app, p.scene, p.track);
        }
    }
}

pub(crate) fn ui(app: &mut Studio, ui: &mut Ui) {
    let Some(server) = &app.server else { return };
    let mut peers = server.pairing.pads();
    peers.retain(|(name, _)| app.routes.contains_key(name));
    if peers.is_empty() {
        return;
    }
    peers.sort_by_key(|(name, _)| app.routes[name]);
    ui.label(tr("라이브 패드"));
    let board = app.live_pad.board.clone();
    for (name, peer) in peers {
        let device = app.routes[&name];
        let label = app.device_title(device, &name);
        let hint = app
            .destinations(device)
            .first()
            .map(|d| d.0)
            .filter(|&t| t < board.tracks.len());
        let access = app.live_pad.access.entry(peer.id).or_default();
        ui.horizontal_wrapped(|ui| {
            let session = name.split(" · ").next().unwrap_or_default();
            ui.label(format!("{label} · {session}"));
            let title = |a| match a {
                Access::Disabled => tr("해제").to_string(),
                Access::All => tr("모든 채널").to_string(),
                Access::Track(t) => format!("{:02} · {}", t + 1, board.tracks[t]),
            };
            egui::ComboBox::from_id_salt(("live-access", peer.id))
                .selected_text(title(*access))
                .width(ui.available_width().min(180.))
                .show_ui(ui, |ui| {
                    for a in [Access::Disabled, Access::All]
                        .into_iter()
                        .chain((0..board.tracks.len()).map(Access::Track))
                    {
                        ui.selectable_value(access, a, title(a));
                    }
                })
                .response
                .on_hover_text(tr("패드 제어 허용"));
            if let Some(t) = hint
                && ui
                    .button(tr("자동 선택"))
                    .on_hover_text(title(Access::Track(t)))
                    .clicked()
            {
                *access = Access::Track(t);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn board(revision: u32) -> Arc<Board> {
        Arc::new(Board {
            tracks: vec!["Piano".into(), "Bass".into()],
            levels: vec![80, 55],
            scenes: vec!["A".into(), "B".into()],
            cells: vec![(0, 0, "Keys".into(), 2), (1, 1, "Low".into(), 1)],
            revision,
            beat: 2.,
            bpm: 100.,
        })
    }
    #[test]
    fn grants_filter_and_revalidate_queued_launches() {
        let (a, b) = (Peer::new(None), Peer::new(None));
        let mut out = Vec::new();
        let board = board(13);
        let now = Some(Instant::now());
        assert_eq!(a.frame(), "null");
        a.sync(now, &board, Access::Track(1), &mut out);
        b.sync(now, &board, Access::All, &mut out);
        assert!(!a.frame().contains("Piano"));
        assert!(b.frame().contains("Piano"));
        for line in [
            "LIVE 12 1 1",
            "LIVE 13 0 1",
            "LIVE 13 1 -",
            "LIVE 13 - -",
            "LIVE 13 GAIN 0 40",
            "LIVE 13 - 2",
        ] {
            a.press(LivePress::parse(line).unwrap());
        }
        a.press(LivePress::parse("LIVE 13 1 1").unwrap());
        a.press(LivePress::parse("LIVE 13 GAIN 1 0").unwrap());
        b.press(LivePress::parse("LIVE 13 - -").unwrap());
        a.sync(now, &board, Access::Track(1), &mut out);
        b.sync(now, &board, Access::All, &mut out);
        assert_eq!(out.len(), 3);
        assert_eq!(out[1].1.volume, Some(0));
        b.press(LivePress::parse("LIVE 13 - -").unwrap());
        a.press(LivePress::parse("LIVE 13 1 1").unwrap());
        a.sync(now, &board, Access::Disabled, &mut out);
        b.sync(now, &self::board(14), Access::All, &mut out);
        assert_eq!(out.len(), 3);
        b.sync(None, &board, Access::All, &mut out);
        assert_eq!(b.frame(), "null");
    }
    #[test]
    fn resume_keeps_only_assignment() {
        let grants = crate::pairing::Pairing::default();
        let (token, _) = grants.connect("a", "Phone 1", None).unwrap();
        let old = grants.pad("a", "Phone 1").unwrap();
        old.sync(
            Some(Instant::now()),
            &board(4),
            Access::All,
            &mut Vec::new(),
        );
        old.press(LivePress::parse("LIVE 4 - -").unwrap());
        let _ = grants.connect("a", "Phone 2", Some(&token)).unwrap();
        assert!(grants.pad("a", "Phone 1").is_none());
        let new = grants.pad("a", "Phone 2").unwrap();
        assert_eq!(old.id, new.id);
        assert_eq!(new.frame(), "null");
        let mut out = Vec::new();
        new.sync(Some(Instant::now()), &board(4), Access::All, &mut out);
        assert!(out.is_empty());
        grants.disconnect("a");
        grants.connect("a", "Phone 3", None).unwrap();
        assert_ne!(grants.pad("a", "Phone 3").unwrap().id, new.id);
    }
}
