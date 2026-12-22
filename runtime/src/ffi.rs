//! C callers own each handle and serialize access to it.
use crate::Player;
use std::{ptr, slice};

#[unsafe(no_mangle)]
unsafe extern "C" fn amm_open(bytes: *const u8, len: usize, rate: u32) -> *mut Player {
    if bytes.is_null() || len > isize::MAX as usize {
        return ptr::null_mut();
    }
    Player::decode(unsafe { slice::from_raw_parts(bytes, len) }, rate)
        .map(|p| Box::into_raw(Box::new(p)))
        .unwrap_or(ptr::null_mut())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn amm_free(p: *mut Player) {
    if !p.is_null() {
        drop(unsafe { Box::from_raw(p) });
    }
}
macro_rules! command {
    ($name:ident, $method:ident $(, $arg:ident:$ty:ty)*) => {
        #[unsafe(no_mangle)]
        unsafe extern "C" fn $name(p:*mut Player $(,$arg:$ty)*) {
            if let Some(player)=unsafe {p.as_mut()} { player.$method($($arg),*); }
        }
    };
}
command!(amm_play, play);
command!(amm_pause, pause);
command!(amm_stop, stop);
command!(amm_seek,seek,beat:f64);
command!(amm_volume,volume,percent:u8);

#[unsafe(no_mangle)]
unsafe extern "C" fn amm_set_engine(p: *mut Player, voices: i32, threads: u32) {
    use crate::mixer::{RenderMode, VoicePolicy};
    if let Some(p) = unsafe { p.as_mut() } {
        p.set_voice_policy(match voices {
            0 => VoicePolicy::Unlimited,
            n if n > 0 => VoicePolicy::Fixed(n as usize),
            _ => VoicePolicy::Auto,
        });
        p.set_render_mode(if threads == 0 {
            RenderMode::Auto
        } else {
            RenderMode::Threads(threads as usize)
        });
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn amm_position(p: *const Player) -> f64 {
    unsafe { p.as_ref() }.map_or(0., Player::position)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn amm_end(p: *const Player) -> f64 {
    unsafe { p.as_ref() }.map_or(0., Player::end)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn amm_playing(p: *const Player) -> i32 {
    unsafe { p.as_ref() }.is_some_and(Player::playing) as i32
}

#[repr(C)]
#[derive(Default)]
struct AmmUtf8 {
    data: *const u8,
    size: usize,
}

impl From<&str> for AmmUtf8 {
    fn from(s: &str) -> Self {
        Self {
            data: s.as_ptr(),
            size: s.len(),
        }
    }
}

#[repr(C)]
#[derive(Default)]
struct AmmSongInfo {
    title: AmmUtf8,
    composer: AmmUtf8,
    description: AmmUtf8,
    lyrics: AmmUtf8,
    cover_png: AmmUtf8,
    initial_controls_json: AmmUtf8,
}

#[repr(C)]
#[derive(Default)]
struct AmmLyricCue {
    text: AmmUtf8,
    start_seconds: f64,
    end_seconds: f64,
    line_count: usize,
}

#[repr(C)]
#[derive(Default)]
struct AmmLyricLine {
    sung: AmmUtf8,
    remaining: AmmUtf8,
    enhanced: i32,
}

// C 호출자가 초기화하지 않은 출력 버퍼도 받을 수 있다. 실패 시 이전 곡의 포인터를 지운다.
fn write_query<T: Default>(out: *mut T, value: Option<T>) -> i32 {
    if out.is_null() {
        return 0;
    }
    let found = value.is_some();
    unsafe {
        out.write(value.unwrap_or_default());
    }
    i32::from(found)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn amm_song_info(p: *const Player, out: *mut AmmSongInfo) -> i32 {
    write_query(
        out,
        unsafe { p.as_ref() }.map(|p| {
            let info = &p.project().song_info;
            let commands = p.initial_controls_json.get_or_init(|| {
                serde_json::to_string(&info.initial_controls).expect("validated commands")
            });
            AmmSongInfo {
                title: p.title().into(),
                composer: info.composer.as_str().into(),
                description: info.description.as_str().into(),
                lyrics: info.lyrics.as_str().into(),
                cover_png: info.cover_png.as_str().into(),
                initial_controls_json: commands.as_str().into(),
            }
        }),
    )
}

#[unsafe(no_mangle)]
unsafe extern "C" fn amm_song_seconds(p: *const Player) -> f64 {
    unsafe { p.as_ref() }.map_or(0., |p| p.score_seconds(p.position()))
}

#[unsafe(no_mangle)]
unsafe extern "C" fn amm_lyrics_at(p: *const Player, seconds: f64, out: *mut AmmLyricCue) -> i32 {
    write_query(
        out,
        unsafe { p.as_ref() }
            .and_then(|p| p.lyrics_at(seconds))
            .map(|cue| AmmLyricCue {
                text: cue.text().into(),
                start_seconds: cue.start_seconds(),
                end_seconds: cue.end_seconds,
                line_count: cue.lines().len(),
            }),
    )
}

#[unsafe(no_mangle)]
unsafe extern "C" fn amm_lyric_line_at(
    p: *const Player,
    seconds: f64,
    row: usize,
    out: *mut AmmLyricLine,
) -> i32 {
    write_query(
        out,
        unsafe { p.as_ref() }
            .and_then(|p| p.lyrics_at(seconds))
            .and_then(|cue| cue.line(row))
            .map(|line| AmmLyricLine {
                sung: line.sung.into(),
                remaining: line.remaining.into(),
                enhanced: i32::from(line.enhanced),
            }),
    )
}
#[unsafe(no_mangle)]
unsafe extern "C" fn amm_render(p: *mut Player, dst: *mut f32, frames: usize) {
    if dst.is_null() || frames > isize::MAX as usize / 8 {
        return;
    }
    let out = unsafe { slice::from_raw_parts_mut(dst, frames * 2) };
    if let Some(player) = unsafe { p.as_mut() } {
        player.render(out)
    } else {
        out.fill(0.)
    }
}

use crate::{bank::Bank, linked::Library, spatial::Layout};
use std::{
    ffi::{CString, c_char},
    io::Cursor,
};

pub struct InstrumentLibrary {
    library: Library,
    names: Vec<(CString, CString)>,
}
#[unsafe(no_mangle)]
pub extern "C" fn amm_library_new() -> *mut InstrumentLibrary {
    Box::into_raw(Box::new(InstrumentLibrary {
        library: Library::default(),
        names: vec![],
    }))
}
#[unsafe(no_mangle)]
unsafe extern "C" fn amm_library_free(lib: *mut InstrumentLibrary) {
    if !lib.is_null() {
        drop(unsafe { Box::from_raw(lib) })
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn amm_library_add(
    lib: *mut InstrumentLibrary,
    bytes: *const u8,
    len: usize,
) -> i32 {
    let Some(lib) = (unsafe { lib.as_mut() }) else {
        return 0;
    };
    if bytes.is_null() || len > isize::MAX as usize {
        return 0;
    }
    let data = unsafe { slice::from_raw_parts(bytes, len) };
    if Bank::read(Cursor::new(data))
        .and_then(|b| lib.library.add(b))
        .is_err()
    {
        return 0;
    }
    for (hash, name) in lib.library.instruments().skip(lib.names.len()) {
        lib.names.push((
            CString::new(hash).unwrap(),
            CString::new(name.replace('\0', "�")).unwrap(),
        ));
    }
    1
}
#[unsafe(no_mangle)]
unsafe extern "C" fn amm_library_count(lib: *const InstrumentLibrary) -> usize {
    unsafe { lib.as_ref() }.map_or(0, |lib| lib.names.len())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn amm_library_name(
    lib: *const InstrumentLibrary,
    index: usize,
) -> *const c_char {
    unsafe { lib.as_ref() }
        .and_then(|l| l.names.get(index))
        .map_or(ptr::null(), |v| v.1.as_ptr())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn amm_library_hash(
    lib: *const InstrumentLibrary,
    index: usize,
) -> *const c_char {
    unsafe { lib.as_ref() }
        .and_then(|l| l.names.get(index))
        .map_or(ptr::null(), |v| v.0.as_ptr())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn amm_library_assign(
    lib: *mut InstrumentLibrary,
    channel: usize,
    index: i32,
) -> i32 {
    let Some(lib) = (unsafe { lib.as_mut() }) else {
        return 0;
    };
    let hash = if index == -1 {
        None
    } else {
        let Some((hash, _)) = lib.names.get(index as usize) else {
            return 0;
        };
        hash.to_str().ok()
    };
    i32::from(lib.library.assign(channel, hash).is_ok())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn amm_library_open(
    lib: *const InstrumentLibrary,
    bytes: *const u8,
    len: usize,
    rate: u32,
) -> *mut Player {
    let Some(lib) = (unsafe { lib.as_ref() }) else {
        return ptr::null_mut();
    };
    if bytes.is_null() || len > isize::MAX as usize {
        return ptr::null_mut();
    }
    let data = unsafe { slice::from_raw_parts(bytes, len) };
    let p = if data.starts_with(b"MThd") {
        Player::decode(data, rate)
    } else {
        lib.library
            .read(Cursor::new(data))
            .and_then(|p| Player::from_project(p, rate, Layout::Stereo))
    };
    p.map(|p| Box::into_raw(Box::new(p)))
        .unwrap_or(ptr::null_mut())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn song_info_and_lyrics_follow_the_score_clock_without_moving_playback() {
        use crate::project::{Action, Control, Project};
        let mut project = Project::studio();
        project.title = "제목\0Coda".into();
        project.song_info.composer = "작곡가".into();
        project.song_info.lyrics = "[00:00]<00:00>노<00:01>래\n[00:02]\n[00:03]다음".into();
        project.song_info.initial_controls = vec![Action::Tempo(120.)];
        project.controls.push(Control {
            beat: 2.,
            action: Action::Tempo(60.),
        });
        let mut player =
            Player::from_project(project, 48000, crate::spatial::Layout::Stereo).unwrap();
        let mut info = AmmSongInfo::default();
        let mut line = AmmLyricLine::default();
        let mut cue = AmmLyricCue::default();
        unsafe {
            let copy = |s: &AmmUtf8| slice::from_raw_parts(s.data, s.size).to_vec();
            assert_eq!(amm_song_info(&player, &mut info), 1);
            assert_eq!(copy(&info.title), "제목\0Coda".as_bytes());
            assert_eq!(copy(&info.composer), "작곡가".as_bytes());
            assert_eq!(copy(&info.initial_controls_json), br#"[{"Tempo":120.0}]"#);
            amm_seek(&mut player, 4.);
            assert_eq!(amm_song_seconds(&player), 3.);
            assert_eq!(amm_lyrics_at(&player, 2.5, &mut cue), 1);
            assert_eq!(
                (cue.start_seconds, cue.end_seconds, cue.line_count),
                (2., 3., 0)
            );
            assert_eq!(amm_lyric_line_at(&player, 1., 0, &mut line), 1);
            assert_eq!(copy(&line.sung), "노래".as_bytes());
            assert_eq!(line.enhanced, 1);
            assert_eq!(amm_position(&player), 4.);
            amm_seek(&mut player, 0.);
            assert_eq!(
                amm_lyric_line_at(&player, amm_song_seconds(&player), 0, &mut line),
                1
            );
            assert_eq!(copy(&line.sung), "노".as_bytes());
            assert_eq!(amm_lyric_line_at(&player, 1., 8, &mut line), 0);
            assert!(line.sung.data.is_null());
            assert_eq!(amm_lyrics_at(&player, f64::NAN, &mut cue), 0);
            assert_eq!(amm_song_info(ptr::null(), &mut info), 0);
            assert_eq!(amm_song_info(&player, ptr::null_mut()), 0);
        }
    }

    #[test]
    fn rendered_backward_jump_replays_the_karaoke_prefix() {
        use crate::project::{Action, Control, Project};
        let mut project = Project::studio();
        project.bpm = 120.;
        project.song_info.lyrics = "[00:00]<00:00>가<00:00.50>나\n[00:00.75]후렴".into();
        project.controls.push(Control {
            beat: 2.,
            action: Action::Jump {
                target: 0.,
                times: 1,
            },
        });
        let mut player =
            Player::from_project(project, 8000, crate::spatial::Layout::Stereo).unwrap();
        player.play();
        player.render(&mut vec![0.; 6400 * 2]);
        let frame = |p: &Player| p.lyrics_at(unsafe { amm_song_seconds(p) }).unwrap().index;
        assert_eq!(frame(&player), 1);
        player.render(&mut vec![0.; 3200 * 2]);
        assert!(player.elapsed_seconds() > 1.);
        assert_eq!(frame(&player), 0);
        let cue = player
            .lyrics_at(unsafe { amm_song_seconds(&player) })
            .unwrap();
        assert_eq!(cue.line(0).unwrap().sung, "가");
        player.pause();
        let paused = player.position();
        player.render(&mut [0.; 480]);
        assert_eq!(player.position(), paused);
    }

    #[test]
    fn published_bank_and_performance_match_the_embedded_recording() {
        let bank = include_bytes!("../../examples/linked/first-light.ami");
        let song = include_bytes!("../../examples/linked/first-light.amm");
        let original = include_bytes!("../../examples/first-light.amm");
        unsafe {
            let library = amm_library_new();
            assert!(amm_library_open(library, song.as_ptr(), song.len(), 48000).is_null());
            assert_eq!(amm_library_add(library, bank.as_ptr(), bank.len()), 1);
            assert_eq!(amm_library_count(library), 1);
            let name = std::ffi::CStr::from_ptr(amm_library_name(library, 0));
            assert_eq!(name.to_bytes(), b"Bell keys");
            let hash = std::ffi::CStr::from_ptr(amm_library_hash(library, 0));
            assert_eq!(
                hash.to_bytes(),
                b"d85baafee8be833df6e406b9203c9190b34e1fdb535c867c13674cb593bdae71"
            );
            assert_eq!(amm_library_assign(library, 0, 1), 0);
            assert_eq!(amm_library_assign(library, 0, 0), 1);
            let linked = amm_library_open(library, song.as_ptr(), song.len(), 48000);
            assert!(!linked.is_null());
            amm_library_free(library);
            let standalone = amm_open(original.as_ptr(), original.len(), 48000);
            assert!(!standalone.is_null());
            amm_play(linked);
            amm_play(standalone);
            let mut a = [0.; 8192];
            let mut b = [0.; 8192];
            while amm_playing(standalone) != 0 {
                amm_render(linked, a.as_mut_ptr(), 4096);
                amm_render(standalone, b.as_mut_ptr(), 4096);
                assert_eq!(a, b);
            }
            assert_eq!(amm_playing(linked), 0);
            amm_free(linked);
            amm_free(standalone);
        }
    }
}

// 게임 스레드와 렌더 호출은 기존 핸들 잠금 규칙을 따른다. 문자열은 곡 수명 동안 빌린다.
mod stage_api {
    use super::*;
    use crate::stage::Request;
    macro_rules! query {
        ($name:ident, $p:ident,$expr:expr) => {
            #[unsafe(no_mangle)]
            unsafe extern "C" fn $name(handle: *const Player) -> i32 {
                unsafe { handle.as_ref() }.map_or(-1, |$p| $expr)
            }
        };
    }
    #[unsafe(no_mangle)]
    unsafe extern "C" fn amm_poll_event(
        p: *mut Player,
        kind: *mut i32,
        index: *mut i32,
        beat: *mut f64,
    ) -> i32 {
        if kind.is_null() || index.is_null() || beat.is_null() {
            return 0;
        }
        let Some((k, i, b)) = unsafe { p.as_mut() }.and_then(Player::poll_event) else {
            return 0;
        };
        unsafe {
            kind.write(k);
            index.write(i);
            beat.write(b);
        }
        1
    }
    query!(amm_channel_count, p, p.project.tracks.len() as i32);
    query!(amm_scene_count, p, p.project.song_info.scenes.len() as i32);
    query!(
        amm_scene_current,
        p,
        p.current_scene().map_or(-1, |i| i as i32)
    );
    macro_rules! name {
        ($name:ident, $p:ident,$index:ident,$expr:expr) => {
            #[unsafe(no_mangle)]
            unsafe extern "C" fn $name(
                handle: *const Player,
                $index: i32,
                out: *mut AmmUtf8,
            ) -> i32 {
                write_query(
                    out,
                    unsafe { handle.as_ref() }
                        .and_then(|$p| $expr)
                        .map(|s: &String| AmmUtf8::from(s.as_str())),
                )
            }
        };
    }
    name!(
        amm_scene_name,
        p,
        i,
        p.project.song_info.scenes.get(i as usize).map(|s| &s.name)
    );
    name!(
        amm_channel_name,
        p,
        i,
        p.project.tracks.get(i as usize).map(|s| &s.name)
    );
    #[unsafe(no_mangle)]
    unsafe extern "C" fn amm_launch(p: *mut Player, scene: i32, track: i32, grid: f64) -> i32 {
        if scene < -1 || track < -1 {
            return 0;
        }
        unsafe { p.as_mut() }.is_some_and(|p| {
            p.stage_request(Request::Launch {
                scene: scene.try_into().ok(),
                track: track.try_into().ok(),
                grid,
                stinger: false,
            })
        }) as i32
    }
    #[unsafe(no_mangle)]
    unsafe extern "C" fn amm_stinger(p: *mut Player, scene: i32, grid: f64) -> i32 {
        unsafe { p.as_mut() }.is_some_and(|p| {
            p.stage_request(Request::Launch {
                scene: Some(scene as usize),
                track: None,
                grid,
                stinger: true,
            })
        }) as i32
    }
    #[unsafe(no_mangle)]
    unsafe extern "C" fn amm_channel_xyz(
        p: *mut Player,
        track: i32,
        x: f32,
        y: f32,
        z: f32,
    ) -> i32 {
        let Some(p) = (unsafe { p.as_mut() }) else {
            return 0;
        };
        if track as usize >= p.project.tracks.len()
            || ![x, y, z].iter().all(|v| (-1.0..=1.).contains(v))
        {
            return 0;
        }
        p.set_stage_position(track as usize, [x, y, z]);
        1
    }
    #[unsafe(no_mangle)]
    unsafe extern "C" fn amm_channel_control(
        p: *mut Player,
        track: i32,
        kind: i32,
        value: f32,
        beats: f64,
        easing: i32,
    ) -> i32 {
        let Some(&easing) = crate::spatial::Easing::ALL.get(easing as usize) else {
            return 0;
        };
        if track < -1 {
            return 0;
        }
        unsafe { p.as_mut() }.is_some_and(|p| {
            p.stage_request(Request::Control {
                track: track.try_into().ok(),
                kind,
                value,
                beats,
                easing,
            })
        }) as i32
    }
}
