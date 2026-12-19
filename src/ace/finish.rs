//! Resolve the actual audible selection before requesting the final edit.
//! Loading, validation and note splicing happen before any file can be removed.
use super::{
    Album, Manual, Model, Monitor, Outcome, Panel, Project, Selection, Studio, local, part::Draft,
};
use crate::{
    app::song_range,
    project::{Action, Control},
};
use anyhow::{Result, ensure};
use eframe::egui::{self, Ui};

pub(super) struct Approval {
    revision: (u64, usize),
    label: String,
    edit: Edit,
    acknowledged: bool,
}
enum Edit {
    Append {
        score: Box<Project>,
        at: f64,
        first: usize,
    },
    Part(Box<Draft>),
}

fn append(mut base: Project, mut generated: Project) -> Result<Edit> {
    generated.validate()?;
    let at = song_range::end(&base);
    let first = base.tracks.len();
    let offset = base.patches.len();
    ensure!(
        generated.tracks.iter().any(|t| !t.notes.is_empty()),
        "생성된 음표가 없습니다."
    );
    let mut roots = generated
        .tracks
        .iter()
        .flat_map(|t| std::iter::once(t.patch).chain(t.notes.iter().filter_map(|n| n.patch)))
        .collect::<Vec<_>>();
    roots.sort_unstable();
    roots.dedup();
    crate::bank::Bank::collect(&generated, &roots)?.append(&mut base)?;
    let remap = |id| offset + roots.binary_search(&id).expect("collected patch");
    for track in &mut generated.tracks {
        track.patch = remap(track.patch);
        for n in &mut track.notes {
            n.at += at;
            if let Some(id) = &mut n.patch {
                *id = remap(*id);
            }
        }
    }
    if at == 0. {
        base.bpm = generated.bpm;
    }
    base.controls.push(Control {
        beat: at,
        action: Action::Tempo(generated.bpm),
    });
    for (beat, action) in generated.control_events() {
        let mut action = action.clone();
        if let Some(ids) = action.targets_mut() {
            for id in ids {
                *id += first;
            }
        }
        if let Action::Jump { target, .. } = &mut action {
            *target += at;
        }
        base.controls.push(Control {
            beat: at + beat,
            action,
        });
    }
    base.controls.sort_by(|a, b| a.beat.total_cmp(&b.beat));
    for mut g in generated.song_info.phrases {
        for slot in &mut g.slots {
            slot.track += first;
            slot.at += at;
        }
        base.song_info.phrases.push(g);
    }
    base.tracks.extend(generated.tracks);

    base.linked_banks.clear();
    base.validate()?;
    Ok(Edit::Append {
        score: Box::new(base),
        at,
        first,
    })
}

impl Panel {
    fn final_selection(&self, album: &Album) -> Option<(String, Option<Selection>)> {
        if self.alternation.is_some() {
            return None;
        }
        if self.monitor != Monitor::Recording {
            return Some(("현재 선택 합주".into(), Some(self.selection.clone())));
        }
        if self.index == 0 {
            return None;
        }
        if matches!(album.comparison, local::Comparison::Song) {
            return Some((
                ["", "3단계 · 원곡 샘플", "5단계 · 혼합", "AMI 전용"][self.index].into(),
                None,
            ));
        }
        if album.decisions.is_empty() {
            return (self.index == 1).then(|| (album.mode.label().into(), None));
        }
        let n = album.decisions.len();
        let (label, plan) = match self.index {
            1 => ("파트 자동 선택", album.automatic()),
            3 => ("전체 Flash", vec![Model::Flash; n].into()),
            4 => ("전체 Lego", vec![Model::Lego; n].into()),
            local::MANUAL => {
                let m = album.manual.as_ref()?;
                (m.selection.tab(), m.selection.clone())
            }
            _ => return None,
        };
        Some((label.into(), Some(plan)))
    }

    fn can_finish(&self, app: &Studio) -> bool {
        app.can_import()
            && !app.tr.record
            && !app.ai_reviewing()
            && !app.history.has_pending_edits()
    }

    pub(super) fn review(&mut self, ui: &mut Ui, app: &mut Studio) {
        let Some(album) = &self.album else { return };
        ui.separator();
        let live = match &album.comparison {
            local::Comparison::Part(d) => d.as_ref(),
            _ => None,
        };
        if let Some(draft) = live {
            if album.decisions.is_empty() {
                ui.label(draft.summary());
            }
            if !draft.valid(self.document, &app.history) {
                ui.label(crate::i18n::paragraph(
                    ui,
                    "곡 또는 편집 시점이 바뀌었습니다. 현재 곡에서 다시 작곡하세요.",
                ));
                return;
            }
        }
        let Some((label, plan)) = self.final_selection(album) else {
            ui.label(crate::i18n::paragraph(
                ui,
                "반영할 편곡본이나 합주를 선택하세요. 교대 재생 중이면 교대를 먼저 끄세요.",
            ));
            return;
        };
        let song = matches!(album.comparison, local::Comparison::Song);
        let action = if song {
            "곡 끝에 추가"
        } else {
            "현재 곡에 반영"
        };
        if ui
            .add_enabled(
                self.can_finish(app),
                egui::Button::new(format!("{action}…  ·  {label}")),
            )
            .clicked()
        {
            let dir = album.dir.clone();
            let mode = album.mode;
            let rendered = album
                .manual
                .as_ref()
                .filter(|m| Some(&m.selection) == plan.as_ref());
            // A saved take is self-contained even if its old sibling folders
            // are missing. Only unrendered choices need both candidate scores.
            let prepared = rendered.and_then(|m| m.draft.as_ref());
            let file = rendered.map_or_else(|| dir.join("added.amm"), |m| m.dir.join("mix.amm"));
            let mut draft = prepared.or(live).cloned();
            let plan = plan.filter(|p| rendered.is_none() && *p != album.automatic());
            let index = self.index;
            let base = app.p.clone();
            let revision = (self.document, app.history.node_id());
            self.stop(app);
            self.start("최종 악보와 악기 확인 중", move || {
                let edit = if song {
                    append(
                        base,
                        Project::open(&dir.join(local::FILES[index]).with_extension("amm"))?,
                    )?
                } else {
                    if let Some(plan) = plan {
                        let score = Manual::compose(&dir, &plan, &mut draft)?;
                        if draft.is_none() {
                            draft =
                                Some(Box::new(Draft::reopen(&base, score, revision, &dir, mode)?));
                        }
                    }
                    Edit::Part(match draft {
                        Some(d) => d,
                        None => Box::new(Draft::reopen(
                            &base,
                            Project::open(&file)?,
                            revision,
                            &dir,
                            mode,
                        )?),
                    })
                };
                Ok(Outcome::Prepared(Box::new(Approval {
                    revision,
                    label,
                    edit,
                    acknowledged: false,
                })))
            });
        }
    }

    pub(super) fn confirm(&mut self, ui: &mut Ui, app: &mut Studio) {
        let ready = self.can_finish(app);
        let Some(approval) = &mut self.approval else {
            return;
        };
        let album = self.album.as_ref().unwrap();
        let count = self.outputs.count(&album.dir);
        let entries = self.outputs.entries(&album.dir).len();
        let deleting = count + entries > 0;
        ui.heading(crate::i18n::tr("최종 선택 확인"));
        ui.label(format!("현재 곡  ·  {}", app.p.title));
        ui.strong(&approval.label);
        match &approval.edit {
            Edit::Append { at, first, score } => {
                ui.label(format!(
                    "{at:.2}박부터 새 채널 {}개를 추가합니다. 제목은 유지됩니다.",
                    score.tracks.len() - first
                ));
            }
            Edit::Part(d) => {
                ui.label(d.summary());
            }
        }
        if !app.p.linked_banks.is_empty() {
            ui.label(crate::i18n::paragraph(
                ui,
                "새 악기를 추가하면 외부 AMI 연결을 풀고 악기를 내장합니다.",
            ));
        }
        ui.separator();
        if deleting {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                format!("확정하면 이번 작업의 중간 파일 {count}개를 영구 삭제합니다."),
            );
            ui.label(crate::i18n::paragraph(ui, "원음, 악보, 비교용 AMM·FLAC, 저장한 조합과 선택 기록이 포함됩니다. 편집 실행 취소로 삭제된 파일을 복원할 수 없습니다."));
            #[cfg(feature = "ace-flash")]
            if entries > 0 {
                ui.colored_label(ui.visuals().warn_fg_color,format!("Flash 라이브러리의 이번 생성본 {entries}개와 해당 재생목록 항목도 영구 삭제됩니다."));
            }
            ui.collapsing("삭제 대상 폴더와 생성 ID", |ui| {
                for dir in self.outputs.folders(&album.dir) {
                    ui.label(dir.display().to_string());
                }
                for id in self.outputs.entries(&album.dir) {
                    ui.label(id);
                }
            });
            ui.checkbox(
                &mut approval.acknowledged,
                super::checkbox_text(ui, "중간 파일 삭제를 확인했습니다"),
            );
        } else {
            ui.label(crate::i18n::paragraph(
                ui,
                "이번 작업에서 삭제할 파일이 없습니다. 기존 비교 폴더는 유지합니다.",
            ));
        }
        ui.label(crate::i18n::paragraph(
            ui,
            "곡은 편집 기록에 반영됩니다. 디스크에 보관하려면 AMM을 저장하세요.",
        ));
        let valid = approval.revision == (self.document, app.history.node_id());
        if !valid {
            ui.label(crate::i18n::paragraph(
                ui,
                "편집 시점이 변경됐습니다. 비교 화면에서 다시 선택하세요.",
            ));
        }
        let enabled = valid && ready && (!deleting || approval.acknowledged);
        ui.horizontal_wrapped(|ui| {
            if ui.button(crate::i18n::tr("비교로 돌아가기")).clicked() {
                self.approval = None;
            } else if ui
                .add_enabled(
                    enabled,
                    egui::Button::new(if deleting {
                        "반영하고 중간 파일 삭제"
                    } else {
                        "현재 곡에 확정"
                    }),
                )
                .clicked()
            {
                let approval = self.approval.take().unwrap();
                let target = match approval.edit {
                    Edit::Append { score, at, first } => {
                        app.history.mark_assets("AI 악기 내장");
                        app.p = *score;
                        app.history.finish_ai(&app.p, "AI 곡 이어붙이기");
                        app.tr.beat = at;
                        app.song_range.span = [at, song_range::end(&app.p)];
                        first
                    }
                    Edit::Part(draft) => {
                        let target = draft.target();
                        if let Err(e) = draft.apply(&mut app.p, &mut app.history, self.document) {
                            self.error = e.to_string();
                            return;
                        }
                        target
                    }
                };
                app.audio.sync_channels(&app.p);
                app.audio.sync_effects(&app.p);
                app.clear_note_selection();
                app.select_track(target);
                app.patch = app.p.tracks[app.track].patch;
                app.timeline_index = None;
                app.dirty = true;
                self.clear_audition();
                let dir = self.album.take().unwrap().dir;
                self.folder = None;
                self.before_auto = None;
                self.selection = Selection::default();
                #[cfg(feature = "ace-flash")]
                let ids = self.outputs.entries(&dir).to_vec();
                let left = self.outputs.clean(&dir, app.path.as_deref());
                #[cfg(feature = "ace-flash")]
                if !ids.is_empty() {
                    app.status =
                        "현재 곡 반영 완료 · Flash 생성 기록 정리 중 · AMM 저장 필요".into();
                    let python = self.env.python.clone();
                    self.start("Flash 생성 기록 삭제 중", move || {
                        let library = python
                            .ok_or_else(|| anyhow::anyhow!("Python 경로 확인 필요"))
                            .and_then(|python| {
                                local::run(
                                    local::command(&python)
                                        .args([
                                            "-I",
                                            "-c",
                                            include_str!("../../tools/ace_cleanup.py"),
                                        ])
                                        .args(ids),
                                )
                                .map(|_| ())
                            });
                        Ok(Outcome::Cleaned(left, count, library))
                    });
                    if self.task.is_none() {
                        app.status = crate::app::Status::Error(format!(
                            "반영 완료 · Flash 정리 실패 · {}",
                            self.error
                        ));
                    }
                    self.visible = false;
                    return;
                }

                app.status = if left.is_empty() {
                    crate::app::Status::Message(format!(
                        "현재 곡 반영 완료 · 임시 파일 {count}개 삭제 · AMM 저장 필요"
                    ))
                } else {
                    crate::app::Status::Error(format!(
                        "반영 완료 · 변경 또는 삭제 실패 {}개 · {}",
                        left.len(),
                        left[0].display()
                    ))
                };

                self.visible = false;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        edit_history::History,
        project::{Family, Note},
    };
    fn song() -> Project {
        let mut p = Project::empty();
        let id = p.add("piano", 22050, vec![22; 128], 60, Family::Keys);
        p.track("track", id);
        p.tracks[0].notes.push(Note {
            at: 0.,
            len: 2.,
            key: 60,
            strength: 0.7,
            patch: Some(id),
            pitch_curve: None,
            articulation: None,
        });
        p
    }

    #[test]
    fn appended_song_round_trips_without_source_files_and_undo_restores_assets() -> Result<()> {
        let mut base = song();
        base.title = "현재 곡".into();
        base.linked_banks.push("before.ami".into());
        let mut history = History::new(&base);
        let mut other = song();
        other.bpm = 97.;
        other.controls.push(Control {
            beat: 1.,
            action: Action::Jump {
                target: 0.,
                times: 1,
            },
        });
        let Edit::Append { score, first, at } = append(base.clone(), other)? else {
            unreachable!()
        };
        assert_eq!((at, first), (2., 1));
        assert_eq!(score.bpm, base.bpm);
        assert_eq!(score.title, base.title);
        assert_eq!(score.tracks[0], base.tracks[0]);
        assert_eq!(score.tracks[1].notes[0].at, 2.);
        assert_eq!(score.tracks[1].notes[0].patch, Some(1));
        assert_eq!(score.patches[1].sample, 1);
        assert!(score.linked_banks.is_empty());
        assert!(matches!(score.controls[0].action, Action::Tempo(97.)));
        assert!(matches!(
            score.controls[1].action,
            Action::Jump { target: 2., .. }
        ));
        history.mark_assets("test");
        history.finish_ai(&score, "append");
        let original = history.restore(0)?;
        assert_eq!(original.tracks, base.tracks);
        assert_eq!(original.samples.len(), 1);
        let restored = history.restore(1)?;
        let tmp = tempfile::tempdir()?;
        let file = tmp.path().join("result.amm");
        restored.save(&file)?;
        assert_eq!(Project::open(&file)?.tracks, score.tracks);
        Ok(())
    }

    #[test]
    fn blank_document_starts_at_zero() -> Result<()> {
        let mut base = song();
        base.tracks[0].notes.clear();
        let Edit::Append { score, at, .. } = append(base, song())? else {
            unreachable!()
        };
        assert_eq!(at, 0.);
        assert_eq!(score.tracks[1].notes[0].at, 0.);
        Ok(())
    }
}
