//! AMR에는 악보와 악기 참조만 기록한다. 음원과 악기의 실제 설정은 AMM이 제공한다.
use crate::project::{Action, Control, Note, Project, SongInfo, Track};
use amm_runtime::tracker::Articulation;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Score {
    title: String,
    info: SongInfo,
    bpm: f64,
    end: Option<f64>,
    muted: bool,
    controls: Vec<Control>,
    tracks: Vec<Track>,
}

fn channel_settings(t: &Track) -> Track {
    Track {
        name: t.name.clone(),
        patch: t.patch,
        notes: Vec::new(),
        mute: t.mute,
        volume: t.volume,
        solo: t.solo,
        use_channel_patch: t.use_channel_patch,
        position: t.position,
        effects: t.effects,
        ensemble: t.ensemble,
    }
}

impl Score {
    pub fn capture(p: &Project) -> Self {
        Self {
            title: p.title.clone(),
            info: p.song_info.clone(),
            bpm: p.bpm,
            end: p.tracker_end,
            muted: p.mute_all_channels,
            controls: p.controls.clone(),
            tracks: p.tracks.clone(),
        }
    }

    pub fn install(&self, p: &mut Project) {
        p.title.clone_from(&self.title);
        p.song_info.clone_from(&self.info);
        p.bpm = self.bpm;
        p.tracker_end = self.end;
        p.mute_all_channels = self.muted;
        p.controls.clone_from(&self.controls);
        p.tracks.clone_from(&self.tracks);
    }

    pub fn sync_phrases(&self, p: &mut Project) -> (bool, bool) {
        crate::project::phrases::sync(p, &self.tracks, &self.info.phrases)
    }
    pub fn difference(&self, p: &Project, scope: Option<usize>) -> Vec<Change> {
        let mut changes = Vec::new();
        if let Some(i) = scope
            && let (Some(old), Some(new)) = (self.tracks.get(i), p.tracks.get(i))
        {
            note_changes(&mut changes, i, &old.notes, &new.notes);
            return changes;
        }
        if self.title != p.title {
            changes.push(Change::Title(p.title.clone()));
        }
        let info = &p.song_info;
        if let Some(diff) = list_diff(&self.info.input_zones, &info.input_zones) {
            changes.push(Change::InputZones(diff));
        }
        if self.info.scenes != info.scenes {
            changes.push(Change::Scenes(info.scenes.clone()));
        }
        if self.info.phrases != info.phrases {
            changes.push(Change::Phrases(info.phrases.clone()));
        }
        if self.info.console != info.console {
            changes.push(Change::Console(Box::new(info.console.clone())));
        }
        if self.info.master_effects != info.master_effects {
            changes.push(Change::MasterEffects(info.master_effects));
        }
        if self.info.composer != info.composer {
            changes.push(Change::Composer(info.composer.clone()));
        }
        if self.info.description != info.description {
            changes.push(Change::Description(info.description.clone()));
        }
        if self.info.lyrics != info.lyrics {
            changes.push(Change::Lyrics(info.lyrics.clone()));
        }
        if self.info.cover_png != info.cover_png {
            changes.push(Change::Cover(info.cover_png.clone()));
        }
        if let Some(diff) = list_diff(&self.info.initial_controls, &info.initial_controls) {
            changes.push(Change::InitialControls(diff));
        }
        if self.bpm != p.bpm {
            changes.push(Change::Tempo(p.bpm));
        }
        if self.end != p.tracker_end {
            changes.push(Change::End(p.tracker_end));
        }
        if self.muted != p.mute_all_channels {
            changes.push(Change::Mute(p.mute_all_channels));
        }
        if let Some(diff) = list_diff(&self.controls, &p.controls) {
            changes.push(Change::Controls(diff));
        }
        if self.tracks.len() > p.tracks.len() {
            changes.push(Change::Truncate(p.tracks.len()));
        }
        for (i, t) in p.tracks.iter().enumerate() {
            let old = self.tracks.get(i);
            let new_settings = channel_settings(t);
            if old.is_none_or(|t| channel_settings(t) != new_settings) {
                changes.push(Change::Channel(i, new_settings));
            }
            note_changes(
                &mut changes,
                i,
                old.map_or(&[], |t| t.notes.as_slice()),
                &t.notes,
            );
        }
        changes
    }

    /// 여러 변경의 역연산은 적용 순서의 역순이다. 삭제된 음표만 역연산에 보존한다.
    pub fn apply_with_undo(&mut self, changes: &[Change]) -> Result<Vec<Change>> {
        let mut undo = Vec::new();
        for change in changes {
            let reverse = match change {
                Change::Title(_) => Change::Title(self.title.clone()),
                Change::Scenes(_) => Change::Scenes(self.info.scenes.clone()),
                Change::Phrases(_) => Change::Phrases(self.info.phrases.clone()),
                Change::Console(_) => Change::Console(Box::new(self.info.console.clone())),
                Change::MasterEffects(_) => Change::MasterEffects(self.info.master_effects),
                Change::Composer(_) => Change::Composer(self.info.composer.clone()),
                Change::Description(_) => Change::Description(self.info.description.clone()),
                Change::Lyrics(_) => Change::Lyrics(self.info.lyrics.clone()),
                Change::Cover(_) => Change::Cover(self.info.cover_png.clone()),
                Change::InputZones(v) => Change::InputZones(v.inverse(&self.info.input_zones)?),
                Change::InitialControls(v) => {
                    Change::InitialControls(v.inverse(&self.info.initial_controls)?)
                }
                Change::Tempo(_) => Change::Tempo(self.bpm),
                Change::End(_) => Change::End(self.end),
                Change::Mute(_) => Change::Mute(self.muted),
                Change::Controls(v) => Change::Controls(v.inverse(&self.controls)?),
                Change::Truncate(n) => {
                    for (i, t) in self.tracks.iter().enumerate().skip(*n).rev() {
                        let mut t = t.clone();
                        let notes = std::mem::take(&mut t.notes);
                        undo.push(Change::Splice {
                            channel: i,
                            index: 0,
                            remove: 0,
                            insert: notes,
                        });
                        undo.push(Change::Channel(i, t));
                    }
                    self.apply(std::slice::from_ref(change))?;
                    continue;
                }
                Change::Channel(i, _) => {
                    if let Some(t) = self.tracks.get(*i) {
                        Change::Channel(*i, channel_settings(t))
                    } else {
                        Change::Truncate(self.tracks.len())
                    }
                }
                Change::Splice {
                    channel,
                    index,
                    remove,
                    insert,
                } => {
                    let notes = &self.tracks.get(*channel).context("채널 없음")?.notes;
                    let end = index.checked_add(*remove).context("음표 범위 초과")?;
                    Change::Splice {
                        channel: *channel,
                        index: *index,
                        remove: insert.len(),
                        insert: notes.get(*index..end).context("음표 범위 오류")?.to_vec(),
                    }
                }
                Change::Note {
                    channel,
                    index,
                    fields,
                } => {
                    let note = self
                        .tracks
                        .get(*channel)
                        .and_then(|t| t.notes.get(*index))
                        .context("음표 위치 오류")?;
                    Change::Note {
                        channel: *channel,
                        index: *index,
                        fields: fields
                            .iter()
                            .map(|f| match f {
                                Field::Beat(_) => Field::Beat(note.at),
                                Field::Length(_) => Field::Length(note.len),
                                Field::Key(_) => Field::Key(note.key),
                                Field::Strength(_) => Field::Strength(note.strength),
                                Field::PitchCurve(_) => Field::PitchCurve(note.pitch_curve.clone()),
                                Field::Patch(_) => Field::Patch(note.patch),
                                Field::Articulation(_) => {
                                    Field::Articulation(note.articulation.clone().map(Box::new))
                                }
                            })
                            .collect(),
                    }
                }
            };
            undo.push(reverse);
            self.apply(std::slice::from_ref(change))?;
        }
        undo.reverse();
        Ok(undo)
    }

    pub fn apply(&mut self, changes: &[Change]) -> Result<()> {
        for change in changes {
            match change {
                Change::Title(v) => self.title.clone_from(v),
                Change::Scenes(v) => self.info.scenes = v.clone(),
                Change::Phrases(v) => self.info.phrases = v.clone(),
                Change::Console(v) => self.info.console.clone_from(v),
                Change::MasterEffects(v) => self.info.master_effects = *v,
                Change::Composer(v) => self.info.composer.clone_from(v),
                Change::Description(v) => self.info.description.clone_from(v),
                Change::Lyrics(v) => self.info.lyrics.clone_from(v),
                Change::Cover(v) => self.info.cover_png.clone_from(v),
                Change::InputZones(v) => v.apply(&mut self.info.input_zones)?,
                Change::InitialControls(v) => v.apply(&mut self.info.initial_controls)?,
                Change::Tempo(v) => self.bpm = *v,
                Change::End(v) => self.end = *v,
                Change::Mute(v) => self.muted = *v,
                Change::Controls(v) => v.apply(&mut self.controls)?,
                Change::Truncate(n) => {
                    ensure!(*n <= self.tracks.len(), "잘못된 채널 개수");
                    self.tracks.truncate(*n);
                }
                Change::Channel(i, t) => {
                    ensure!(
                        t.notes.is_empty() && *i <= self.tracks.len(),
                        "잘못된 채널 설정"
                    );
                    let mut channel = t.clone();
                    if let Some(old) = self.tracks.get_mut(*i) {
                        channel.notes = std::mem::take(&mut old.notes);
                        *old = channel;
                    } else {
                        self.tracks.push(channel);
                    }
                }
                Change::Splice {
                    channel,
                    index,
                    remove,
                    insert,
                } => {
                    let notes = &mut self.tracks.get_mut(*channel).context("채널 없음")?.notes;
                    ensure!(
                        *index <= notes.len() && *remove <= notes.len() - *index,
                        "음표 범위 오류"
                    );
                    notes.splice(*index..*index + *remove, insert.iter().cloned());
                }
                Change::Note {
                    channel,
                    index,
                    fields,
                } => {
                    let note = self
                        .tracks
                        .get_mut(*channel)
                        .and_then(|t| t.notes.get_mut(*index))
                        .context("음표 위치 오류")?;
                    for field in fields {
                        match field {
                            Field::Beat(v) => note.at = *v,
                            Field::Length(v) => note.len = *v,
                            Field::Key(v) => note.key = *v,
                            Field::Strength(v) => note.strength = *v,
                            Field::PitchCurve(v) => note.pitch_curve = v.clone(),
                            Field::Patch(v) => note.patch = *v,
                            Field::Articulation(v) => note.articulation = v.as_deref().cloned(),
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
pub(super) struct ListEdit<T> {
    index: usize,
    remove: usize,
    insert: Vec<T>,
}
impl<T: Clone> ListEdit<T> {
    fn inverse(&self, list: &[T]) -> Result<Self> {
        let end = self
            .index
            .checked_add(self.remove)
            .context("목록 범위 초과")?;
        Ok(Self {
            index: self.index,
            remove: self.insert.len(),
            insert: list
                .get(self.index..end)
                .context("목록 범위 오류")?
                .to_vec(),
        })
    }
    fn apply(&self, list: &mut Vec<T>) -> Result<()> {
        ensure!(
            self.index <= list.len() && self.remove <= list.len() - self.index,
            "목록 범위 오류"
        );
        list.splice(
            self.index..self.index + self.remove,
            self.insert.iter().cloned(),
        );
        Ok(())
    }
}
/// 양끝에서 일치하는 항목은 이력에 넣지 않는다. 시작 인덱스는 원래 목록 기준이다.
fn changed_window<'a, 'b, T: PartialEq>(old: &'a [T], new: &'b [T]) -> (usize, &'a [T], &'b [T]) {
    let start = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let (old, new) = (&old[start..], &new[start..]);
    let shared_end = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    (
        start,
        &old[..old.len() - shared_end],
        &new[..new.len() - shared_end],
    )
}

fn list_diff<T: PartialEq + Clone>(old: &[T], new: &[T]) -> Option<ListEdit<T>> {
    let (index, removed, inserted) = changed_window(old, new);
    if removed.is_empty() && inserted.is_empty() {
        return None;
    }
    Some(ListEdit {
        index,
        remove: removed.len(),
        insert: inserted.to_vec(),
    })
}

#[derive(Serialize, Deserialize)]
pub(super) enum Change {
    Title(String),
    Composer(String),
    Description(String),
    Lyrics(String),
    Cover(String),
    InitialControls(ListEdit<Action>),
    // 노트 하나를 수정할 때도 큰 믹서 구조체 크기만큼 할당되는 것을 피한다.
    Console(Box<amm_runtime::fx::Console>),
    Scenes(Vec<amm_runtime::stage::Scene>),
    Phrases(Vec<crate::project::phrases::Phrase>),
    MasterEffects(amm_runtime::fx::Chain),
    Tempo(f64),
    End(Option<f64>),
    Mute(bool),
    Controls(ListEdit<Control>),
    Truncate(usize),
    Channel(usize, Track),
    Splice {
        channel: usize,
        index: usize,
        remove: usize,
        insert: Vec<Note>,
    },
    Note {
        channel: usize,
        index: usize,
        fields: Box<[Field]>,
    },
    InputZones(ListEdit<crate::project::input_zones::Zone>),
}
#[derive(Serialize, Deserialize)]
pub(super) enum Field {
    Beat(f64),
    Length(f64),
    Key(u8),
    Strength(f32),
    Patch(Option<usize>),
    Articulation(Option<Box<Articulation>>),
    PitchCurve(Option<amm_runtime::pitch::Curve>),
}

fn note_changes(out: &mut Vec<Change>, channel: usize, old: &[Note], new: &[Note]) {
    let (start, old, new) = changed_window(old, new);
    if old.len() == new.len() {
        for (offset, (a, b)) in old.iter().zip(new).enumerate() {
            if a == b {
                continue;
            }
            let mut fields = Vec::new();
            if a.at != b.at {
                fields.push(Field::Beat(b.at));
            }
            if a.len != b.len {
                fields.push(Field::Length(b.len));
            }
            if a.key != b.key {
                fields.push(Field::Key(b.key));
            }
            if a.strength != b.strength {
                fields.push(Field::Strength(b.strength));
            }
            if a.patch != b.patch {
                fields.push(Field::Patch(b.patch));
            }
            if a.pitch_curve != b.pitch_curve {
                fields.push(Field::PitchCurve(b.pitch_curve.clone()));
            }
            if a.articulation != b.articulation {
                fields.push(Field::Articulation(b.articulation.clone().map(Box::new)));
            }
            out.push(Change::Note {
                channel,
                index: start + offset,
                fields: fields.into_boxed_slice(),
            });
        }
        return;
    }
    // 다중 삭제·삽입은 사이에 남은 음표를 기록하지 않는다. 인덱스는 앞선 변경 적용 후 기준이다.
    let deleting = old.len() > new.len();
    let (long, short) = if deleting { (old, new) } else { (new, old) };
    let mut ranges = Vec::new();
    let mut matched = 0;
    let mut pos = 0;
    while pos < long.len() {
        if short.get(matched) == Some(&long[pos]) {
            pos += 1;
            matched += 1;
            continue;
        }
        let start = pos;
        while pos < long.len() && short.get(matched) != Some(&long[pos]) {
            pos += 1;
        }
        ranges.push((if deleting { matched } else { start }, start..pos));
    }
    if matched == short.len() {
        for (offset, range) in ranges {
            out.push(Change::Splice {
                channel,
                index: start + offset,
                remove: if deleting { range.len() } else { 0 },
                insert: if deleting {
                    Vec::new()
                } else {
                    long[range].to_vec()
                },
            });
        }
    } else {
        out.push(Change::Splice {
            channel,
            index: start,
            remove: old.len(),
            insert: new.to_vec(),
        });
    }
}
