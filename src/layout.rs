use crate::ui_theme::{self, Palette};
use eframe::egui::{self, Id, Rect, Ui, UiBuilder};
use egui_dock::{DockState, Node, NodeIndex, TabViewer, Tree};
use serde::{Deserialize, Serialize};
// 표시 순서와 내부 번호를 분리해 저장된 도킹 배치의 번호를 유지한다.
pub const VOCAL_MODE: usize = 9;
pub const LIBRARY_MODE: usize = 10;
pub const LIVE_MODE: usize = 8;
pub const ARRANGE_MODE: usize = 7;
pub const MIX_MODE: usize = 6;
pub const MIX_WORKSPACE: usize = 7;
pub const SONG_MODE: usize = 5;
pub const SONG_WORKSPACE: usize = 6;
pub const SCORE_MODE: usize = 3;
pub const SCORE_WORKSPACE: usize = 5;
pub const SPACE_MODE: usize = 4;
pub const SPACE_WORKSPACE: usize = 4;
#[derive(Clone, Copy, Debug, Hash, PartialEq, Serialize, Deserialize)]
pub enum Panel {
    Tracks,
    Wave,
    Instrument,
    Timeline,
    Inputs,
    Notes,
    Control,
    OutputWave,
    Spatial,
    Score,
    SongInfo,
    Lyrics,
    History,
    Mixer,
    Metronome,
}
impl Panel {
    pub const ALL: [Self; 15] = [
        Self::Tracks,
        Self::Wave,
        Self::Instrument,
        Self::Timeline,
        Self::Inputs,
        Self::Notes,
        Self::Control,
        Self::OutputWave,
        Self::Metronome,
        Self::Lyrics,
        Self::History,
        Self::Mixer,
        Self::Spatial,
        Self::Score,
        Self::SongInfo,
    ];
    pub fn available(self, mode: usize) -> bool {
        // 메트로놈은 곡이나 선택한 악기에 종속되지 않아 모든 도킹 배치에 추가할 수 있다.
        if mode >= ARRANGE_MODE {
            return false;
        }
        if self == Self::Metronome {
            return true;
        }
        match mode {
            MIX_MODE => self == Self::Mixer,
            SONG_MODE => self == Self::SongInfo,
            SCORE_MODE => self == Self::Score,
            SPACE_MODE => matches!(
                self,
                Self::Spatial | Self::Tracks | Self::Instrument | Self::OutputWave | Self::Inputs
            ),
            _ => match self {
                Self::Mixer | Self::SongInfo | Self::Score | Self::Spatial => false,
                Self::History | Self::OutputWave => mode == 2,
                _ => true,
            },
        }
    }
    pub fn name(self, mode: usize) -> &'static str {
        match self {
            Self::Tracks if mode == 0 => "악기 목록",
            Self::Tracks => "채널 목록",
            Self::Wave => "파형",
            Self::Instrument => "악기 연주면",
            Self::Timeline => "타임라인",
            Self::Inputs => "입력 장치",
            Self::Notes => "음표 편집",
            Self::Control => "곡 제어",
            Self::SongInfo => "앨범 정보",
            Self::Score => "파트 악보",
            Self::Spatial => "채널 공간 배치",
            Self::OutputWave => "출력 파형",
            Self::Mixer => "믹서",
            Self::Metronome => "메트로놈",
            Self::History => "편집 기록",
            Self::Lyrics => "가사",
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct View {
    pub id: u64,
    pub kind: Panel,
    pub zoom: f32,
    pub offset: f32,
    pub pinned: Option<usize>,
    // 서로 다른 음원을 고정한 파형 패널들이 매 프레임 서로의 캐시를 버리지 않도록 한다.
    #[serde(skip)]
    pub wave_cache: crate::display_cache::Wave,
    // 선택과 확대는 각 파형 탭에만 속한다. 도킹 배치 파일에 음원별 상태를 저장하지 않는다.
    #[serde(skip)]
    pub(crate) wave_editor: Option<Box<crate::wave_tools::Editor>>,
}
impl View {
    pub fn new(kind: Panel) -> Self {
        Self {
            id: rand::random(),
            kind,
            zoom: 1.,
            offset: 0.,
            pinned: None,
            wave_cache: Default::default(),
            wave_editor: None,
        }
    }
}
pub fn defaults(mode: usize) -> DockState<View> {
    use Panel::*;
    if mode == MIX_WORKSPACE {
        return DockState::new(vec![View::new(Mixer)]);
    }
    if mode == SONG_WORKSPACE {
        return DockState::new(vec![View::new(SongInfo)]);
    }
    if mode == SCORE_WORKSPACE {
        return DockState::new(vec![View::new(Score)]);
    }
    if mode == SPACE_WORKSPACE {
        let mut dock = DockState::new(vec![View::new(Spatial)]);
        dock.main_surface_mut()
            .split_left(NodeIndex::root(), 0.27, vec![View::new(Tracks)]);
        return dock;
    }
    let main = if mode == 0 { Wave } else { Timeline };
    let mut d = DockState::new(vec![View::new(main)]);
    let [center, _] = d.main_surface_mut().split_left(
        NodeIndex::root(),
        0.20,
        vec![View::new(Tracks), View::new(Inputs)],
    );
    let [_, bottom] = d.main_surface_mut().split_below(
        center,
        if mode == 0 {
            0.63
        } else if mode == 3 {
            0.64
        } else {
            0.70
        },
        if mode == 3 {
            vec![View::new(Notes), View::new(Control)]
        } else {
            vec![View::new(Instrument), View::new(Control)]
        },
    );
    if mode == 3 {
        d.main_surface_mut()
            .split_right(bottom, 0.55, vec![View::new(OutputWave)]);
        add_record_lyrics(&mut d);
        add_history(&mut d);
    }
    d
}

fn add_history(dock: &mut DockState<View>) {
    if dock.find_tab_from(|v| v.kind == Panel::History).is_some() {
        return;
    }
    let tab = View::new(Panel::History);
    if dock
        .main_surface()
        .root_node()
        .is_some_and(|n| !n.is_empty())
    {
        dock.main_surface_mut()
            .split_right(NodeIndex::root(), 0.87, vec![tab]);
    } else {
        dock.push_to_first_leaf(tab);
    }
}

fn add_record_lyrics(dock: &mut DockState<View>) {
    if dock.find_tab_from(|v| v.kind == Panel::Lyrics).is_some() {
        return;
    }
    let tab = View::new(Panel::Lyrics);
    if let Some(wave) = dock.find_tab_from(|v| v.kind == Panel::OutputWave) {
        dock[wave.surface].split_below(wave.node, 0.55, vec![tab]);
    } else if dock
        .main_surface()
        .root_node()
        .is_some_and(|node| !node.is_empty())
    {
        dock.main_surface_mut()
            .split_below(NodeIndex::root(), 0.84, vec![tab]);
    } else {
        dock.push_to_first_leaf(tab);
    }
}
/// Render the same tree with immutable dividers while live; only tab selection and view state can change.
pub fn fixed(
    ui: &mut Ui,
    tree: &mut Tree<View>,
    index: NodeIndex,
    rect: Rect,
    assigned: bool,
    viewer: &mut impl TabViewer<Tab = View>,
) {
    if !rect.is_positive() {
        return;
    }
    match &mut tree[index] {
        Node::Empty => {}
        Node::Leaf(l) => {
            let p = Palette::of(ui);
            let card = rect.shrink(2.);
            let side_title = card.height() < 100.
                && card.width() >= 120.
                && l.tabs.len() == 1
                && matches!(
                    l.tabs[0].kind,
                    Panel::Lyrics | Panel::OutputWave | Panel::Metronome
                );
            ui.painter().rect(
                card,
                ui_theme::RADIUS,
                p.surface,
                (1., p.line),
                egui::StrokeKind::Inside,
            );
            let timeline = l.tabs.len() == 1 && l.tabs[0].kind == Panel::Timeline;
            let content = card.shrink(if timeline {
                4.
            } else if side_title || card.width() < 170. {
                5.
            } else {
                ui_theme::PAD as f32
            });
            if !content.is_positive() {
                return;
            }
            let mut child = ui.new_child(UiBuilder::new().id_salt(index.0).max_rect(content));
            child.set_clip_rect(content.intersect(ui.clip_rect()));
            // 낮은 창에서는 제목을 옆에 두어 파형과 두 줄 가사에 세로 공간을 돌려준다.
            let body_rect = if timeline {
                // 배치 선택 도구가 패널 제목을 겸한다.
                content
            } else if side_title {
                child.spacing_mut().item_spacing.y = 2.;
                let title = child.selectable_label(true, viewer.title(&mut l.tabs[0]).small());
                Rect::from_min_max(
                    egui::pos2(title.rect.right() + 5., content.top()),
                    content.max,
                )
            } else {
                child.horizontal_wrapped(|ui| {
                    for (i, t) in l.tabs.iter_mut().enumerate() {
                        if ui
                            .selectable_label(l.active.0 == i, viewer.title(t))
                            .clicked()
                        {
                            l.active.0 = i
                        }
                    }
                });
                child.separator();
                child.available_rect_before_wrap()
            };
            if let Some(t) = l.tabs.get_mut(l.active.0) {
                let mut body =
                    child.new_child(UiBuilder::new().id_salt(Id::new(t.id)).max_rect(body_rect));
                body.set_clip_rect(body.max_rect().intersect(child.clip_rect()));
                // 박자판은 패널 전체에 맞춰 그리므로 스크롤 영역으로 확장하지 않는다.
                if t.kind == Panel::Metronome {
                    viewer.ui(&mut body, t);
                    return;
                }
                // 편집 도구가 기존 파형 설정의 세로 스크롤 위치를 이어받지 않게 한다.
                let scroll = egui::ScrollArea::vertical();
                let scroll = if t.wave_editor.is_some() {
                    scroll.id_salt((t.id, "wave-edit"))
                } else {
                    scroll.id_salt(t.id)
                };
                scroll
                    .auto_shrink([false, false])
                    .show(&mut body, |ui| viewer.ui(ui, t));
            }
        }
        node => {
            let (horizontal, f) = match node {
                Node::Horizontal(s) => (true, s.fraction),
                Node::Vertical(s) => (false, s.fraction),
                _ => unreachable!(),
            };
            let (mut a, mut b) = (rect, rect);
            if horizontal {
                let x = rect.left() + rect.width() * f;
                a.max.x = x - 2.;
                b.min.x = x + 2.;
            } else {
                let mut y = rect.top() + rect.height() * f;
                // 작은 창에서도 기본 피아노와 폰 패드를 함께 보여 준다.
                // 저장된 분할 비율은 유지하고, 위쪽 패널의 절반 이상은 남겨 둔다.
                if let Node::Leaf(lower) = &tree[index.right()]
                    && lower
                        .tabs
                        .get(lower.active.0)
                        .is_some_and(|t| t.kind == Panel::Instrument)
                {
                    let minimum = if assigned { 216.0_f32 } else { 121. };
                    y = y.min(rect.bottom() - minimum.min(rect.height() * 0.5));
                }
                a.max.y = y - 2.;
                b.min.y = y + 2.;
            };
            fixed(ui, tree, index.left(), a, assigned, viewer);
            fixed(ui, tree, index.right(), b, assigned, viewer);
        }
    }
}
