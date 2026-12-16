//! 배포할 파일 자체를 읽는다. 외부 뱅크를 설치하지 않은 프로젝트에서도 열려야 한다.
use amm_runtime::{Player, linked, spatial::Layout};
use std::path::Path;

#[test]
fn demo_bank_lyrics_and_late_events() -> anyhow::Result<()> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../engines/Samples");
    let song = linked::open_path(&folder.join("DiscoShark.amm"), |_, _| Ok(None))?;
    assert_eq!(song.tracks.len(), 9);
    assert_eq!(song.patches.len(), 9);
    assert_eq!(
        song.song_info.description,
        include_str!("../../engines/Samples/DiscoShark.txt")
    );
    let player = Player::from_project(song.clone(), 48000, Layout::Stereo)?;
    assert_eq!(player.end(), 176.);
    assert_eq!(
        player.lyrics_at(8.1).unwrap().text(),
        "Little fin, tap a star\n아기 상어, 별을 톡"
    );
    assert_eq!(
        player.lyrics_at(84.1).unwrap().text(),
        "Goodnight, little star!\n안녕, 작은 별!"
    );
    // 두 언어의 진도는 서로 독립적이고, 간주와 마지막 쉼에서는 빈 큐가 유지된다.
    assert!(player.lyrics_at(7.9).is_none());
    for t in [80.1, 83.9, 87.1] {
        assert!(player.lyrics_at(t).is_none_or(|cue| cue.text().is_empty()));
    }
    let captions = std::fs::read(folder.join("DiscoLyrics.bytes"))?;
    assert_eq!(&captions[6240..6248], b"\x89PNG\r\n\x1a\n");
    for start in (8..80).step_by(2).chain([84]) {
        let cue = player.lyrics_at(start as f64).unwrap();
        assert_eq!(cue.lines().len(), 2);
        for (i, line) in cue.lines().enumerate() {
            let text = format!("{}{}", line.sung, line.remaining);
            assert_eq!(text.is_ascii(), i == 0);
            assert!(line.enhanced);
            let offset = (start - 8 + i) * 80;
            let widths = &captions[offset..offset + 80];
            let mut prev = 0;
            for n in 1..=text.chars().count() {
                let x = u16::from_le_bytes([widths[2 * n], widths[2 * n + 1]]);
                assert!(prev < x && x <= 960);
                prev = x;
            }
            assert_eq!(prev, 960);
            let mut sung = 0;
            for tick in 0..=40 {
                let now = player
                    .lyrics_at(start as f64 + (tick as f64 * 0.05).min(1.999))
                    .unwrap()
                    .line(i)
                    .unwrap();
                assert!(sung <= now.sung.len() && text.starts_with(now.sung));
                sung = now.sung.len();
            }
            assert_eq!(sung, text.len());
        }
    }
    let half = player.lyrics_at(8.5).unwrap();
    assert_eq!(half.line(0).unwrap().sung, "Littl");
    assert_eq!(half.line(1).unwrap().sung, "아기 ");
    let visual = std::fs::read(folder.join("DiscoShark.bytes"))?;
    let blocks = &visual[44 * 48 * 128..];
    assert!(blocks.len().is_multiple_of(3));
    let mut actual = Vec::new();
    for event in blocks.as_chunks::<3>().0 {
        let step = usize::from(event[0] >> 3) * 256 + usize::from(event[1]);
        actual.push((event[0] & 7, step, event[2]));
    }
    let mut expected = Vec::new();
    for (i, track) in song.tracks.iter().enumerate() {
        for note in &track.notes {
            expected.push((
                [0, 1, 2, 2, 3, 4, 4, 4, 4][i],
                (note.at * 4.) as usize,
                (note.len * 4.) as u8,
            ));
        }
    }
    // 같은 화음에 속하는 음들은 한 줄의 블록 하나로 합친다.
    expected.sort_unstable();
    expected.dedup();
    actual.sort_unstable();
    actual.dedup();
    assert_eq!(actual, expected);
    Ok(())
}

#[test]
fn all_nine_stems_produce_sound() -> anyhow::Result<()> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../engines/Samples/DiscoShark.amm");
    let song = linked::open_path(&path, |_, _| Ok(None))?;
    for i in 0..song.tracks.len() {
        let mut solo = song.clone();
        solo.tracks[i].solo = true;
        for (index, track) in solo.tracks.iter_mut().enumerate() {
            if i != index {
                track.notes.clear();
            }
        }
        let mut player = Player::from_project(solo, 48000, Layout::Stereo)?;
        player.play();
        let mut peak = 0f32;
        let mut energy = 0f64;
        let mut buf = [0f32; 4800];
        // 도입과 어린 상어, 어른 상어의 문답까지 같은 24초 구간에서 비교한다.
        for _ in 0..480 {
            player.render(&mut buf);
            for &x in &buf {
                assert!(x.is_finite());
                peak = peak.max(x.abs());
                energy += f64::from(x).powi(2);
            }
        }
        let rms = (energy / (480 * buf.len()) as f64).sqrt();
        println!(
            "{} peak {:.2} dBFS, RMS {:.2} dBFS",
            song.tracks[i].name,
            20. * peak.log10(),
            20. * rms.log10()
        );
        assert!(peak < 1.0 && rms > 0.001);
    }
    Ok(())
}
