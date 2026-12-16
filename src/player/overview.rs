//! 재생 화면에서 참조하는 곡 정보와 채널별 음표다.
//! 표시용 데이터만 유지해 화면을 다시 그릴 때마다 엔진에서 악보를 가져오지 않는다.

use amm_runtime::project::Family;

#[derive(Default)]
pub(crate) struct Overview {
    pub title: String,
    pub info: amm_runtime::project::SongInfo,
    pub lyrics: std::sync::Arc<amm_runtime::lyrics::Lyrics>,
    pub midi: bool,
    pub lanes: Vec<Lane>,
    pub end: f64,
    pub format: Option<String>,
    pub window: Option<(i32, i32)>,
    pub span: f64,
}
pub(crate) struct Lane {
    pub name: String,
    pub patch: String,
    pub notes: Vec<(f64, f64, u8)>,
    pub color: [u8; 3],
    pub latest_end: Vec<f64>,
}
impl Lane {
    pub fn index_notes(&mut self) {
        self.latest_end.clear();
        let mut end = 0_f64;
        for note in &self.notes {
            end = end.max(note.1);
            self.latest_end.push(end);
        }
    }
    pub fn visible(&self, lo: f64, hi: f64) -> &[(f64, f64, u8)] {
        let first = self.latest_end.partition_point(|&end| end < lo);
        let last = self.notes.partition_point(|n| n.0 <= hi);
        &self.notes[first.min(last)..last]
    }
}
pub(crate) fn instrument_color(name: &str, family: Option<Family>, id: usize) -> [u8; 3] {
    let n = name.to_lowercase();
    let named = |terms: &[&str]| terms.iter().any(|term| n.contains(term));
    let program = n.strip_prefix("gm p").and_then(|v| v.parse::<u8>().ok());
    let group = if let Some(p) = program {
        match p {
            0..=23 => 0,
            24..=39 => 1,
            40..=55 => 2,
            56..=79 => 3,
            112..=119 => 4,
            _ => 5,
        }
    } else if named(&["kick", "drum", "snare", "hat", "cymbal", "perc"]) {
        4
    } else if named(&[
        "flute", "reed", "sax", "horn", "brass", "trumpet", "bassoon", "clarinet",
    ]) {
        3
    } else if named(&["bass", "guitar"]) {
        1
    } else if named(&["violin", "viola", "cello", "strings", "harp"]) {
        2
    } else if named(&["piano", "organ", "keys", "clav"]) {
        0
    } else {
        match family {
            Some(Family::Keys) => 0,
            Some(Family::Strings) => 2,
            Some(Family::Wind) => 3,
            Some(Family::Drums) => 4,
            None => id % 6,
        }
    };
    [
        [103, 187, 242],
        [236, 173, 94],
        [188, 145, 236],
        [95, 211, 170],
        [245, 129, 108],
        [122, 209, 217],
    ][group]
}
