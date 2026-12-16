//! Horizontal speaker beds in WAVE order. Positions use right, forward, height.
mod automation;
pub use automation::{Automation, Easing, Position};

pub const LISTENER: [f32; 3] = [0.; 3];

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Layout {
    Mono,
    Stereo,
    Quad,
    Surround51,
    Surround71,
}

impl Layout {
    pub fn channels(self) -> usize {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Quad => 4,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
        }
    }
    pub fn from_channels(n: u16) -> Option<Self> {
        Some(match n {
            1 => Self::Mono,
            2 => Self::Stereo,
            4 => Self::Quad,
            6 => Self::Surround51,
            8 => Self::Surround71,
            _ => return None,
        })
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Mono => "Mono",
            Self::Stereo => "Stereo",
            Self::Quad => "Quad",
            Self::Surround51 => "5.1",
            Self::Surround71 => "7.1",
        }
    }
    /// Map device (ALSA on Linux, WAVE elsewhere) slots to the internal WAVE speaker order.
    pub fn device_order(self) -> [usize; 8] {
        if cfg!(target_os = "linux") && self.channels() >= 6 {
            [0, 1, 4, 5, 2, 3, 6, 7]
        } else {
            [0, 1, 2, 3, 4, 5, 6, 7]
        }
    }
    // Sorted azimuths and corresponding interleaved output slots. LFE is a separate bus.
    fn speakers(self) -> &'static [(f32, usize)] {
        match self {
            Self::Surround71 => &[
                (-150., 4),
                (-90., 6),
                (-30., 0),
                (0., 2),
                (30., 1),
                (90., 7),
                (150., 5),
            ],
            Self::Surround51 => &[(-110., 4), (-30., 0), (0., 2), (30., 1), (110., 5)],
            Self::Quad => &[(-135., 2), (-45., 0), (45., 1), (135., 3)],
            _ => &[],
        }
    }
}
pub(crate) fn gains(layout: Layout, position: Option<[f32; 3]>, stereo: [f32; 2]) -> [f32; 8] {
    let mut gains = [0.; 8];
    let [left, right] = stereo;
    let [x, y, z] = position.unwrap_or(LISTENER);
    let level = left.max(right);
    if level == 0. {
        return gains;
    }
    let pan = (right - left) / level;
    let distance = x.hypot(y).hypot(z);
    let gain = level / (1. + 0.45 * distance);
    if layout == Layout::Mono {
        gains[0] = gain;
        return gains;
    }
    if layout == Layout::Stereo {
        let balance = (x / (1. + z.abs()) + pan).clamp(-1., 1.);
        let (r, l) = ((balance + 1.) * std::f32::consts::FRAC_PI_4).sin_cos();
        // Keep the authored left/right mix at the listener, including tracker pan.
        let local = (distance * 4.).min(1.);
        gains[0] = (left * (1. - local) + level * l * local) / (1. + 0.45 * distance);
        gains[1] = (right * (1. - local) + level * r * local) / (1. + 0.45 * distance);
        return gains;
    }
    let speakers = layout.speakers();
    let angle = (x.atan2(y).to_degrees() + pan * 60. + 180.).rem_euclid(360.) - 180.;
    let hi = speakers.partition_point(|&(a, _)| a <= angle);
    let (a, i) = speakers[(hi + speakers.len() - 1) % speakers.len()];
    let (b, j) = speakers[hi % speakers.len()];
    let t = (angle - a).rem_euclid(360.) / (b - a).rem_euclid(360.);
    let (r, l) = (t * std::f32::consts::FRAC_PI_2).sin_cos();
    gains[i] = l;
    gains[j] = r;
    // Elevation broadens the horizontal image. A 7.1 bed has no overhead speaker.
    // At the listener there is no azimuth. Fade continuously to a surrounding image.
    let spread = (1. - (x.hypot(y) * 4.).min(1.)).max(z.abs() * 0.5);
    let mut power = 0.;
    for &(angle, i) in speakers {
        let side = angle.to_radians().sin();
        let local_pan = 1. - pan.abs() * 0.5 + side * pan * 0.5;
        gains[i] = gains[i] * (1. - spread) + spread * local_pan / (speakers.len() as f32).sqrt();
        power += gains[i] * gains[i];
    }
    for &(_, i) in speakers {
        gains[i] *= gain / power.sqrt();
    }
    gains
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Player;
    const SONG: &[u8] = include_bytes!("../../examples/first-light.amm");
    #[test]
    fn missing_positions_sound_like_the_listener_in_every_layout() {
        for layout in [
            Layout::Mono,
            Layout::Stereo,
            Layout::Quad,
            Layout::Surround51,
            Layout::Surround71,
        ] {
            for lr in [[1., 1.], [0.3, 0.7], [0., 0.]] {
                assert_eq!(gains(layout, None, lr), gains(layout, Some(LISTENER), lr));
            }
            for &(_, i) in layout.speakers() {
                let centered = gains(layout, None, [1., 1.]);
                assert!((centered[i] - 1. / (layout.speakers().len() as f32).sqrt()).abs() < 1e-6);
            }
        }
    }
    #[test]
    fn eight_outputs_have_independent_directions_and_a_low_frequency_bus() {
        for &(angle, slot) in Layout::Surround71.speakers() {
            let (x, y) = angle.to_radians().sin_cos();
            let mut p = Player::decode_for_output(SONG, 48000, Layout::Surround71).unwrap();
            p.set_position(0, Some([x, y, 0.]));
            p.play();
            let mut buf = vec![0.; 4096 * 8];
            p.render(&mut buf);
            let mut peaks = [0f32; 8];
            for frame in buf.as_chunks::<8>().0 {
                for (i, &v) in frame.iter().enumerate() {
                    peaks[i] = peaks[i].max(v.abs());
                }
            }
            assert!(peaks[slot] > 0.1 && peaks[3] > 0.001, "{peaks:?}");
            for (i, v) in peaks.into_iter().enumerate() {
                if i != slot && i != 3 {
                    assert!(v < 0.00001, "{i} {v}");
                }
            }
        }
    }
    #[test]
    fn simultaneous_tracks_move_independently_during_playback() {
        let mut project = Player::decode(SONG, 48000).unwrap().project().clone();
        let mut right = project.tracks[0].clone();
        right.position = Some([1., 0., 0.]);
        project.tracks[0].position = Some([-1., 0., 0.]);
        project.tracks.push(right);
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("pair.amm");
        project.save(&file).unwrap();
        let mut p =
            Player::decode_for_output(&std::fs::read(file).unwrap(), 48000, Layout::Surround71)
                .unwrap();
        p.play();
        let mut buf = [0.; 8192];
        p.render(&mut buf);
        assert!(
            buf.as_chunks::<8>()
                .0
                .iter()
                .any(|f| f[6].abs() > 0.05 && f[7].abs() > 0.05)
        );
        p.set_position(1, Some([0., 1., 0.]));
        p.render(&mut buf);
        assert!(
            buf[4096..]
                .as_chunks::<8>()
                .0
                .iter()
                .any(|f| f[6].abs() > 0.05 && f[2].abs() > 0.05 && f[7].abs() < 0.00001)
        );
    }
    #[test]
    fn position_commands_drive_playback_and_manual_overrides_do_not_change_the_score() {
        use crate::project::{Action, Control, Family, Note, PlayMode, Project};
        let mut project = Project::empty();
        project.bpm = 120.;
        let patch = project.add("steady", 8000, vec![10000; 128], 60, Family::Keys);
        project.patches[patch].mode = PlayMode::Loop;
        project.patches[patch].points = [0, 0, 128, 128];
        project.track("moving", patch);
        project.tracks[0].position = Some([-1., 0., 0.]);
        project.tracks[0].notes.push(Note {
            pitch_curve: None,
            articulation: None,
            at: 0.,
            len: 6.,
            key: 60,
            strength: 1.,
            patch: None,
        });
        project.controls.push(Control {
            beat: 2.,
            action: Action::Position {
                tracks: vec![0],
                position: Position {
                    azimuth: 90.,
                    distance: 1.,
                    height: 0.,
                },
                easing: Easing::Linear,
            },
        });
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("motion.amm");
        project.save(&path).unwrap();
        let reloaded = Project::open(&path).unwrap();
        assert_eq!(reloaded.controls, project.controls);
        let mut player = Player::from_project(reloaded, 8000, Layout::Surround71).unwrap();
        player.play();
        let mut before = [0.; 8 * 128];
        player.render(&mut before);
        assert!(before.as_chunks::<8>().0.last().unwrap()[6] > 0.1);
        let mut to_middle = vec![0.; 8 * (4000 - 128)];
        player.render(&mut to_middle);
        let middle = to_middle.as_chunks::<8>().0.last().unwrap();
        assert!(middle[4] > 0.05 && middle[5] > 0.05);
        player.set_position_override(0, Some([0., 1., 0.]));
        let mut across = vec![0.; 8 * 8200];
        player.render(&mut across);
        let last = across.as_chunks::<8>().0.last().unwrap();
        assert!(last[2] > 0.1 && last[7].abs() < 1e-5);
        player.set_position_override(0, None);
        player.render(&mut before);
        let last = before.as_chunks::<8>().0.last().unwrap();
        assert!(last[7] > 0.1 && last[2].abs() < 1e-5);
        assert_eq!(
            player.project().tracks[0].position,
            project.tracks[0].position
        );
        assert_eq!(player.project().controls, project.controls);
        player.seek(1.);
        let [x, y, z] = player.channel_position_at(0, player.position()).unwrap();
        assert!(x.abs() < 1e-6 && (y + 1.).abs() < 1e-6 && z == 0.);
    }
    #[test]
    fn legacy_stereo_and_positioned_project_round_trip() {
        assert_eq!(&gains(Layout::Stereo, None, [0.2, 0.7])[..2], &[0.2, 0.7]);
        let mut p = Player::decode(SONG, 44100).unwrap();
        let point = Some([-0.5, -0.4, 0.3]);
        p.set_position(0, point);
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("stage.amm");
        p.project().save(&file).unwrap();
        let q = Player::decode(&std::fs::read(file).unwrap(), 44100).unwrap();
        assert_eq!(q.project().tracks[0].position, point);
        p.set_output_layout(Layout::Surround51);
        p.play();
        let mut pcm = [0.; 6000];
        p.render(&mut pcm);
        assert!((p.position() - 1000. / 44100. * 2.).abs() < 1e-8);
        assert!(pcm.as_chunks::<6>().0.iter().any(|s| s[4].abs() > 0.01));
    }
}
