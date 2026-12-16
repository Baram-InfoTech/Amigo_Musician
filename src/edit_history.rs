//! 악보의 기준점 하나와 부모 시점에 대한 변경분으로 분기 이력을 구성한다.
mod archive;
mod blocks;
use blocks::{Blocks, Span};
mod score;
const CHECKPOINT_EDITS: usize = 1024;
use crate::project::{Patch, Project, Track};
use anyhow::{Context, Result, ensure};
pub(crate) use archive::Companion;
use chrono::{DateTime, Local};
use eframe::egui::{self, Color32, Sense, Stroke, Ui, pos2, vec2};
use score::{Change, Score};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::Arc};

#[derive(Clone, Serialize, Deserialize)]
struct Node {
    parent: Option<usize>,
    preferred_child: Option<usize>,
    #[serde(default)]
    ai: bool,
    lane: usize,
    at: i64,
    label: String,
    delta: Option<Span>,
    checkpoint: Option<usize>,
    #[serde(skip)]
    distance: usize,
    #[serde(skip)]
    assets_from: usize,
    #[serde(skip)]
    slots_from: usize,
    // 악기 편집은 세션 안에서만 복원한다. AMR에는 악기 슬롯 이름만 보관한다.
    #[serde(skip)]
    assets: Option<Arc<Project>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    slots: Option<Arc<Vec<String>>>,
}

#[derive(Serialize, Deserialize)]
struct Edit {
    forward: Vec<Change>,
    undo: Vec<Change>,
}

pub struct History {
    blocks: Blocks,
    long_edges: Vec<usize>,
    nodes: Vec<Node>,
    current: usize,
    lanes: usize,
    cursor: Score,
    rebound: bool,
    pending: Option<(&'static str, Option<usize>)>,
    asset_edit: bool,
    pub saved: Option<usize>,
}

fn assets(p: &Project) -> Arc<Project> {
    let mut base = Project::empty();
    base.version = p.version;
    base.details = p.details.clone();
    base.samples = p.samples.clone();
    base.patches = p.patches.clone();
    base.linked_banks = p.linked_banks.clone();
    Arc::new(base)
}
fn slots(p: &Project) -> Arc<Vec<String>> {
    Arc::new(p.patches.iter().map(|v| v.name.clone()).collect())
}

#[derive(Clone, Copy)]
enum InstrumentSlot {
    Found(usize),
    Missing,
    Ambiguous,
}

/// AMR의 악기 번호를 현재 AMM의 악기에 연결한다. 같은 이름이 여럿이어도 원래 슬롯이 맞으면 우선한다.
fn rebind_tracks(
    tracks: &mut [Track],
    info: &mut crate::project::SongInfo,
    patches: &[Patch],
    saved_names: &[String],
) -> Result<bool> {
    if saved_names
        .iter()
        .map(String::as_str)
        .eq(patches.iter().map(|p| p.name.as_str()))
    {
        return Ok(false);
    }

    let mut by_name = HashMap::with_capacity(patches.len());
    for (index, patch) in patches.iter().enumerate() {
        by_name
            .entry(patch.name.as_str())
            .and_modify(|slot| *slot = InstrumentSlot::Ambiguous)
            .or_insert(InstrumentSlot::Found(index));
    }
    let slots: Vec<_> = saved_names
        .iter()
        .enumerate()
        .map(|(index, name)| {
            if patches.get(index).is_some_and(|patch| patch.name == *name) {
                InstrumentSlot::Found(index)
            } else {
                by_name
                    .get(name.as_str())
                    .copied()
                    .unwrap_or(InstrumentSlot::Missing)
            }
        })
        .collect();

    // 채널이 아직 없는 악기 전용 연주 영역도 같은 악기 슬롯을 따라간다.
    let used = tracks.iter_mut().flat_map(|track| {
        std::iter::once(&mut track.patch).chain(
            track
                .notes
                .iter_mut()
                .filter_map(|note| note.patch.as_mut()),
        )
    });
    for slot in used.chain(info.input_patches()) {
        match slots.get(*slot).context("잘못된 AMR 악기 번호")? {
            InstrumentSlot::Found(index) => *slot = *index,
            InstrumentSlot::Missing => {
                anyhow::bail!("이 시점에 필요한 악기가 없습니다 · {}", saved_names[*slot])
            }
            InstrumentSlot::Ambiguous => {
                anyhow::bail!("같은 이름의 악기가 여러 개입니다 · {}", saved_names[*slot])
            }
        }
    }
    Ok(true)
}

impl History {
    pub fn new(project: &Project) -> Self {
        let cursor = Score::capture(project);
        let mut blocks = Blocks::default();
        let root = blocks.checkpoint(&cursor);
        Self {
            cursor,
            blocks,
            long_edges: vec![],
            nodes: vec![Node {
                parent: None,
                preferred_child: None,
                ai: false,
                lane: 0,
                at: Local::now().timestamp_millis(),
                label: "곡 시작".into(),
                delta: None,
                checkpoint: Some(root),
                distance: 0,
                assets_from: 0,
                slots_from: 0,
                assets: Some(assets(project)),
                slots: Some(slots(project)),
            }],
            current: 0,
            lanes: 1,
            pending: None,
            asset_edit: false,
            rebound: false,
            saved: Some(0),
        }
    }

    pub fn mark_assets(&mut self, label: &'static str) {
        self.asset_edit = true;
        self.mark(label, None);
    }

    pub fn mark(&mut self, label: &'static str, track: Option<usize>) {
        let scope = match self.pending {
            Some((_, previous)) if previous != track => None,
            _ => track,
        };
        self.pending = Some((label, scope));
    }

    pub fn sync_phrases(&mut self, project: &mut Project) -> (bool, bool) {
        if self.pending.is_none() || project.song_info.phrases.is_empty() {
            return (false, false);
        }
        let update = self.cursor.sync_phrases(project);
        if update.0 {
            self.mark("연결 구절 편집", None);
        }
        update
    }
    pub fn finish(&mut self, project: &Project) {
        self.finish_node(project, None);
    }

    // 첫 자식이라도 승인된 시안은 원래 작업선과 다른 열에서 시작한다.
    pub fn finish_ai(&mut self, project: &Project, label: &str) {
        self.mark("AI", None);
        self.finish_node(project, Some(label));
    }

    pub fn recent(&self) -> Vec<serde_json::Value> {
        self.nodes
            .iter()
            .enumerate()
            .rev()
            .take(100)
            .map(|(id, n)| {
                serde_json::json!({"node":id,"parent":n.parent,"lane":n.lane,"ai":n.ai,
                "label":n.label,"time_ms":n.at,"current":self.current==id})
            })
            .collect()
    }

    fn finish_node(&mut self, project: &Project, ai: Option<&str>) {
        let Some((label, scope)) = self.pending.take() else {
            return;
        };
        let changes = self
            .cursor
            .difference(project, if self.rebound { None } else { scope });
        let capture = std::mem::take(&mut self.asset_edit);
        if !capture && !self.rebound && changes.is_empty() {
            return;
        }
        let undo = self
            .cursor
            .apply_with_undo(&changes)
            .expect("현재 악보에서 계산된 변경분");
        let names = (capture || self.rebound).then(|| slots(project));
        self.rebound = false;
        let delta = if changes.is_empty() {
            None
        } else {
            let bytes = serde_json::to_vec(&Edit {
                forward: changes,
                undo,
            })
            .expect("유효한 변경분");
            Some(self.blocks.push(&bytes))
        };
        let parent = &self.nodes[self.current];
        let lane = if ai.is_some() || parent.preferred_child.is_some() {
            self.lanes += 1;
            self.lanes - 1
        } else {
            parent.lane
        };
        let next = self.nodes.len();
        let assets_from = if capture { next } else { parent.assets_from };
        let slots_from = if names.is_some() {
            next
        } else {
            parent.slots_from
        };
        let distance = parent.distance + 1;
        let checkpoint =
            (distance >= CHECKPOINT_EDITS).then(|| self.blocks.checkpoint(&self.cursor));
        if next != self.current + 1 {
            self.long_edges.push(next);
        }
        self.nodes[self.current].preferred_child = Some(next);
        self.nodes.push(Node {
            parent: Some(self.current),
            preferred_child: None,
            lane,
            ai: ai.is_some(),
            label: ai.map_or_else(|| label.into(), |name| format!("AI · {name}")),
            at: Local::now().timestamp_millis(),
            delta,
            checkpoint,
            distance: if checkpoint.is_some() { 0 } else { distance },
            assets_from,
            slots_from,
            assets: capture.then(|| assets(project)),
            slots: names,
        });
        self.current = next;
    }

    pub fn target(&self, redo: bool) -> Option<usize> {
        let node = &self.nodes[self.current];
        if redo {
            node.preferred_child
        } else {
            node.parent
        }
    }

    /// 대상의 가장 가까운 체크포인트부터 변경분을 시간순으로 적용한다.
    fn score_at(blocks: &mut Blocks, nodes: &[Node], index: usize) -> Result<Score> {
        let mut replay = Vec::new();
        let mut id = index;
        let mut score = loop {
            let node = &nodes[id];
            if let Some(block) = node.checkpoint {
                break blocks.score(block)?;
            }
            if let Some(span) = node.delta {
                replay.push(span);
            }
            id = node.parent.context("기준 악보 없음")?;
        };
        for span in replay.into_iter().rev() {
            score.apply(&blocks.read::<Edit>(span)?.forward)?;
        }
        Ok(score)
    }

    fn bind(&self, score: &Score, index: usize) -> Result<(Project, bool)> {
        let node = &self.nodes[index];
        let mut p = (**self.nodes[node.assets_from]
            .assets
            .as_ref()
            .context("악기 없음")?)
        .clone();
        score.install(&mut p);
        let names = self.nodes[node.slots_from]
            .slots
            .as_deref()
            .context("악기 슬롯 없음")?;
        let rebound = rebind_tracks(&mut p.tracks, &mut p.song_info, &p.patches, names)?;
        Ok((p, rebound))
    }

    pub fn restore(&mut self, index: usize) -> Result<Project> {
        ensure!(index < self.nodes.len(), "없는 편집 시점");
        let backward = self.nodes[self.current].parent == Some(index);
        let forward = self.nodes[index].parent == Some(self.current);
        let score = if backward || forward {
            let mut score = self.cursor.clone();
            let node = if backward { self.current } else { index };
            if let Some(span) = self.nodes[node].delta {
                let edit: Edit = self.blocks.read(span)?;
                score.apply(if backward { &edit.undo } else { &edit.forward })?;
            }
            score
        } else {
            Self::score_at(&mut self.blocks, &self.nodes, index)?
        };
        let (project, rebound) = self.bind(&score, index)?;
        project.validate()?;
        self.cursor = score;
        self.rebound = rebound;
        if !backward {
            let mut child = index;
            while let Some(parent) = self.nodes[child].parent {
                self.nodes[parent].preferred_child = Some(child);
                if parent == self.current {
                    break;
                }
                child = parent;
            }
        }
        self.current = index;
        Ok(project)
    }
    pub fn storage_warning(&mut self) -> Option<String> {
        self.blocks.poll();
        self.blocks.warning.take()
    }
    pub fn has_pending_edits(&self) -> bool {
        self.pending.is_some()
    }
    pub fn node_id(&self) -> usize {
        self.current
    }
    pub fn is_saved(&self) -> bool {
        self.saved == Some(self.current)
    }
    pub fn mark_saved(&mut self) {
        self.saved = Some(self.current);
    }

    pub fn graph(&self, ui: &mut Ui) -> Option<usize> {
        let mut picked = None;
        let step = vec2(20., 28.);
        let accent = ui.visuals().selection.stroke.color;
        let line = Stroke::new(1.5, ui.visuals().text_color().gamma_multiply(0.65));
        egui::ScrollArea::both()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let (area, _) = ui.allocate_exact_size(
                    vec2(
                        self.lanes as f32 * step.x + 12.,
                        self.nodes.len() as f32 * step.y,
                    ),
                    Sense::hover(),
                );
                let point = |id: usize| {
                    pos2(
                        area.left() + 12. + self.nodes[id].lane as f32 * step.x,
                        area.top() + (id as f32 + 0.5) * step.y,
                    )
                };
                // 시점이 바뀔 때만 따라가므로 이후에는 과거 기록을 자유롭게 스크롤할 수 있다.
                let focus_id = ui.id().with("history-cursor");
                let previous = ui.data_mut(|data| {
                    let previous = data.get_temp::<usize>(focus_id);
                    data.insert_temp(focus_id, self.current);
                    previous
                });
                if previous != Some(self.current) {
                    ui.scroll_to_rect(
                        egui::Rect::from_center_size(point(self.current), step),
                        None,
                    );
                }
                let painter = ui.painter();
                let first = (((ui.clip_rect().top() - area.top()) / step.y).floor() as usize)
                    .saturating_sub(1)
                    .min(self.nodes.len());
                let end = (((ui.clip_rect().bottom() - area.top()) / step.y).ceil() as usize)
                    .saturating_add(1)
                    .min(self.nodes.len());
                // 인접한 노드의 선은 화면 안에서만 탐색하고 긴 분기선은 화면을 가로지르는 것만 그린다.
                let crossing = self.long_edges.partition_point(|&id| id < end);
                let edges = (first.max(1)..end).chain(
                    self.long_edges[crossing..]
                        .iter()
                        .copied()
                        .filter(|&id| self.nodes[id].parent.is_some_and(|p| p < end)),
                );
                for id in edges {
                    let node = &self.nodes[id];
                    let a = point(node.parent.unwrap());
                    let b = point(id);
                    if b.y < ui.clip_rect().top() || a.y > ui.clip_rect().bottom() {
                        continue;
                    }
                    let bend = pos2(b.x, (a.y + step.y * 0.5).min(b.y));
                    painter.line_segment([a, bend], line);
                    painter.line_segment([bend, b], line);
                }
                for id in first..end {
                    let node = &self.nodes[id];
                    let p = point(id);
                    let rect = egui::Rect::from_center_size(p, step);
                    if !ui.is_rect_visible(rect) {
                        continue;
                    }
                    let response = ui.interact(rect, ui.id().with(id), Sense::click());
                    let label = format!(
                        "{} · {}",
                        DateTime::from_timestamp_millis(node.at)
                            .unwrap_or_default()
                            .with_timezone(&Local)
                            .format("%Y-%m-%d %H:%M:%S"),
                        node.label
                    );
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), &label)
                    });
                    if id == self.current {
                        painter.circle_filled(p, 7., accent);
                        painter.circle_filled(p, 3.5, Color32::WHITE);
                    } else {
                        painter.circle(p, 4.5, ui.visuals().panel_fill, line);
                    }
                    if node.ai {
                        painter.circle_stroke(
                            p,
                            9.,
                            Stroke::new(1.6, Color32::from_rgb(176, 124, 240)),
                        );
                    }
                    if response.on_hover_text(label).clicked() && id != self.current {
                        picked = Some(id);
                    }
                }
            });
        picked
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Note;

    #[test]
    fn rebind_only_requires_unique_names_for_used_displaced_slots() -> Result<()> {
        let mut project = Project::studio();
        project.patches[0].name = "현악".into();
        project.patches[1].name = "현악".into();
        let original = vec!["현악".into(), "빠진 악기".into(), "현악".into()];
        let tracks = &mut project.tracks[..1];
        assert!(rebind_tracks(
            tracks,
            &mut project.song_info,
            &project.patches,
            &original
        )?);
        assert_eq!(tracks[0].patch, 0);

        tracks[0].patch = 2;
        assert!(
            rebind_tracks(tracks, &mut project.song_info, &project.patches, &original)
                .unwrap_err()
                .to_string()
                .contains("여러 개")
        );
        tracks[0].patch = 1;
        assert!(
            rebind_tracks(tracks, &mut project.song_info, &project.patches, &original)
                .unwrap_err()
                .to_string()
                .contains("빠진 악기")
        );
        Ok(())
    }

    #[test]
    fn long_history_retains_sibling_branches_and_mixed_project_edits() {
        let mut p = Project::studio();
        let mut history = History::new(&p);
        for key in 0..80 {
            p.tracks[0].notes.push(Note {
                key,
                at: f64::from(key),
                len: 1.,
                strength: 0.8,
                patch: None,
                pitch_curve: None,
                articulation: None,
            });
            history.mark("음표 추가", Some(0));
            history.finish(&p);
        }
        history.mark_saved();
        for expected in (0..80).rev() {
            let parent = history.target(false).unwrap();
            p = history.restore(parent).unwrap();
            assert_eq!(p.tracks[0].notes.len(), expected);
        }
        assert!(history.target(false).is_none());
        p = history.restore(20).unwrap();
        p.bpm = 91.;
        p.track("복사 대상", 0);
        history.mark("채널 추가", None);
        history.finish(&p);
        let branch = history.current;
        let last = p.tracks.len() - 1;
        p.tracks[last].notes = p.tracks[0].notes.clone();
        history.mark("붙여넣기", Some(last));
        history.finish(&p);
        let tip = history.current;
        let old = history.restore(80).unwrap();
        assert_eq!(old.tracks[0].notes.len(), 80);
        assert!(history.is_saved());
        let new = history.restore(tip).unwrap();
        assert_eq!(new.bpm, 91.);
        assert_eq!(new.tracks[last].notes.len(), 20);
        assert!(!history.is_saved());
        history.restore(20).unwrap();
        assert_eq!(history.target(true), Some(branch));
        assert_ne!(history.nodes[21].lane, history.nodes[branch].lane);
    }
}
