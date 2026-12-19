//! AI가 생성한 시안은 세션 안에서만 보관한다. 실제 악보 변경은 검토 창에서만 일어난다.
#[path = "ai/edits.rs"]
pub(super) mod edits;
#[path = "ai/session.rs"]
mod session;
#[path = "ai_wire.rs"]
pub(super) mod wire;
use super::{Status, Studio};
use crate::formula_input::Number;
use crate::project::Project;
use anyhow::{Context, Result, ensure};
use eframe::egui::{self, Ui};
use serde_json::{Value, from_value, json};
use session::{Reply, Session};
use std::{collections::VecDeque, time::Instant};
use wire::*;

struct Preview {
    id: String,
    draft: Draft,
    affected: Vec<String>,
    status: &'static str,
}
struct Pending {
    index: usize,
    score: Project,
    cursor: f64,
    listening: bool,
    start: f64,
}

pub(super) struct Bridge {
    session: Session,
    id: String,
    previews: VecDeque<Preview>,
    pending: Option<Pending>,
}
fn id() -> String {
    format!("{:032x}", rand::random::<u128>())
}
fn tid(i: usize) -> String {
    format!("T{}", i + 1)
}

fn region(p: &Project, r: &Region) -> Result<Value> {
    edits::range(r.start, r.end)?;
    let i = edits::track(p, &r.track)?;
    let offset = r.offset.unwrap_or(0);
    let control_offset = r.control_offset.unwrap_or(0);
    let mut notes = p.tracks[i]
        .notes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.at < r.end && n.at + n.len > r.start)
        .skip(offset);
    let page: Vec<_> = notes
        .by_ref()
        .take(256)
        .map(|(index, n)| {
            json!({
                "index":index, "at":n.at, "len":n.len, "key":n.key, "strength":n.strength,
                "instrument":n.patch.map(|i|format!("I{}",i+1)),
                "pitch_curve":n.pitch_curve, "tracker":n.articulation.is_some()
            })
        })
        .collect();
    let phrases: Vec<_> = p
        .song_info
        .phrases
        .iter()
        .filter(|g| {
            g.slots
                .iter()
                .any(|s| s.track == i && s.at < r.end && s.at + g.beats > r.start)
        })
        .map(|g| {
            json!({"beats":g.beats,"slots":g.slots.iter().map(|s|json!({
        "track":tid(s.track),"at":s.at
    })).collect::<Vec<_>>()})
        })
        .collect();
    let mut controls = p
        .control_events()
        .filter(|(_, a)| a.targets().is_none_or(|t| t.contains(&i)))
        .skip(control_offset);
    let events: Vec<_> = controls
        .by_ref()
        .take(128)
        .map(|(at, a)| {
            let mut action = a.clone();
            let targets = action
                .targets_mut()
                .map(|ids| std::mem::take(ids).into_iter().map(tid).collect::<Vec<_>>());
            let mut data = json!(action);
            if let Some(ids) = targets {
                let fields = data.as_object_mut().unwrap().values_mut().next().unwrap();
                fields["tracks"] = json!(ids);
            }
            json!({"at":at,"action":data})
        })
        .collect();
    Ok(
        json!({"revision":r.revision,"track":r.track,"notes":page,"controls":events,"linked_phrases":phrases,
        "next_offset":notes.next().map(|_|offset+256),"next_control_offset":controls.next().map(|_|control_offset+128)}),
    )
}
impl Bridge {
    fn new() -> Result<Self> {
        Ok(Self {
            session: Session::open()?,
            id: id(),
            previews: VecDeque::new(),
            pending: None,
        })
    }
    fn revision(&self, s: &Studio) -> String {
        format!("{}-{}", self.id, s.history.node_id())
    }
    fn find(&self, preview: &str, revision: &str) -> Result<usize> {
        self.previews
            .iter()
            .position(|p| p.id == preview && p.draft.revision == revision && p.status == "ready")
            .context("현재 시점에 사용할 수 없는 시안입니다")
    }
    fn review(&mut self, s: &Studio, index: usize) -> Result<()> {
        ensure!(
            self.pending.is_none() && s.can_import() && !s.tr.record && s.held.is_empty(),
            "연주 및 다른 작업을 멈춘 뒤 검토하세요"
        );
        let revision = self.revision(s);
        let preview = &mut self.previews[index];
        ensure!(
            preview.status == "ready" && preview.draft.revision == revision,
            "편집 시점이 달라졌습니다"
        );
        let score = edits::build(&s.p, &preview.draft)?;
        preview.status = "pending";
        self.pending = Some(Pending {
            index,
            score,
            cursor: s.tr.beat,
            listening: false,
            start: s.tr.beat,
        });
        Ok(())
    }
    fn composition_status(&self, s: &Studio) -> Value {
        #[cfg(feature = "ace-lego")]
        let mut state = s.ace.mcp_status();
        #[cfg(not(feature = "ace-lego"))]
        let mut state = json!({"enabled":false,"models":[], "busy":false,
            "reason":"이 뮤지션 빌드에는 AI 작곡 기능이 없습니다. ace-lego 또는 ace-flash를 포함한 빌드를 사용하세요."});
        if state["reason"].is_null()
            && (!s.can_import()
                || s.tr.record
                || self.pending.is_some()
                || !s.held.is_empty()
                || s.history.has_pending_edits())
        {
            state["reason"] =
                json!("재생과 녹음을 멈추고 진행 중인 편집 또는 시안 검토를 마치세요.");
        }
        let ready = state["reason"].is_null();
        state["ready"] = json!(ready);
        state["status"] = json!(if ready { "ready" } else { "unavailable" });
        state
    }
    fn request(&mut self, s: &mut Studio, name: &str, args: Value) -> Result<Reply> {
        let p = &s.p;
        let revision = self.revision(s);
        if name == "get_ai_status" || name == "compose_by_ai" {
            let mut state = self.composition_status(s);
            state["revision"] = json!(revision);
            if name == "get_ai_status" {
                let _: Empty = from_value(args)?;
                return Ok(Reply::Data(state));
            }
            // 모델 연결이나 빌드 자체가 준비되지 않은 경우에는 악보 입력값보다 원인을 먼저 알린다.
            if state["ready"] != true {
                state["applied"] = json!(false);
                return Ok(Reply::Data(state));
            }
            let request: Composition = from_value(args)?;
            ensure!(
                request.revision == revision,
                "편집 시점이 달라졌습니다. get_ai_status부터 다시 조회하세요"
            );
            #[cfg(not(feature = "ace-lego"))]
            anyhow::bail!("이 빌드에서는 작곡을 실행할 수 없습니다.");
            #[cfg(feature = "ace-lego")]
            {
                s.ace.stage_composition(p, request)?;
                return Ok(Reply::Data(
                    json!({"status":"awaiting_generation","revision":revision,"applied":false}),
                ));
            }
        }
        if RESOURCES.contains(&name) {
            let _: Empty = from_value(args.clone())?;
        } else {
            ensure!(
                args["revision"] == revision,
                "편집 시점이 달라졌습니다. get_project부터 다시 조회하세요"
            );
            ensure!(
                s.can_import() && !s.tr.record,
                "연주·녹음 또는 다른 작업 중입니다"
            );
        }
        let result = match name {
            "get_project" => {
                let previews:Vec<_>=self.previews.iter().map(|v|json!({
                    "preview_id":v.id, "revision":v.draft.revision, "label":v.draft.label, "status":v.status
                })).collect();
                json!({
                    "revision":revision,"title":p.title,"bpm":p.bpm,"end":p.end(),"selected_track":tid(s.track),
                    "cursor":s.tr.beat,"selected_notes":s.note_selection,"playing":s.tr.playing,"recording":s.tr.record,
                    "node":s.history.node_id(),"previews":previews
                })
            }
            "list_tracks" => {
                let tracks:Vec<_>=p.tracks.iter().enumerate().map(|(i,t)|json!({
                    "track":tid(i),"name":t.name,"instrument":format!("I{}",t.patch+1),
                    "notes":t.notes.len(),"volume":t.volume,"solo":t.solo,"mute":t.mute,"ensemble":t.ensemble
                })).collect();
                json!({"revision":revision,"mute_all":p.mute_all_channels,"tracks":tracks})
            }
            "list_instruments" => {
                let instruments: Vec<_> = p
                    .patches
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| !a.auxiliary)
                    .map(|(i, a)| {
                        json!({
                            "instrument":format!("I{}",i+1),"name":a.name,"root":a.root,
                            "family":a.family.label(),"ensemble":a.ensemble
                        })
                    })
                    .collect();
                json!({"revision":revision,"instruments":instruments})
            }
            "list_history" => {
                json!({"revision":revision,"node":s.history.node_id(),"recent":s.history.recent()})
            }
            "get_region" => region(p, &from_value(args)?)?,
            "render_preview" => {
                let r: Render = from_value(args)?;
                edits::range(r.start, r.end)?;
                let score = if let Some(key) = &r.preview_id {
                    let index = self.find(key, &revision)?;
                    edits::build(p, &self.previews[index].draft)?
                } else {
                    p.clone()
                };
                return Ok(Reply::Audio(Box::new(score), r));
            }
            "preview_edits" => {
                ensure!(self.pending.is_none(), "다른 시안을 검토 중입니다");
                let draft: Draft = from_value(args)?;
                let score = edits::build(p, &draft)?;
                let mut affected: Vec<_> = p
                    .tracks
                    .iter()
                    .zip(&score.tracks)
                    .enumerate()
                    .filter(|(_, (a, b))| a != b)
                    .map(|(i, _)| tid(i))
                    .collect();
                for action in score
                    .song_info
                    .initial_controls
                    .iter()
                    .skip(p.song_info.initial_controls.len())
                    .chain(
                        score
                            .controls
                            .iter()
                            .skip(p.controls.len())
                            .map(|c| &c.action),
                    )
                {
                    for &i in action.targets().unwrap_or_default() {
                        if !affected.contains(&tid(i)) {
                            affected.push(tid(i));
                        }
                    }
                }
                let id = id();
                let result = json!({"revision":revision,"preview_id":id,"status":"ready","tracks":affected,"edits":draft.edits});
                if self.previews.len() >= 8 {
                    self.previews.pop_front();
                }
                self.previews.push_back(Preview {
                    id,
                    draft,
                    affected,
                    status: "ready",
                });
                result
            }
            "apply_preview" => {
                let r: Review = from_value(args)?;
                self.review(s, self.find(&r.preview_id, &revision)?)?;
                json!({"status":"pending","preview_id":r.preview_id,"message":"뮤지션에서 직접 승인하거나 거절하세요"})
            }
            _ => anyhow::bail!("지원하지 않는 요청"),
        };
        Ok(Reply::Data(result))
    }
}
const RESOURCES: [&str; 4] = [
    "get_project",
    "list_tracks",
    "list_instruments",
    "list_history",
];

impl Studio {
    pub(super) fn ai_reviewing(&self) -> bool {
        self.ai.as_ref().is_some_and(|b| b.pending.is_some())
    }

    pub(super) fn ai_menu(&mut self, ui: &mut Ui) {
        ui.menu_button(if self.ai.is_some(){"AI ●"}else{"AI"},|ui|{
            ui.set_max_width(295.);
            #[cfg(feature = "ace-lego")]
            self.ace.menu(ui);
            ui.strong(crate::i18n::tr("아미고 뮤지션 MCP"));
            if let Some(mut bridge)=self.ai.take(){
                if ui.button(crate::i18n::tr("현재 곡 연결 해제")).clicked(){ui.close();return}
                let rev=bridge.revision(self);
                for (i,p) in bridge.previews.iter().enumerate().rev(){
                    if p.draft.revision==rev && p.status=="ready" && ui.button(format!("{} · {}", crate::i18n::tr("시안 검토"), p.draft.label)).clicked(){
                        if let Err(e)=bridge.review(self,i){self.status=Status::Error(e.to_string());}
                        ui.close();
                        break
                    }
                }
                self.ai=Some(bridge);
            }else{
                ui.label(crate::i18n::paragraph(ui, "이 기기의 MCP 클라이언트에 곡 이름, 악보, 악기 목록, 편집 기록과 비교 음원을 공유합니다. 외부 AI에 전달될 수 있습니다."));
                ui.label(crate::i18n::paragraph(ui, "편집은 직접 승인해야 적용됩니다. 곡을 바꾸면 연결이 끊깁니다."));
                if ui.add_enabled(self.can_import()&&!self.tr.record,egui::Button::new(crate::i18n::tr("현재 곡 연결 허용"))).clicked(){
                    match Bridge::new(){Ok(b)=>self.ai=Some(b),Err(e)=>self.status=Status::Error(e.to_string())}
                    ui.close();
                }
            }
        });
    }

    pub(super) fn ai_update(&mut self, ui: &Ui) {
        let Some(mut bridge) = self.ai.take() else {
            return;
        };
        if !ui.input(|i| i.pointer.primary_down())
            && let Ok(req) = bridge.session.rx.try_recv()
            && req.deadline > Instant::now()
        {
            let result = bridge.request(self, &req.name, req.args);
            let _ = req.reply.send(result);
        }
        if bridge.pending.is_some() {
            bridge.dialog(self, ui);
        }
        self.ai = Some(bridge);
    }
}

impl Bridge {
    fn dialog(&mut self, s: &mut Studio, ui: &Ui) {
        let revision = self.revision(s);
        let review = self.pending.as_mut().unwrap();
        let preview = &mut self.previews[review.index];
        let mut decision = None;
        let valid = revision == preview.draft.revision
            && !s.tr.record
            && !s.confirm_quit
            && s.loading.is_none()
            && s.pending.is_none();
        if !valid {
            decision = Some(false);
        }
        if review.listening && !s.tr.playing {
            s.stop();
            s.tr.beat = review.cursor;
            review.listening = false;
        }
        let dismissed = crate::dialogs::modal(ui.ctx(), "ai-review", |ui| {
            ui.set_width((ui.ctx().content_rect().width() - 64.).clamp(210., 430.));
            ui.heading(crate::i18n::tr("AI 시안 검토"));
            ui.strong(&preview.draft.label);
            ui.label(format!(
                "{}개 작업 · 영향 채널 {}",
                preview.draft.edits.len(),
                preview.affected.join(", ")
            ));
            egui::ScrollArea::vertical()
                .max_height(180.)
                .show(ui, |ui| {
                    for edit in &preview.draft.edits {
                        ui.label(describe(edit));
                    }
                });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    Number::new(&mut review.start)
                        .range(0. ..=review.score.end())
                        .suffix(crate::i18n::tr("박")),
                );
                for (label, score) in [("원본 듣기", &s.p), ("시안 듣기", &review.score)] {
                    if ui.button(label).clicked() {
                        match s.audio.start_song(score, review.start) {
                            Ok(()) => {
                                review.listening = true;
                                s.tr.playing = true;
                            }
                            Err(e) => s.status = Status::Error(e.to_string()),
                        }
                    }
                }
                if ui.button(crate::i18n::tr("정지")).clicked() && review.listening {
                    s.stop();
                    s.tr.beat = review.cursor;
                    review.listening = false;
                }
            });
            ui.label(crate::i18n::paragraph(
                ui,
                "현재 시점에서 새 가지로 기록됩니다. 파일 저장은 별도입니다.",
            ));
            ui.horizontal_wrapped(|ui| {
                if ui.button(crate::i18n::tr("거절")).clicked() {
                    decision = Some(false)
                }
                if ui
                    .add_enabled(
                        valid && (s.can_import() || review.listening),
                        egui::Button::new(crate::i18n::tr("새 AI 브랜치에 적용")),
                    )
                    .clicked()
                {
                    decision = Some(true)
                }
            });
        });
        if let Some(accept) = decision.or(dismissed.then_some(false)) {
            let pending = self.pending.take().unwrap();
            if pending.listening {
                s.stop();
                s.tr.beat = pending.cursor;
            }
            preview.status = "rejected";
            if accept && s.can_import() && !s.tr.record {
                s.p.tracks = pending.score.tracks;
                s.p.controls = pending.score.controls;
                s.p.song_info.initial_controls = pending.score.song_info.initial_controls;
                s.history.finish_ai(&s.p, &preview.draft.label);
                s.audio.sync_channels(&s.p);
                s.clear_note_selection();
                s.dirty = true;
                preview.status = "applied";
                s.status = "새 AI 브랜치에 적용했습니다".into();
            }
        }
    }
}
fn describe(e: &Edit) -> String {
    match e {
        Edit::Volume { track, percent } => format!("{track} · 전체 볼륨 {percent}%"),
        Edit::Ensemble { track, players } => format!("{track} · 전체 앙상블 {players}명"),
        Edit::VolumePoint {
            track,
            at,
            percent,
            easing,
        } => format!("{track} · {at}박 볼륨 {percent}% · {easing:?}"),
        Edit::EnsemblePoint {
            track,
            at,
            players,
            easing,
        } => format!("{track} · {at}박 앙상블 {players}명 · {easing:?}"),
        Edit::AddNote {
            track,
            at,
            len,
            key,
            strength,
        } => format!("{track} · {at}박에 MIDI {key} 추가 · 길이 {len} · 세기 {strength}"),
        Edit::DeleteNote { track, index } => format!("{track} · 음표 #{index} 삭제"),
        Edit::UpdateNote {
            track,
            index,
            at,
            len,
            key,
            strength,
        } => {
            let mut text = format!("{track} · 음표 #{index} 변경");
            if let Some(v) = at {
                text += &format!(" · {v}박")
            }
            if let Some(v) = len {
                text += &format!(" · 길이 {v}")
            }
            if let Some(v) = key {
                text += &format!(" · MIDI {v}")
            }
            if let Some(v) = strength {
                text += &format!(" · 세기 {v}")
            }
            text
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{Action, Control, MixParameter, Note};
    #[cfg(not(feature = "ace-lego"))]
    #[test]
    #[ignore = "requires isolated user data, local audio, inputs and a localhost socket"]
    fn mcp_disabled_build_reports_reason_before_validating_song() -> Result<()> {
        // 실행 중인 뮤지션의 세션 파일을 덮어쓰지 않는다.
        ensure!(
            !endpoint()?.exists(),
            "별도 테스트 사용자 환경에서 실행하세요"
        );
        let mut studio = Studio::new(&eframe::CreationContext::_new_kittest(Default::default()));
        let mut bridge = Bridge::new()?;
        let revision = bridge.revision(&studio);
        for tool in ["get_ai_status", "compose_by_ai"] {
            let Reply::Data(state) = bridge.request(&mut studio, tool, json!({}))? else {
                panic!("상태 응답 대신 렌더링이 시작되었습니다");
            };
            assert_eq!(state["enabled"], false);
            assert_eq!(state["ready"], false);
            assert_eq!(state["status"], "unavailable");
            assert!(state["reason"].as_str().unwrap().contains("빌드"));
            assert_eq!(state["revision"], revision);
            if tool == "compose_by_ai" {
                assert_eq!(state["applied"], false);
            }
        }
        assert_eq!(bridge.revision(&studio), revision);
        Ok(())
    }

    #[test]
    fn region_uses_original_indices_and_exposes_neighbor_automation() -> Result<()> {
        let mut p = Project::studio();
        p.tracks[0].notes = (0..300)
            .map(|i| Note {
                at: i as f64,
                len: 2.,
                key: 60,
                strength: 0.8,
                articulation: None,
                patch: None,
                pitch_curve: None,
            })
            .collect();
        p.controls.push(Control {
            beat: 310.,
            action: Action::Mix {
                tracks: vec![0, 2],
                percent: 65.,
                parameter: MixParameter::Volume,
                easing: amm_runtime::spatial::Easing::EaseOut,
            },
        });
        let mut r = Region {
            revision: "test".into(),
            track: "T1".into(),
            start: 3.,
            end: 299.,
            offset: None,
            control_offset: None,
        };
        let page = region(&p, &r)?;
        assert_eq!(page["notes"][0]["index"], 2);
        assert_eq!(page["next_offset"], 256);
        assert_eq!(
            page["controls"][0]["action"]["Mix"]["tracks"],
            json!(["T1", "T3"])
        );
        r.offset = Some(256);
        let page = region(&p, &r)?;
        assert_eq!(page["notes"][0]["index"], 258);
        assert_eq!(
            page["notes"].as_array().unwrap().last().unwrap()["index"],
            298
        );
        assert!(page["next_offset"].is_null());
        Ok(())
    }
}
