//! Convert tracker mixer registers into editable, beat-addressed project events.
use crate::project::{Action, Control, MixParameter, Project};
use std::collections::HashMap;
use xmrs::core::{
    cell::Cell,
    daw::automation::{AutomationLane, AutomationTarget, LaneKind, SlideEvent},
    daw::timeline::TimelineEntry,
    effect::TrackEffect,
    module::Module,
};

/// Each tracker register emits at most one value per channel and tick.
pub fn group_by_tick(controls: &mut Vec<Control>) {
    controls.sort_by(|a, b| a.beat.total_cmp(&b.beat));
    let mut grouped: Vec<Control> = Vec::new();
    let mut destinations = HashMap::<(MixParameter, u32), usize>::new();
    let mut previous_beat = None;
    for control in controls.drain(..) {
        if previous_beat != Some(control.beat) {
            destinations.clear();
            previous_beat = Some(control.beat);
        }
        if let Action::Mix {
            ref tracks,
            parameter,
            percent,
            ..
        } = control.action
        {
            let key = (parameter, percent.to_bits());
            if let Some(&index) = destinations.get(&key) {
                if let Action::Mix {
                    tracks: targets, ..
                } = &mut grouped[index].action
                {
                    targets.extend_from_slice(tracks);
                }
                continue;
            }
            destinations.insert(key, grouped.len());
        }
        grouped.push(control);
    }
    *controls = grouped;
}

pub fn fraction(raw: i16) -> f32 {
    if raw == i16::MAX {
        1.
    } else {
        f32::from(raw) / 32768.
    }
}

/// xmrs decodes channel types, but does not expose the optional ST3 pan table.
pub fn s3m_header_pans(data: &[u8], module: &mut Module) {
    use xmrs::core::fixed::units::Panning;
    let Some(header) = data.get(..96) else { return };
    let count = |at| usize::from(u16::from_le_bytes([header[at], header[at + 1]]));
    let table_start = 96 + count(32) + 2 * (count(34) + count(36));
    let table = data
        .get(table_start..table_start + 32)
        .filter(|_| header[53] == 252);
    for (i, channel) in module.channel_defaults.iter_mut().take(32).enumerate() {
        if let Some(&pan) = table.and_then(|t| t.get(i)).filter(|p| *p & 0x20 != 0) {
            channel.panning = Some(Panning::from_byte_255((pan & 15) * 17));
        } else if header[51] & 0x80 == 0 {
            channel.panning = Some(Panning::CENTER);
        }
    }
}

pub struct Slides<'a>(HashMap<(u32, MixParameter), &'a AutomationLane>);

impl<'a> Slides<'a> {
    pub fn new(module: &'a Module) -> Self {
        let mut lanes = HashMap::new();
        for lane in module
            .automation
            .iter()
            .filter(|l| l.enabled && l.song == 0)
        {
            if !matches!(lane.kind, LaneKind::Slide { .. }) {
                continue;
            }
            let key = match lane.target {
                AutomationTarget::TrackVolume(i) => (i, MixParameter::NoteVolume),
                AutomationTarget::TrackChannelVolume(i) => (i, MixParameter::Volume),
                AutomationTarget::TrackPanning(i) => (i, MixParameter::Pan),
                _ => continue,
            };
            lanes.insert(key, lane);
        }
        Self(lanes)
    }

    pub fn row_rates(
        &self,
        module: &Module,
        channel: usize,
        tick: u32,
    ) -> [Option<(f32, bool)>; 3] {
        let clip = module
            .clips
            .active_at(0, channel as u8, tick)
            .filter(|(_, clip)| tick < clip.end_tick);
        PARAMETERS.map(|p| clip.and_then(|(_, clip)| self.at(clip.track, tick, p)))
    }

    fn at(&self, track: u32, tick: u32, parameter: MixParameter) -> Option<(f32, bool)> {
        let LaneKind::Slide { events } = &self.0.get(&(track, parameter))?.kind else {
            return None;
        };
        // Importers emit Set on every row that slides, including memory repeats.
        let i = events.partition_point(|e| e.tick() < tick);
        match events.get(i)? {
            SlideEvent::Set {
                tick: at,
                rate,
                fine,
            } if *at == tick => Some((fraction(rate.raw()), *fine)),
            _ => None,
        }
    }
}

const PARAMETERS: [MixParameter; 3] = [
    MixParameter::NoteVolume,
    MixParameter::Volume,
    MixParameter::Pan,
];
pub struct Registers {
    levels: [f32; 3],
    emitted: [Option<f32>; 3],
    pub key: u8,
}
impl Registers {
    pub fn new(volume: f32, pan: f32) -> Self {
        Self {
            levels: [1., volume, pan],
            emitted: [None, Some(1.), Some(0.5)],
            key: 60,
        }
    }

    pub fn row(
        &mut self,
        project: &mut Project,
        channel: usize,
        cell: &Cell,
        sample: (f32, Option<f32>),
        entry: &TimelineEntry,
        rates: [Option<(f32, bool)>; 3],
    ) {
        let reset = cell.event.has_instrument_column();
        if reset {
            self.levels[0] = sample.0;
            if let Some(pan) = sample.1 {
                self.levels[2] = pan;
            }
        }
        let delayed_effect = cell.effects.iter().any(|fx| {
            matches!(fx,
            TrackEffect::Volume {tick, ..} | TrackEffect::NoteCut {tick, ..} if *tick > 0)
        });
        let ticks = if delayed_effect || rates.iter().any(Option::is_some) {
            entry.speed_at_row
        } else {
            1
        };
        let mut note_register = reset || self.emitted[0].is_some();
        for offset in 0..u32::from(ticks) {
            for fx in &cell.effects {
                match *fx {
                    TrackEffect::Volume { value, tick: at } if at == offset as usize => {
                        self.levels[0] = fraction(value.as_q15_i16());
                        note_register = true;
                    }
                    TrackEffect::NoteCut { tick: at, .. } if at == offset as usize => {
                        self.levels[0] = 0.;
                        note_register = true;
                    }
                    TrackEffect::ChannelVolume(value) if offset == 0 => {
                        self.levels[1] = fraction(value.as_q15_i16())
                    }
                    TrackEffect::Panning(value) if offset == 0 => {
                        self.levels[2] = fraction(value.as_q15_i16())
                    }
                    _ => {}
                }
            }
            for (i, parameter) in PARAMETERS.into_iter().enumerate() {
                if let Some((rate, fine)) = rates[i]
                    && fine == (offset == 0)
                {
                    self.levels[i] = (self.levels[i] + rate).clamp(0., 1.);
                    note_register |= i == 0;
                }
                let value = self.levels[i];
                if (i != 0 || note_register) && self.emitted[i] != Some(value) {
                    project.controls.push(Control {
                        beat: (f64::from(entry.tick) + f64::from(offset)) / 24.,
                        action: Action::Mix {
                            easing: amm_runtime::spatial::Easing::Jump,
                            tracks: vec![channel],
                            parameter,
                            percent: value * 100.,
                        },
                    });
                    self.emitted[i] = Some(value);
                }
            }
        }
    }
}
