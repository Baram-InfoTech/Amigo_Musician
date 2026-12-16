//! 체크포인트에는 스레드나 PCM의 복사본을 넣지 않는다.
use super::*;
use crate::project::Project;
use std::mem::swap;

pub(super) mod wide {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};
    pub fn serialize<S: Serializer>(v: &[u8; 128], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_bytes(v)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[u8; 128], D::Error> {
        let bytes: &[u8] = Deserialize::deserialize(d)?;
        bytes
            .try_into()
            .map_err(|_| D::Error::custom("MIDI controller count"))
    }
}

impl Mixer {
    // 병렬 합산 순서가 바뀌면 마지막 비트가 달라질 수 있다.
    pub(crate) fn reduced_pool(&self) -> Option<usize> {
        let n = self.worker.capacity();
        (n < parallel::MAX_THREADS).then_some(n)
    }
    pub(super) fn auto_mode() -> RenderMode {
        RenderMode::Auto
    }
    pub(super) fn silent_click() -> crate::metronome::Metronome {
        crate::metronome::Metronome::new(1)
    }
    pub(crate) fn restore(
        &mut self,
        mut saved: Mixer,
        project: &Project,
        history: Option<crate::fx::History>,
    ) -> Option<()> {
        if self.layout != saved.layout
            || self.rate != saved.rate
            || self.channels != saved.channels
            || self.rack.is_some() != saved.rack.is_some()
        {
            return None;
        }
        for v in &mut saved.voices {
            v.voice.pcm = project.samples.get(v.sample_id)?.pcm.clone();
        }
        if let (Some(rack), Some(original)) = (&mut saved.rack, &mut self.rack) {
            rack.restore(original, history)?;
        }
        swap(&mut self.worker, &mut saved.worker);
        swap(&mut self.preview, &mut saved.preview);
        swap(&mut self.budget, &mut saved.budget);
        swap(&mut self.metronome, &mut saved.metronome);
        saved.render_mode = self.render_mode;
        *self = saved;
        Some(())
    }
    pub(crate) fn history(&self) -> Option<crate::fx::History> {
        self.rack.as_ref()?.history()
    }
}

// Patch.dynamic은 프로젝트 저장 시 생략되지만, 이미 결정된 릴리스 레이어에는 필요하다.
pub(super) mod release_patch {
    use crate::project::Patch;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    pub fn serialize<S: Serializer>(v: &Patch, s: S) -> Result<S::Ok, S::Error> {
        (v, v.dynamic).serialize(s)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Patch, D::Error> {
        let (mut patch, dynamic) = <(Patch, Option<[f32; 3]>)>::deserialize(d)?;
        patch.dynamic = dynamic;
        Ok(patch)
    }
}
