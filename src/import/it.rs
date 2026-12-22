//! IT cells retain independent column memories. Follow xmrs's visited row map,
//! but resolve note-local offsets and glide destinations before flattening it.
use super::*;
use amm_runtime::tracker::{Articulation, EndAction, Instrument};
use std::collections::BTreeMap;
use xmrs::core::{instr_default::InstrDefault, module::Module};

#[derive(Clone, Copy, Default)]
struct Cell {
    note: Option<u8>,
    instrument: Option<u8>,
    volume: Option<u8>,
    effect: Option<(u8, u8)>,
}
type Pattern = BTreeMap<(usize, usize), Cell>;
fn word(data: &[u8], at: usize) -> Result<usize> {
    Ok(u16::from_le_bytes(data.get(at..at + 2).context("IT 헤더 잘림")?.try_into()?) as usize)
}
fn dword(data: &[u8], at: usize) -> Result<usize> {
    Ok(u32::from_le_bytes(data.get(at..at + 4).context("IT 포인터 잘림")?.try_into()?) as usize)
}
fn pattern(data: &[u8], ptr: usize) -> Result<Pattern> {
    let mut out = Pattern::new();
    if ptr == 0 {
        return Ok(out);
    }
    let data = data.get(ptr..).context("IT 패턴 포인터 오류")?;
    let length = word(data, 0)?;
    let rows = word(data, 2)?;
    let mut bytes = data
        .get(8..8 + length)
        .context("IT 패턴 잘림")?
        .iter()
        .copied();
    let mut byte = || bytes.next().context("IT 셀 잘림");
    let mut masks = [0; 64];
    let mut memory = [Cell::default(); 64];
    for row in 0..rows {
        if length == 0 {
            break;
        }
        loop {
            let control = byte()?;
            if control == 0 {
                break;
            }
            let ch = usize::from((control - 1) & 63);
            if control & 128 != 0 {
                masks[ch] = byte()?;
            }
            let mask = masks[ch];
            let mem = &mut memory[ch];
            if mask & 1 != 0 {
                mem.note = Some(byte()?);
            }
            if mask & 2 != 0 {
                mem.instrument = Some(byte()?);
            }
            if mask & 4 != 0 {
                mem.volume = Some(byte()?);
            }
            if mask & 8 != 0 {
                mem.effect = Some((byte()?, byte()?));
            }
            out.insert(
                (row, ch),
                Cell {
                    note: mem.note.filter(|_| mask & 0x11 != 0),
                    instrument: mem.instrument.filter(|_| mask & 0x22 != 0),
                    volume: mem.volume.filter(|_| mask & 0x44 != 0),
                    effect: mem.effect.filter(|_| mask & 0x88 != 0),
                },
            );
        }
    }
    Ok(out)
}
pub(super) struct Source<'a> {
    data: &'a [u8],
    instruments: Vec<usize>,
    samples: Vec<usize>,
    patterns: Vec<Pattern>,
    flags: usize,
}
impl<'a> Source<'a> {
    pub fn read(data: &'a [u8]) -> Result<Self> {
        ensure!(
            data.get(..4) == Some(b"IMPM") && data.len() >= 192,
            "IT 헤더 오류"
        );
        let mut table = 192 + word(data, 32)?;
        let mut pointers = |count: usize| -> Result<Vec<usize>> {
            (0..count)
                .map(|_| {
                    let p = dword(data, table)?;
                    table += 4;
                    Ok(p)
                })
                .collect()
        };
        let instruments = pointers(word(data, 34)?)?;
        let samples = pointers(word(data, 36)?)?;
        let patterns = pointers(word(data, 38)?)?
            .into_iter()
            .map(|p| pattern(data, p))
            .collect::<Result<_>>()?;
        Ok(Self {
            data,
            instruments,
            samples,
            patterns,
            flags: word(data, 44)?,
        })
    }
    // The ModPlug 1.09–1.16 signature also needs a legacy channel/order marker:
    // a tracker version of 0x0217 alone can identify a genuine Impulse Tracker.
    pub(super) fn legacy_modplug(&self) -> bool {
        self.data.get(40..44) == Some(&[0x17, 2, 0, 2])
            && self.data.get(60..64) == Some(&[0; 4])
            && (self.data[64..128].contains(&255)
                || word(self.data, 32)
                    .ok()
                    .and_then(|n| self.data.get(192..192 + n))
                    .and_then(|orders| orders.last())
                    == Some(&255))
    }
    fn initial_gain(&self, channels: usize) -> f32 {
        let global = f32::from(self.data[48].min(128)) / 128.;
        let mv = u32::from(self.data[49].min(128));
        if self.legacy_modplug() {
            const PREAMP: [u32; 16] = [
                96, 96, 96, 112, 128, 136, 144, 152, 160, 164, 168, 172, 176, 180, 184, 188,
            ];
            let master = (2 * mv * 128) / PREAMP[channels.clamp(1, 31) / 2];
            global * master as f32 / (512. * amm_runtime::mixer::MASTER_HEADROOM)
        } else {
            global * mv as f32 / 128.
        }
    }
    fn sample_header(&self, slot: usize, zone: usize) -> Option<&[u8]> {
        let index = if self.flags & 4 == 0 { slot } else { zone };
        let &ptr = self.samples.get(index)?;
        self.data
            .get(ptr..)?
            .get(..80)
            .filter(|s| s.starts_with(b"IMPS"))
    }
    fn default_pan(&self, slot: usize, key: u8) -> Option<u8> {
        let mut instrument_pan = None;
        let zone = if self.flags & 4 != 0 {
            let &ptr = self.instruments.get(slot)?;
            let header = self.data.get(ptr..)?.get(..304)?;
            if word(self.data, 42).ok()? >= 0x200 && header[25] & 128 == 0 {
                instrument_pan = Some(header[25]);
            }
            usize::from(header[65 + 2 * usize::from(key)].checked_sub(1)?)
        } else {
            slot
        };
        let pan = self.sample_header(slot, zone)?[47];
        (if pan & 128 != 0 {
            Some(pan & 127)
        } else {
            instrument_pan
        })
        .map(|v| ((u16::from(v.min(64)) * 255 + 32) / 64) as u8)
    }
    pub fn tuning(&self, slot: usize, zone: usize) -> Option<u32> {
        let header = self.sample_header(slot, zone)?;
        Some(u32::from_le_bytes(header[60..64].try_into().ok()?).max(1))
    }
    pub fn instrument(&self, slot: usize, def: &InstrDefault) -> Instrument {
        use xmrs::core::instr_default::{
            DuplicateCheckAction as D, DuplicateCheckType as C, NewNoteAction as N,
        };
        let nna = match &def.behavior.duplicate_check {
            C::Off(n) => n,
            C::Note(d) | C::Sample(d) | C::Instrument(d) => match d {
                D::NoteCut(n) | D::NoteOff(n) | D::NoteFadeOut(n) => n,
            },
        };
        let e = &def.voice.volume_envelope;
        let range = |enabled: bool, a: usize, b: usize| -> Option<[u32; 2]> {
            if !e.enabled || !enabled {
                return None;
            }
            Some([e.point.get(a)?.frame as u32, e.point.get(b)?.frame as u32])
        };
        let mut inst = Instrument {
            period_mode: self.legacy_modplug().then_some(if self.flags & 8 != 0 {
                amm_runtime::tracker::PeriodMode::Linear
            } else {
                amm_runtime::tracker::PeriodMode::Amiga
            }),
            duplicate: match &def.behavior.duplicate_check {
                C::Off(_) => None,
                other => {
                    use amm_runtime::tracker::Duplicate;
                    let (kind, act) = match other {
                        C::Note(d) => (Duplicate::Note, d),
                        C::Sample(d) => (Duplicate::Sample, d),
                        C::Instrument(d) => (Duplicate::Instrument, d),
                        C::Off(_) => unreachable!(),
                    };
                    Some((
                        kind,
                        match act {
                            D::NoteCut(_) => EndAction::Cut,
                            D::NoteOff(_) => EndAction::Off,
                            D::NoteFadeOut(_) => EndAction::Fade,
                        },
                    ))
                }
            },
            next_note: match nna {
                N::NoteCut => EndAction::Cut,
                N::NoteOff => EndAction::Off,
                N::Continue => EndAction::Continue,
                N::NoteFadeOut => EndAction::Fade,
            },
            fade_per_tick: crate::tracker_mix::fraction(def.voice.volume_fadeout.as_q15_i16()),
            volume: if e.enabled {
                e.point
                    .iter()
                    .map(|p| (p.frame as u32, f32::from(p.value.to_byte_64()) / 64.))
                    .collect()
            } else {
                vec![]
            },
            sustain: range(
                e.sustain_enabled,
                e.sustain_start_point,
                e.sustain_end_point,
            ),
            repeat: range(e.loop_enabled, e.loop_start_point, e.loop_end_point),
            ..Default::default()
        };
        // IT2 stores up to 25 nodes; xmrs's XM envelope validity limit is 12.
        if word(self.data, 42).unwrap_or(0) >= 0x200
            && self.flags & 4 != 0
            && let Some(header) = self
                .instruments
                .get(slot)
                .and_then(|&p| self.data.get(p..)?.get(..550))
                .filter(|h| h.starts_with(b"IMPI"))
        {
            inst.pan_env = signed_envelope(&header[386..468]);
            let pitch = signed_envelope(&header[468..550]);
            if header[468] & 128 != 0 {
                inst.filter_env = pitch;
            } else {
                inst.pitch_env = pitch;
            }
            if header[58] & 128 != 0 || header[59] & 128 != 0 {
                inst.filter = Some([
                    if header[58] & 128 != 0 {
                        header[58] & 127
                    } else {
                        127
                    },
                    if header[59] & 128 != 0 {
                        header[59] & 127
                    } else {
                        0
                    },
                ]);
            }
            let env = &header[304..];
            let count = usize::from(env[1]).min(25);
            if env[0] & 1 != 0 && count > 0 {
                inst.volume = (0..count)
                    .map(|i| {
                        let k = 6 + i * 3;
                        (
                            u32::from(u16::from_le_bytes([env[k + 1], env[k + 2]])),
                            f32::from(env[k].min(64)) / 64.,
                        )
                    })
                    .collect();
                let span = |flag, a: usize, b: usize| -> Option<[u32; 2]> {
                    if env[0] & flag == 0 {
                        return None;
                    }
                    Some([
                        inst.volume.get(usize::from(env[a]))?.0,
                        inst.volume.get(usize::from(env[b]))?.0,
                    ])
                };
                inst.sustain = span(4, 4, 5);
                inst.repeat = span(2, 2, 3);
            }
        }
        inst
    }
}

fn signed_envelope(data: &[u8]) -> Option<amm_runtime::tracker::Envelope> {
    let count = usize::from(data[1]).min(25);
    if data[0] & 1 == 0 || count == 0 {
        return None;
    }
    let points: Vec<_> = data[6..]
        .as_chunks::<3>()
        .0
        .iter()
        .take(count)
        .map(|p| {
            (
                u32::from(u16::from_le_bytes([p[1], p[2]])),
                f32::from((p[0] as i8).clamp(-32, 32)),
            )
        })
        .collect();
    let range = |flag: u8, i: usize| -> Option<[u32; 2]> {
        if data[0] & flag == 0 {
            return None;
        }
        Some([
            points.get(data[i] as usize)?.0,
            points.get(data[i + 1] as usize)?.0,
        ])
    };
    Some(amm_runtime::tracker::Envelope {
        carry: data[0] & 8 != 0,
        sustain: range(4, 4),
        repeat: range(2, 2),
        points,
    })
}

#[derive(Default)]
struct Channel {
    slot: Option<usize>,
    instrument: Option<usize>,
    active: Option<usize>,
    first_tail: usize,
    offset: u8,
    high: u8,
    vib_speed: u8,
    vib_depth: u8,
    vib_phase: u8,
    vib_wave: u8,
    vibrato_noise: u32,
    retrig: u8,
    retrig_count: u8,
    porta: u8,
    slide: u8,
    special: u8,
    target: Option<u8>,
    period: u32,
    pitch: f64,
    volume: u8,
    pan: u8,
}
fn mix(p: &mut Project, ch: usize, tick: u32, parameter: MixParameter, value: u8, max: u8) {
    p.controls.push(Control {
        beat: f64::from(tick) / 24.,
        action: Action::Mix {
            easing: amm_runtime::spatial::Easing::Jump,
            tracks: vec![ch],
            parameter,
            percent: f32::from(value) * 100. / f32::from(max),
        },
    });
}
/// 한 행의 원래 시작 틱과 길이. 음표 지연을 적용해도 다른 채널의 기준은 바뀌지 않는다.
#[derive(Clone, Copy)]
struct RowTiming {
    tick: u32,
    speed: u8,
}

impl Channel {
    fn close(&mut self, t: &mut Track, beat: f64, end: Option<EndAction>) {
        if let Some(i) = self.active.take() {
            let n = &mut t.notes[i];
            n.len = (beat - n.at).max(0.001);
            n.articulation.as_mut().unwrap().end = end;
        }
        self.target = None;
    }
    fn level(&mut self, p: &mut Project, ch: usize, tick: u32, vol: u8) {
        if vol != self.volume {
            self.volume = vol;
            mix(p, ch, tick, MixParameter::NoteVolume, vol, 64);
        }
    }
    fn vibrato_tick(&mut self, old: bool, first: bool, amiga_period: Option<f64>) -> f32 {
        if !old || !first {
            self.vib_phase = self.vib_phase.wrapping_add(self.vib_speed * 4);
        }
        let phase = f32::from(self.vib_phase) / 256.;
        let wave = match self.vib_wave {
            1 => 1. - 2. * phase,
            2 => {
                if phase < 0.5 {
                    1.
                } else {
                    0.
                }
            }
            3 => {
                self.vibrato_noise = self
                    .vibrato_noise
                    .wrapping_mul(1664525)
                    .wrapping_add(1013904223);
                ((self.vibrato_noise >> 25) as f32 - 64.) / 64.
            }
            _ => (phase * std::f32::consts::TAU).sin(),
        };
        let units = ((wave * 64.).round() * f32::from(self.vib_depth)
            / if old { -32. } else { 64. })
        .trunc() as i32;
        if let Some(period) = amiga_period {
            let shifted = (period - f64::from(units)).max(1.);
            return (12. * (period / shifted).log2()).clamp(-128., 128.) as f32;
        }
        let units = if units.abs() >= 16 {
            units / 4 * 4
        } else {
            units
        };
        units as f32 / 64.
    }

    fn retrigger_due(&mut self, new_note: bool) -> bool {
        let interval = (self.retrig & 15).max(1);
        if new_note {
            self.retrig_count = interval;
            return false;
        }
        self.retrig_count = self.retrig_count.saturating_sub(1);
        if self.retrig_count != 0 {
            return false;
        }
        self.retrig_count = interval;
        true
    }

    // IT 음표 열은 새 발음, 기존 음의 목표 변경, 종료 명령 중 하나를 나타낸다.
    // 새 악기의 기본 팬은 이 행의 명시적인 팬 명령이 없을 때만 적용한다.
    fn note_column(
        &mut self,
        p: &mut Project,
        ch: usize,
        tick: u32,
        cell: Cell,
        glide: bool,
        source: &Source,
    ) -> Option<u8> {
        let raw = cell.note?;
        let beat = f64::from(tick) / 24.;
        if raw >= 120 {
            let action = match raw {
                253 => return None,
                255 => EndAction::Off,
                254 => EndAction::Cut,
                _ => EndAction::Fade,
            };
            self.close(&mut p.tracks[ch], beat, Some(action));
            return None;
        }
        let key = raw.saturating_add(12).min(127);
        if glide && self.active.is_some() {
            self.target = Some(key);
            return None;
        }
        let id = self.instrument?;
        self.close(&mut p.tracks[ch], beat, None);
        let (_, patch, sample) = p.voice(id, key);
        let default = (patch.default_level * 64.).round() as u8;
        let mut offset = if matches!(cell.effect, Some((15, _))) {
            (usize::from(self.high) << 16) + (usize::from(self.offset) << 8)
        } else {
            0
        };
        let limit = if patch.mode == PlayMode::Loop {
            patch.points[2]
        } else {
            sample.frames()
        };
        let limit = patch
            .sample_loops
            .and_then(|l| l.sustain)
            .map_or(limit, |r| r[1]);
        if offset >= limit {
            offset = if source.flags & 16 != 0 {
                sample.frames()
            } else {
                0
            };
        }
        let t = &mut p.tracks[ch];
        if t.notes.is_empty() {
            t.patch = id;
        }
        self.active = Some(t.notes.len());
        self.pitch = f64::from(key);
        self.period = 0;
        self.vib_phase = 0;
        self.retrig_count = 0;
        t.notes.push(Note {
            at: beat,
            len: 1.,
            key,
            strength: 1.,
            patch: Some(id),
            pitch_curve: None,
            articulation: Some(Articulation {
                offset,
                ..Default::default()
            }),
        });

        if cell.instrument.is_some() || t.notes.len() == 1 {
            self.level(p, ch, tick, default);
        }
        cell.instrument?;
        self.slot.and_then(|slot| source.default_pan(slot, raw))
    }

    // S70~S72 명령은 현재 발음을 제외하고, 아직 끝나지 않은 이전 음에만 보낸다.
    fn apply_tail_action(&mut self, track: &mut Track, tick: u32, action: EndAction) {
        for (i, n) in track.notes.iter_mut().enumerate().skip(self.first_tail) {
            if Some(i) == self.active {
                continue;
            }
            let art = n.articulation.as_mut().unwrap();
            if art.end == Some(EndAction::Cut)
                || art.tail.last().is_some_and(|p| p.1 == EndAction::Cut)
            {
                continue;
            }
            let elapsed = tick.saturating_sub((n.at * 24.).round() as u32);
            if elapsed > 0 {
                art.tail.push((elapsed, action));
            }
        }
        if action == EndAction::Cut {
            self.first_tail = self.active.unwrap_or(track.notes.len());
        }
    }

    // 글라이드는 발음 시작 틱 다음부터 진행한다. 각 모드의 주기 계산과 반올림 순서를 유지한다.
    fn glide_tick(&mut self, p: &mut Project, ch: usize, tick: u32, linear: bool) {
        let (Some(i), Some(target)) = (self.active, self.target) else {
            return;
        };
        let note = &p.tracks[ch].notes[i];
        let target = f64::from(target);
        let instrument = note.patch.unwrap();
        let (_, patch, sample) = p.voice(instrument, note.key);
        let next = if let Some(mode) = patch.tracker.as_ref().and_then(|t| t.period_mode) {
            let period = |key| {
                mode.period(
                    sample.rate,
                    i16::from(p.played_key(instrument, key)) - i16::from(patch.root),
                )
            };
            let base = period(note.key);
            self.period = mode.slide(
                if self.period == 0 { base } else { self.period },
                period(target as u8),
                self.porta,
            );
            f64::from(note.key)
                + 12.
                    * (mode.frequency(sample.rate, self.period) / mode.frequency(sample.rate, base))
                        .log2()
        } else if linear {
            self.pitch
                + (target - self.pitch)
                    .clamp(-f64::from(self.porta) / 16., f64::from(self.porta) / 16.)
        } else {
            let period = |key: f64| {
                1712. * 8363. / f64::from(sample.rate)
                    * 2f64.powf((f64::from(patch.root) - key) / 12.)
            };
            let current = period(self.pitch);
            let delta = f64::from(self.porta) * 4.;
            let next = current + (period(target) - current).clamp(-delta, delta);
            f64::from(patch.root) - 12. * (next * f64::from(sample.rate) / (1712. * 8363.)).log2()
        };
        if (next - self.pitch).abs() > 1e-6 {
            self.pitch = next;
            let note = &mut p.tracks[ch].notes[i];
            note.articulation.as_mut().unwrap().pitch.push((
                tick - (note.at * 24.).round() as u32,
                (next - f64::from(note.key)) as f32,
            ));
        }
    }

    fn row(
        &mut self,
        p: &mut Project,
        ch: usize,
        RowTiming { tick, speed }: RowTiming,
        cell: Cell,
        mapping: &[Option<usize>],
        source: &Source,
    ) {
        let (effect, mut param) = cell.effect.unwrap_or_default();
        if effect == 19 {
            if param == 0 {
                param = self.special;
            } else {
                self.special = param;
            }
        }
        if let Some(slot) = cell.instrument.filter(|&i| i > 0) {
            self.slot = Some(usize::from(slot - 1));
            self.instrument = mapping.get(usize::from(slot - 1)).copied().flatten();
        }
        let delay = if effect == 19 && param >> 4 == 13 {
            (param & 15).max(1)
        } else {
            0
        };
        if delay >= speed {
            return;
        }
        let tick = tick + u32::from(delay);
        let speed = speed - delay;
        if effect == 15 && param != 0 {
            self.offset = param;
        }
        if effect == 19 && param >> 4 == 10 {
            self.high = param & 15;
        }
        let vol_porta = cell.volume.filter(|v| (193..=202).contains(v));
        let glide = effect == 7 || effect == 12 || vol_porta.is_some();
        if effect == 7 && param != 0 {
            self.porta = param;
        }
        if let Some(v) = vol_porta.filter(|&v| v > 193) {
            self.porta = [0, 1, 4, 8, 16, 32, 64, 96, 128, 255][usize::from(v - 193)];
        }
        let default_pan = self.note_column(p, ch, tick, cell, glide, source);
        if effect == 19 && (0x70..=0x72).contains(&param) {
            let action =
                [EndAction::Cut, EndAction::Off, EndAction::Fade][usize::from(param - 0x70)];
            self.apply_tail_action(&mut p.tracks[ch], tick, action);
        }
        if let Some(vol) = cell.volume.filter(|&v| v <= 64) {
            self.level(p, ch, tick, vol);
        }
        let pan = if effect == 24 {
            Some(param)
        } else {
            cell.volume
                .filter(|v| (128..=192).contains(v))
                .map(|v| ((u16::from(v - 128) * 255 + 32) / 64) as u8)
        };
        if let Some(pan) = pan.or(default_pan)
            && self.pan != pan
        {
            self.pan = pan;
            mix(p, ch, tick, MixParameter::Pan, pan, 255);
        }
        if matches!(effect, 4 | 11 | 12) && param != 0 {
            self.slide = param;
        }
        if effect == 19 && param >> 4 == 3 {
            self.vib_wave = param & 3;
        }
        if matches!(effect, 8 | 21) {
            if param >> 4 != 0 {
                self.vib_speed = param >> 4;
            }
            if param & 15 != 0 {
                self.vib_depth = (param & 15) * if effect == 21 { 1 } else { 4 };
            }
        }
        let column = cell.volume.filter(|v| (203..=212).contains(v));
        if let Some(depth) = column.filter(|&v| v > 203) {
            self.vib_depth = (depth - 203) * 4;
        }
        let vibrating = matches!(effect, 8 | 11 | 21) || column.is_some();
        let amiga_period = self
            .active
            .filter(|_| vibrating && source.flags & 8 == 0)
            .map(|i| {
                let note = &p.tracks[ch].notes[i];
                let id = note.patch.unwrap();
                let (_, patch, sample) = p.voice(id, note.key);
                let key = f64::from(p.played_key(id, note.key)) + self.pitch - f64::from(note.key);
                1712. * 8363. / f64::from(sample.rate)
                    * 2f64.powf((f64::from(patch.root) - key) / 12.)
            });
        if effect == 17 && param != 0 {
            self.retrig = param;
        }
        for k in 0..speed {
            if let Some(i) = self.active {
                let displaced = vibrating
                    .then(|| self.vibrato_tick(source.flags & 16 != 0, k == 0, amiga_period));
                let retrigger = effect == 17 && self.retrigger_due(k == 0 && cell.note.is_some());
                let note = &mut p.tracks[ch].notes[i];
                let at = tick + u32::from(k) - (note.at * 24.).round() as u32;
                let art = note.articulation.as_mut().unwrap();
                if let Some(pitch) = displaced {
                    if art.vibrato.last().is_some_and(|p| p.0 == at) {
                        art.vibrato.pop();
                    }
                    if art.vibrato.last().map_or(0., |p| p.1) != pitch {
                        art.vibrato.push((at, pitch));
                    }
                    if k + 1 == speed && pitch != 0. {
                        art.vibrato.push((at + 1, 0.));
                    }
                }
                if retrigger && at != 0 {
                    art.retrigger.push(at);
                    let v = self.volume.min(64);
                    let vol = match self.retrig >> 4 {
                        1..=5 => v.saturating_sub(1 << ((self.retrig >> 4) - 1)),
                        6 => (u16::from(v) * 10 / 16) as u8,
                        7 => v / 2,
                        9..=13 => v.saturating_add(1 << ((self.retrig >> 4) - 9)),
                        14 => v + v / 2,
                        15 => v * 2,
                        _ => v,
                    };
                    self.level(p, ch, tick + u32::from(k), vol.min(64));
                }
            }
            if effect == 19 && param >> 4 == 12 && k == (param & 15).max(1) {
                if source.legacy_modplug() {
                    self.level(p, ch, tick + u32::from(k), 0);
                } else {
                    self.close(
                        &mut p.tracks[ch],
                        f64::from(tick + u32::from(k)) / 24.,
                        Some(EndAction::Cut),
                    );
                }
            }
            if matches!(effect, 4 | 11 | 12) {
                let (up, down) = (self.slide >> 4, self.slide & 15);
                let delta = match (up, down, k) {
                    (u, 15, 0) if u > 0 => i16::from(u),
                    (15, d, 0) if d > 0 => -i16::from(d),
                    (u, 0, k) if k > 0 => i16::from(u),
                    (0, d, k) if k > 0 => -i16::from(d),
                    _ => 0,
                };
                self.level(
                    p,
                    ch,
                    tick + u32::from(k),
                    (i16::from(self.volume) + delta).clamp(0, 64) as u8,
                );
            }
            if k > 0 && glide {
                self.glide_tick(p, ch, tick + u32::from(k), source.flags & 8 != 0);
            }
        }
    }
}
pub(super) fn arrange(
    p: &mut Project,
    m: &Module,
    source: &Source,
    mapping: &[Option<usize>],
) -> Result<()> {
    let count = m.get_num_channels();
    ensure!((1..=64).contains(&count), "IT 채널 수 오류");
    let fallback = mapping
        .iter()
        .flatten()
        .next()
        .copied()
        .context("IT 샘플 악기 없음")?;
    let mut channels = Vec::new();
    for ch in 0..count {
        let id = p.track(&format!("CH {:02}", ch + 1), fallback);
        let pan = source.data[64 + ch];
        p.tracks[id].mute = pan & 128 != 0;
        p.tracks[id].volume = ((u16::from(source.data[128 + ch].min(64)) * 100 + 32) / 64) as u8;
        let pan = ((u16::from((pan & 127).min(64)) * 255 + 32) / 64) as u8;
        mix(p, ch, 0, MixParameter::Pan, pan, 255);
        let gain = source.initial_gain(count);
        p.controls.push(Control {
            beat: 0.,
            action: Action::Mix {
                easing: amm_runtime::spatial::Easing::Jump,
                tracks: vec![ch],
                parameter: MixParameter::Expression,
                percent: gain * 100.,
            },
        });
        channels.push(Channel {
            pan,
            volume: 255,
            ..Default::default()
        });
    }
    let mut bpm = p.bpm;
    let mut end = 0.;
    for row in m.timeline_map.entries.iter().filter(|e| e.song == 0) {
        let pat = source
            .patterns
            .get(row.pattern_idx as usize)
            .context("IT 패턴 번호 오류")?;
        let beat = f64::from(row.tick) / 24.;
        end = beat + f64::from(row.speed_at_row) / 24.;
        let tempo = f64::from(row.bpm_at_row).clamp(10., 999.);
        if tempo != bpm {
            p.controls.push(Control {
                beat,
                action: Action::Tempo(tempo),
            });
            bpm = tempo;
        }
        let timing = RowTiming {
            tick: row.tick,
            speed: row.speed_at_row,
        };
        for (&(_, ch), &cell) in pat.range((row.row_idx as usize, 0)..=(row.row_idx as usize, 63)) {
            if let Some(channel) = channels.get_mut(ch) {
                channel.row(p, ch, timing, cell, mapping, source);
            }
        }
    }
    p.tracker_end = Some(end);
    for (ch, t) in channels.iter_mut().zip(&mut p.tracks) {
        ch.close(t, end, Some(EndAction::Cut));
    }
    // A sample default and an explicit column can write the same register in the
    // same tick. Keep the final write before combining channels by value.
    p.controls.sort_by(|a, b| a.beat.total_cmp(&b.beat));
    let mut tick = None;
    let mut registers = std::collections::HashSet::new();
    p.controls.reverse();
    p.controls.retain(|c| {
        if tick != Some(c.beat) {
            tick = Some(c.beat);
            registers.clear();
        }
        match &c.action {
            Action::Mix {
                tracks, parameter, ..
            } => registers.insert((tracks[0], *parameter)),
            _ => true,
        }
    });
    p.controls.reverse();
    crate::tracker_mix::group_by_tick(&mut p.controls);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packed_memory_and_glide_do_not_retrigger() {
        // An explicit note/FX followed by a packed reuse of both columns.
        let bytes = [
            0, 11, 0, 2, 0, 0, 0, 0, 0, 129, 9, 48, 15, 1, 0, 129, 0x90, 0, 0, 0,
        ];
        let decoded = pattern(&bytes, 1).unwrap();
        assert_eq!(decoded[&(1, 0)].effect, Some((15, 1)));
        assert_eq!(decoded[&(1, 0)].note, Some(48));

        let mut p = Project::studio();
        let patch = p.tracks[0].patch;
        p.tracks[0].notes.clear();
        let source = Source {
            data: &[],
            samples: vec![],
            patterns: vec![],
            instruments: vec![],
            flags: 8,
        };
        let mut channel = Channel::default();
        let mut row = |tick, note, effect| {
            channel.row(
                &mut p,
                0,
                RowTiming { tick, speed: 3 },
                Cell {
                    note: Some(note),
                    instrument: Some(1),
                    effect: Some(effect),
                    ..Default::default()
                },
                &[Some(patch)],
                &source,
            )
        };
        row(0, 48, (15, 1));
        row(3, 50, (7, 16));
        row(6, 52, (15, 0));
        let notes = &p.tracks[0].notes;
        assert_eq!(notes.len(), 2);
        assert_eq!(notes[0].len, 0.25);
        for n in notes {
            assert_eq!(n.articulation.as_ref().unwrap().offset, 256);
        }
        assert_eq!(
            notes[0].articulation.as_ref().unwrap().pitch,
            vec![(4, 1.), (5, 2.)]
        );
    }
    #[test]
    fn tail_cut_skips_the_current_note_and_is_not_repeated() {
        let mut p = Project::studio();
        let patch = p.tracks[0].patch;
        let source = Source {
            data: &[],
            samples: vec![],
            patterns: vec![],
            instruments: vec![],
            flags: 8,
        };
        let mut channel = Channel::default();
        // 같은 행의 새 음은 유지하고 앞 음의 잔향에만 S70을 한 번 기록한다.
        for (tick, note, effect) in [
            (0, Some(48), None),
            (3, Some(52), Some((19, 0x70))),
            (6, None, Some((19, 0x70))),
            (9, Some(255), None),
        ] {
            channel.row(
                &mut p,
                0,
                RowTiming { tick, speed: 3 },
                Cell {
                    note,
                    instrument: Some(1),
                    effect,
                    ..Default::default()
                },
                &[Some(patch)],
                &source,
            );
        }
        let notes = &p.tracks[0].notes;
        assert_eq!(notes.len(), 2);
        let first = notes[0].articulation.as_ref().unwrap();
        let last = notes[1].articulation.as_ref().unwrap();
        assert_eq!(first.tail, [(3, EndAction::Cut)]);
        assert!(last.tail.is_empty());
        assert_eq!(last.end, Some(EndAction::Off));
    }
    #[test]
    fn delayed_notes_and_cuts_recall_the_special_register() {
        let mut p = Project::studio();
        let patch = p.tracks[0].patch;
        let source = Source {
            data: &[],
            samples: vec![],
            patterns: vec![],
            instruments: vec![],
            flags: 8,
        };
        let mut channel = Channel::default();
        for (start, note, param) in [
            (0, Some(48), 0xd2),
            (4, Some(50), 0),
            (8, None, 0xc1),
            (12, Some(53), 0xd5),
        ] {
            channel.row(
                &mut p,
                0,
                RowTiming {
                    tick: start,
                    speed: 4,
                },
                Cell {
                    note,
                    instrument: Some(1),
                    effect: Some((19, param)),
                    ..Default::default()
                },
                &[Some(patch)],
                &source,
            );
        }
        let notes = &p.tracks[0].notes;
        assert_eq!(notes.len(), 2);
        assert_eq!(notes[0].at, 2. / 24.);
        assert_eq!(notes[1].at, 6. / 24.);
        assert_eq!(notes[1].len, 3. / 24.);
        assert_eq!(
            notes[1].articulation.as_ref().unwrap().end,
            Some(EndAction::Cut)
        );
    }

    /// Solo renders keep the channel's controls and voice history from song start.
    #[test]
    #[ignore = "local IT comparison, set IT_QA_INPUT and IT_QA_OUTPUT"]
    fn render_channel_excerpts() -> Result<()> {
        let p = super::super::file(Path::new(&std::env::var("IT_QA_INPUT")?))?;
        let out = std::path::PathBuf::from(std::env::var("IT_QA_OUTPUT")?);
        fs::create_dir_all(&out)?;
        let start: usize = std::env::var("IT_QA_SECOND")?.parse()?;
        for index in 0..p.tracks.len() {
            let mut project = p.clone();
            for (i, t) in project.tracks.iter_mut().enumerate() {
                if i != index {
                    t.notes.clear();
                }
            }
            project.details = serde_json::Value::Null;
            let mut player = amm_runtime::Player::from_project(
                project,
                48000,
                amm_runtime::spatial::Layout::Stereo,
            )?;
            let spec = hound::WavSpec {
                channels: 2,
                sample_rate: 48000,
                bits_per_sample: 32,
                sample_format: hound::SampleFormat::Float,
            };
            let mut writer =
                hound::WavWriter::create(out.join(format!("ch-{:02}.wav", index + 1)), spec)?;
            player.play();
            let mut buf = [0.; 4096];
            for second in 0..start + 3 {
                let mut remaining = 48000;
                while remaining > 0 {
                    let frames = remaining.min(buf.len() / 2);
                    let block = &mut buf[..2 * frames];
                    player.render(block);
                    if second >= start {
                        for sample in block {
                            writer.write_sample(*sample)?;
                        }
                    }
                    remaining -= frames;
                }
            }
            writer.finalize()?;
        }
        Ok(())
    }
    #[test]
    #[ignore = "requires a local IT fixture; IT_QA_OUTPUT is a new output directory"]
    fn round_trip_local_performance() -> Result<()> {
        let input = std::path::PathBuf::from(std::env::var("IT_QA_INPUT")?);
        let project = super::super::file(&input)?;
        let out = std::path::PathBuf::from(std::env::var("IT_QA_OUTPUT")?);
        fs::create_dir_all(&out)?;
        let path = if std::env::var_os("IT_QA_LIMIT").is_some() {
            out.join(input.file_name().context("IT filename")?)
                .with_extension("amm")
        } else {
            out.join("fantasy-girl.amm")
        };
        project.save(&path)?;
        let mut reopened = Project::open(&path)?;
        // An effect-disabled control uses exactly the saved song, samples and tempo.
        let disabled = std::env::var("IT_QA_DISABLE").ok();
        if let Some(effect) = disabled.as_deref() {
            for patch in &mut reopened.patches {
                if let Some(t) = &mut patch.tracker {
                    match effect {
                        "dct" => t.duplicate = None,
                        "pan" => t.pan_env = None,
                        "pitch" => t.pitch_env = None,
                        "filter" => t.filter_env = None,
                        "vibrato" | "retrig" => {}
                        _ => anyhow::bail!("unknown effect {effect}"),
                    }
                }
            }
            for note in reopened.tracks.iter_mut().flat_map(|t| &mut t.notes) {
                if let Some(a) = &mut note.articulation {
                    match effect {
                        "vibrato" => a.vibrato.clear(),
                        "retrig" => a.retrigger.clear(),
                        _ => {}
                    }
                }
            }
        }
        let n = reopened.tracks.iter().flat_map(|t| &t.notes);
        eprintln!(
            "tracks={} patches={} notes={} offsets={} glides={} controls={} end={}",
            reopened.tracks.len(),
            reopened.patches.len(),
            n.clone().count(),
            n.clone()
                .filter(|n| n.articulation.as_ref().is_some_and(|a| a.offset != 0))
                .count(),
            n.filter(|n| n.articulation.as_ref().is_some_and(|a| !a.pitch.is_empty()))
                .count(),
            reopened.controls.len(),
            reopened.end()
        );
        let mut song = amm_runtime::Player::from_project(
            reopened.clone(),
            48000,
            amm_runtime::spatial::Layout::Stereo,
        )?;
        let wav = hound::WavSpec {
            channels: 2,
            sample_rate: 48000,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let name = disabled.map_or_else(
            || "converted.wav".to_owned(),
            |e| format!("without-{e}.wav"),
        );
        let mut writer = hound::WavWriter::create(out.join(name), wav)?;
        song.play();
        let mut buf = [0.; 2048];
        let mut attack = Vec::new();
        let limit = std::env::var("IT_QA_LIMIT")
            .ok()
            .map(|v| v.parse::<usize>())
            .transpose()?;
        let frames = (song.duration_seconds() * 48000.).round() as usize;
        let frames = limit.map_or(frames, |sec| frames.min(sec * 48000));
        for i in 0..frames.div_ceil(1024) {
            let buf = &mut buf[..(frames - i * 1024).min(1024) * 2];
            song.render(buf);
            if i < 48 {
                attack.extend_from_slice(buf);
            }
            for &value in buf.iter() {
                writer.write_sample(value)?;
            }
        }
        writer.finalize()?;
        if limit.is_some() {
            return Ok(());
        }
        if let Ok(text) = std::env::var("IT_QA_SECOND") {
            let sec = text.parse::<usize>()?;
            let beat = reopened.playback_tempo(reopened.bpm, 48000) * sec as f64 / 60.;
            let mut editor = amm_runtime::Player::from_project(
                reopened.clone(),
                48000,
                amm_runtime::spatial::Layout::Stereo,
            )?;
            let mut mixer =
                amm_runtime::mixer::Mixer::with_output(48000, amm_runtime::spatial::Layout::Stereo);
            mixer.apply([amm_runtime::mixer::Sound::ChannelLevels(
                reopened.channel_levels(),
            )]);
            editor.seek(beat);
            editor.attach_to_mixer(&mut mixer);
            let mut reader = hound::WavReader::open(out.join("converted.wav"))?;
            reader.seek((sec * 48000).try_into()?)?;
            let reference = reader
                .samples::<f32>()
                .take(2 * 48000)
                .collect::<std::result::Result<Vec<_>, _>>()?;
            let mut energy = 0.;
            let mut error = 0.;
            let mut heard = 0;
            while heard < 48000 {
                let frames = (48000 - heard).min(317);
                editor.render_editor(&mut mixer, frames, |i, samples| {
                    for (side, &v) in samples.iter().enumerate() {
                        let r = f64::from(reference[(heard + i) * 2 + side]);
                        error += (r - f64::from(v)).powi(2);
                        energy += r * r;
                    }
                });
                heard += frames;
            }
            eprintln!(
                "editor seek {sec}s residual/reference RMS: {:.6}",
                (error / energy).sqrt()
            );
            assert!(
                error / energy < 0.0025,
                "seek must restore the sounding voices"
            );
        }
        for track in &mut reopened.tracks {
            for n in &mut track.notes {
                if n.at < 2. {
                    n.key = n.key.saturating_sub(5);
                }
            }
        }
        let mut edited = amm_runtime::Player::from_project(
            reopened,
            48000,
            amm_runtime::spatial::Layout::Stereo,
        )?;
        edited.play();
        let mut different = false;
        for reference in attack.as_chunks::<2048>().0 {
            edited.render(&mut buf);
            different |= &buf != reference;
        }
        assert!(different, "edited keys must affect the reopened AMM audio");
        Ok(())
    }
}
