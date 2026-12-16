//! Generate the original sample project used by all three engine examples.
use amm_runtime::project::{Action, Control, Family, Note, Project};
fn main() -> anyhow::Result<()> {
    let mut song = Project::empty();
    song.title = "First Light".into();
    song.bpm = 120.;
    let pcm = (0..16000)
        .map(|i| {
            let t = i as f32 / 16000.;
            let phase = std::f32::consts::TAU * 261.6256 * t;
            ((phase.sin() + 0.25 * (2. * phase).sin()) * (-4. * t).exp() * 17000.) as i16
        })
        .collect();
    let patch = song.add("Bell keys", 16000, pcm, 60, Family::Keys);
    let track = song.track("Melody", patch);
    for (i, key) in [60, 64, 67, 72, 71, 67, 64, 60].into_iter().enumerate() {
        song.tracks[track].notes.push(Note {
            pitch_curve: None,
            articulation: None,
            at: i as f64 * 0.5,
            len: 0.43,
            key,
            strength: 104. / 127.,
            patch: None,
        });
    }
    song.controls.push(Control {
        beat: 2.,
        action: Action::Tempo(100.),
    });
    song.save(std::path::Path::new("examples/first-light.amm"))
}
