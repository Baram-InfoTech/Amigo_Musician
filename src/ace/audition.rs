//! Build aligned takes off the UI thread. Changing a part only switches PCM
//! references, so the audio thread never reads files or renders a new song.
use super::{Album, Model, Selection, part::choice::Sources};
use crate::{
    busy::Task,
    project::{Action, Pcm, PcmFormat, Project, Sample},
};
use amm_runtime::{Player, spatial::Layout};
use anyhow::{Context, Result, ensure};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum Monitor {
    #[default]
    Recording,
    Solo(usize),
    Ensemble,
}

pub(super) struct Audition {
    voices: Vec<[Sample; 2]>,
    mixes: Vec<(Vec<Model>, Sample)>,
    backing: Sample,
}

fn render(
    score: Project,
    rate: u32,
    frames: usize,
    cancelled: &AtomicBool,
    step: (usize, usize),
) -> Result<Sample> {
    let mut player = Player::from_project(score, rate, Layout::Stereo)?;
    player.play();
    let mut pcm = Vec::new();
    let len = frames.checked_mul(2).context("비교 음원이 너무 깁니다.")?;
    pcm.try_reserve_exact(len)?;
    pcm.resize(len, 0.);
    for (i, block) in pcm.chunks_mut(4096).enumerate() {
        amm_runtime::progress::report((step.0 * len + i * 4096) as u64, (step.1 * len) as u64);
        ensure!(!cancelled.load(Ordering::Relaxed), "비교 준비 취소");
        if !player.playing() {
            break;
        }
        player.render(block);
    }
    ensure!(pcm.iter().all(|x| x.is_finite()), "독주 파형을 확인하세요.");
    Ok(Sample {
        rate,
        channels: 2,
        format: PcmFormat::F32,
        source: String::new(),
        pcm: Arc::new(Pcm::from_values(pcm)),
    })
}

impl Audition {
    pub fn start(album: &Album) -> Result<Task<Self>> {
        let dir = album.dir.clone();
        let selected = album
            .decisions
            .iter()
            .map(|d| d.selected)
            .collect::<Vec<_>>();
        let n = selected.len();
        let mut mixes = vec![
            (selected.clone(), album.tracks[1].clone()),
            (vec![Model::Flash; n], album.tracks[3].clone()),
            (vec![Model::Lego; n], album.tracks[4].clone()),
        ];
        let rate = album.tracks[1].rate;
        let frames = album.tracks[1].frames();
        Task::interruptible("ace-audition", move |cancelled| {
            amm_runtime::progress::report(0, 1);
            let (src, mut score, other) = Sources::open(&dir, n)?;
            ensure!(
                src.decisions
                    .iter()
                    .map(|d| d.selected)
                    .eq(selected.iter().copied()),
                "자동 선택 결과가 변경되었습니다."
            );
            // Match the linear timeline used by comparison_export.
            score
                .controls
                .retain(|c| !matches!(c.action, Action::Jump { .. }));
            score
                .song_info
                .initial_controls
                .retain(|a| !matches!(a, Action::Jump { .. }));
            let total = 2 * n
                + 1
                + if n == 2 {
                    1 + usize::from(selected[0] == selected[1])
                } else {
                    0
                };
            let mut done = 0;
            let mut prepare = |project| {
                let result = render(project, rate, frames, cancelled, (done, total));
                done += 1;
                result
            };
            let mut voices = Vec::with_capacity(n);
            for (i, &id) in src.tracks.iter().enumerate() {
                let mut solo = score.clone();
                for (j, t) in solo.tracks.iter_mut().enumerate() {
                    t.solo = j == id;
                    t.mute = j != id;
                    if j != id {
                        t.notes.clear();
                    }
                }
                let first = prepare(solo.clone())?;
                solo.tracks[id].notes.clone_from(&other[i]);
                let second = prepare(solo)?;
                voices.push(match selected[i] {
                    Model::Flash => [first, second],
                    Model::Lego => [second, first],
                });
            }

            if n == 2 {
                // Two voices need at most two extra renders. Preserve the complete
                // master and send processing, including nonlinear effects.
                for picks in [
                    vec![Model::Flash, Model::Lego],
                    vec![Model::Lego, Model::Flash],
                ] {
                    if picks == selected {
                        continue;
                    }
                    let mut mix = score.clone();
                    for (i, &id) in src.tracks.iter().enumerate() {
                        if picks[i] != selected[i] {
                            mix.tracks[id].notes.clone_from(&other[i]);
                        }
                    }
                    mixes.push((picks, prepare(mix)?));
                }
            }
            // Segmented mixes also need an uninterrupted accompaniment when
            // just one of the parts is being auditioned in alternation.
            for &id in &src.tracks {
                score.tracks[id].notes.clear();
            }
            let backing = prepare(score)?;
            Ok(Self {
                voices,
                mixes,
                backing,
            })
        })
    }

    pub fn samples<'a>(&'a self, monitor: Monitor, picks: &[Model]) -> Vec<&'a Sample> {
        let voice = |i: usize| &self.voices[i][usize::from(picks[i] == Model::Lego)];
        if let Monitor::Solo(i) = monitor {
            return vec![voice(i)];
        }
        if let Some((_, mix)) = self.mixes.iter().find(|(models, _)| models == picks) {
            return vec![mix];
        }
        std::iter::once(&self.backing)
            .chain((0..picks.len()).map(voice))
            .collect()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Target {
    Part(usize),
    All,
}

pub(super) struct Alternation {
    pub target: Target,
    pub model: Model,
    lego_pcm: usize,
}

impl Alternation {
    pub fn new(target: Target) -> Self {
        Self {
            target,
            model: Model::Flash,
            lego_pcm: 0,
        }
    }

    pub fn follow(&mut self, identity: usize) {
        self.model = if identity == self.lego_pcm {
            Model::Lego
        } else {
            Model::Flash
        };
    }

    pub fn order<'a>(&mut self, [flash, lego]: [&'a Sample; 2]) -> [&'a Sample; 2] {
        self.lego_pcm = Arc::as_ptr(&lego.pcm) as usize;
        match self.model {
            Model::Flash => [flash, lego],
            Model::Lego => [lego, flash],
        }
    }
}

impl Audition {
    /// The first layer alternates. Every other layer plays the same loop on
    /// both passes. Never change the user's picks to audition a candidate.
    pub fn alternating(
        &self,
        monitor: Monitor,
        picks: &[Model],
        target: Target,
    ) -> Result<([&Sample; 2], Vec<&Sample>)> {
        let mut fixed = Vec::new();
        let takes = if let Monitor::Solo(i) = monitor {
            self.voices[i].each_ref()
        } else if picks.len() > 2
            && let Target::Part(i) = target
        {
            // A cached full mix and individual stems cannot be interchanged
            // mid-loop. Use the same backing for both versions here.
            fixed.push(&self.backing);
            for (j, &model) in picks.iter().enumerate() {
                if j != i {
                    fixed.push(&self.voices[j][usize::from(model == Model::Lego)]);
                }
            }
            self.voices[i].each_ref()
        } else {
            // For two parts all four full mixes are available, including FX.
            [Model::Flash, Model::Lego].map(|model| {
                let mut choice = picks.to_vec();
                match target {
                    Target::Part(i) => choice[i] = model,
                    Target::All => choice.fill(model),
                }
                self.samples(Monitor::Ensemble, &choice)[0]
            })
        };
        let [a, b] = takes;
        ensure!(
            a.channels == b.channels && a.frames() == b.frames() && a.rate == b.rate,
            "Flash와 Lego의 음원 길이 또는 형식이 달라 교대 재생할 수 없습니다."
        );
        Ok((takes, fixed))
    }
}

pub(super) struct Layer<'a> {
    pub sample: &'a Sample,
    pub next: Option<Arc<Pcm>>,
    pub cues: Vec<(usize, Arc<Pcm>)>,
}

impl<'a> Layer<'a> {
    pub fn plain(sample: &'a Sample) -> Self {
        Self {
            sample,
            next: None,
            cues: vec![],
        }
    }
}

impl Audition {
    pub fn layers(
        &self,
        monitor: Monitor,
        plan: &Selection,
        rotation: Option<&mut Alternation>,
    ) -> Result<Vec<Layer<'_>>> {
        let mut layers = Vec::new();
        let mut skip = None;
        if let Some(a) = rotation {
            // Keep the alternating voice first for the playback cursor.
            let segmented = !plan.regions.is_empty() && monitor == Monitor::Ensemble;
            let mode = if segmented && let Target::Part(i) = a.target {
                skip = Some(i);
                Monitor::Solo(i)
            } else {
                monitor
            };
            let (takes, fixed) = self.alternating(mode, &plan.picks, a.target)?;
            let [first, second] = a.order(takes);
            layers.push(Layer {
                next: Some(second.pcm.clone()),
                ..Layer::plain(first)
            });
            if skip.is_none() {
                layers.extend(fixed.into_iter().map(Layer::plain));
                return Ok(layers);
            }
        } else if plan.regions.is_empty() {
            return Ok(self
                .samples(monitor, &plan.picks)
                .into_iter()
                .map(Layer::plain)
                .collect());
        }
        if monitor == Monitor::Ensemble {
            layers.push(Layer::plain(&self.backing));
        }
        for (i, takes) in self.voices.iter().enumerate() {
            if skip == Some(i) || matches!(monitor, Monitor::Solo(j) if i != j) {
                continue;
            }
            let take = |model| &takes[usize::from(model == Model::Lego)];
            let cues = plan.cues(i);
            let mut layer = Layer::plain(take(cues[0].1));
            if cues.len() > 1 {
                layer.cues = cues
                    .into_iter()
                    .map(|(t, m)| {
                        (
                            (t * layer.sample.rate as f32).round() as usize,
                            take(m).pcm.clone(),
                        )
                    })
                    .collect();
            }
            layers.push(layer);
        }
        Ok(layers)
    }
}
