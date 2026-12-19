//! 사용자가 편집기에서 직접 실행한 텍스트만 처리한다. 스크립트는 프로젝트에 저장하지 않는다.
use crate::{
    app::{Status, Studio},
    project::Note,
};
use anyhow::{Result, ensure};
use eframe::egui::{self, Ui};
use mlua::{Function, HookTriggers, Lua, LuaOptions, StdLib, VmState, chunk::ChunkMode};
use std::{cell::Cell, collections::BTreeSet};

fn apply(src: &str, notes: &mut [Note], ids: &BTreeSet<usize>) -> Result<()> {
    ensure!(src.len() <= 16384, "스크립트가 너무 깁니다");
    let lua = Lua::new_with(StdLib::MATH, LuaOptions::default())?;
    lua.set_memory_limit(4 * 1024 * 1024)?;
    let left = Cell::new(2000usize);
    lua.set_hook(
        HookTriggers::new().every_nth_instruction(1000),
        move |_, _| {
            left.set(left.get().saturating_sub(1));
            if left.get() == 0 {
                return Err(mlua::Error::runtime("실행 한도 초과"));
            }
            Ok(VmState::Continue)
        },
    )?;
    let env = lua.create_table()?;
    env.set("math", lua.globals().get::<mlua::Table>("math")?)?;
    let fun: Function = lua
        .load(format!(
            "return function(at,len,key,velocity,i,n)\n{src}\nend"
        ))
        .set_mode(ChunkMode::Text)
        .set_environment(env)
        .eval()?;
    let mut order: Vec<_> = ids.iter().copied().filter(|&i| i < notes.len()).collect();
    order.sort_by(|&a, &b| {
        notes[a]
            .at
            .total_cmp(&notes[b].at)
            .then(notes[a].key.cmp(&notes[b].key))
    });
    let mut results = Vec::with_capacity(order.len());
    for (index, &i) in order.iter().enumerate() {
        let v = &notes[i];
        let (at, len, key, strength): (f64, f64, f64, f32) =
            fun.call((v.at, v.len, v.key, v.strength, index + 1, order.len()))?;
        ensure!(
            at.is_finite()
                && at >= 0.
                && len > 0.
                && (at + len).is_finite()
                && at + len <= 1e7
                && (0.0..=127.).contains(&key)
                && key.fract() == 0.
                && (0.0..=1.).contains(&strength),
            "{}번째 음표 값이 범위를 벗어났습니다",
            index + 1
        );
        results.push((i, at, len, key as u8, strength));
    }
    for (i, at, len, key, strength) in results {
        let v = &mut notes[i];
        (v.at, v.len, v.key, v.strength) = (at, len, key, strength);
    }
    Ok(())
}

// 같은 격자의 화음은 한 스텝으로 취급하고 세기는 평균을 쓴다.
#[derive(Clone, Default)]
struct Groove(Vec<(f64, f32)>);
impl Groove {
    fn capture(notes: &[Note], ids: &BTreeSet<usize>, step: f64) -> Self {
        let mut steps = std::collections::BTreeMap::<u64, (f64, f32, u32)>::new();
        for n in ids.iter().filter_map(|&i| notes.get(i)) {
            let pos = n.at / step;
            let e = steps.entry(pos.round() as u64).or_default();
            e.0 += pos - pos.round();
            e.1 += n.strength;
            e.2 += 1;
        }
        Self(
            steps
                .into_values()
                .map(|(t, s, n)| (t / n as f64, s / n as f32))
                .collect(),
        )
    }
    fn apply(&self, notes: &mut [Note], ids: &BTreeSet<usize>, step: f64) {
        if self.0.is_empty() {
            return;
        }
        let mut ranks = std::collections::BTreeMap::new();
        for n in ids.iter().filter_map(|&i| notes.get(i)) {
            ranks.insert((n.at / step).round() as u64, 0);
        }
        for (i, r) in ranks.values_mut().enumerate() {
            *r = i % self.0.len();
        }
        for &i in ids {
            if let Some(n) = notes.get_mut(i) {
                let b = (n.at / step).round();
                let (time, s) = self.0[ranks[&(b as u64)]];
                n.at = ((b + time) * step).max(0.);
                n.strength = s;
            }
        }
    }
}
pub fn show(app: &mut Studio, ui: &mut Ui, step: f64) {
    let id = ui.id().with("groove");
    ui.horizontal_wrapped(|ui| {
        let mut groove = ui.data(|d| d.get_temp::<Groove>(id)).unwrap_or_default();
        if ui
            .button("그루브 추출")
            .on_hover_text(crate::i18n::tr(
                "선택한 각 스텝의 박자 오차와 강도를 기억합니다.",
            ))
            .clicked()
        {
            groove = Groove::capture(&app.p.tracks[app.track].notes, &app.note_selection, step);
            ui.data_mut(|d| d.insert_temp(id, groove.clone()));
        }
        if !groove.0.is_empty()
            && ui
                .button(format!("{}스텝 그루브 적용", groove.0.len()))
                .clicked()
        {
            groove.apply(
                &mut app.p.tracks[app.track].notes,
                &app.note_selection,
                step,
            );
            app.remember_channel_edit("그루브 적용");
        }
    });
    ui.collapsing("선택 음표 스크립트 · Lua",|ui|{
        ui.weak(crate::i18n::paragraph(ui, "시작 박, 길이, 음높이, 강도를 반환합니다. i는 시간순 번호(1부터), n은 선택 수입니다. math 사용 가능."));
        let id=ui.id().with("lua");
        let mut text=ui.data(|d|d.get_temp::<String>(id)).unwrap_or_else(||"return at, len, key, velocity * 0.9".into());
        ui.add(egui::TextEdit::multiline(&mut text).code_editor().desired_width(f32::INFINITY).desired_rows(3).char_limit(16384));
        if ui.button(crate::i18n::tr("선택에 실행")).clicked(){
            match apply(&text,&mut app.p.tracks[app.track].notes,&app.note_selection){
                Ok(())=>{app.remember_channel_edit("음표 스크립트");app.status="스크립트 적용 완료".into();}
                Err(e)=>app.status=Status::Error(e.to_string()),
            }
        }
        ui.data_mut(|d|d.insert_temp(id,text));
    });
}
#[test]
fn restricted_script_and_groove() {
    let mut notes = vec![
        Note {
            at: 0.,
            len: 1.,
            key: 60,
            strength: 0.5,
            patch: None,
            pitch_curve: None,
            articulation: None
        };
        3
    ];
    notes[1].at = 1.2;
    notes[2].at = 3.;
    let ids = BTreeSet::from([0, 1]);
    let old = notes.clone();
    for bad in [
        "return at,len,key,io.open('no')",
        "return at,len,key,os.time()",
        "return at,len,key,i",
        "while true do end",
    ] {
        assert!(apply(bad, &mut notes, &ids).is_err());
        assert_eq!(old, notes);
    }
    apply(
        "return at,len,math.min(127,key+i),velocity",
        &mut notes,
        &ids,
    )
    .unwrap();
    assert_eq!(notes[1].key, 62);
    Groove::capture(&notes, &ids, 1.).apply(&mut notes, &BTreeSet::from([1, 2]), 1.);
    assert_eq!((notes[1].at, notes[2].at), (1., 3.2));
}
