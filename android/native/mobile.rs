//! Android's audio worker owns this handle. Both players use the same decoder and lane model.
#![allow(dead_code)]
#[path = "../../src/player/analyzer.rs"]
mod analyzer;
#[path = "../../src/player/openmpt.rs"]
mod openmpt;
#[path = "../../src/player/overview.rs"]
mod overview;
#[path = "../../src/player/playback.rs"]
mod playback;
#[cfg(not(target_os = "android"))]
mod reconnect {
    pub use amm_runtime::project::Project;
    pub fn open(path: &std::path::Path) -> anyhow::Result<Project> {
        Project::open(path)
    }
}
use amm_runtime::spatial::Layout;
use overview::{Lane, Overview};
use playback::Playback;
use std::{
    ffi::{CStr, c_char},
    path::Path,
    ptr, slice,
};

struct Mobile {
    player: Playback,
    view: Overview,
    metadata: Vec<u8>,
    frame: Vec<f32>,
    signal: analyzer::Signal,
    spectrum: analyzer::SpectrumDisplay,
}
#[cfg(unix)]
#[unsafe(no_mangle)]
unsafe extern "C" fn mobile_score_summary(fd: i32) -> *mut c_char {
    use std::os::fd::BorrowedFd;
    // Java가 호출 중 보유하는 파일 설명자를 빌려 PCM 디코딩 없이 악보만 읽는다.
    let summary = (|| {
        let owned = unsafe { BorrowedFd::borrow_raw(fd) }
            .try_clone_to_owned()
            .ok()?;
        let info = amm_runtime::linked::score_summary(std::fs::File::from(owned), 48000).ok()?;
        std::ffi::CString::new(serde_json::to_vec(&info).ok()?).ok()
    })();
    summary.map_or(ptr::null_mut(), std::ffi::CString::into_raw)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn mobile_free_text(text: *mut c_char) {
    drop(unsafe { std::ffi::CString::from_raw(text) });
}
#[unsafe(no_mangle)]
unsafe extern "C" fn mobile_open(
    data: *const u8,
    len: usize,
    name: *const c_char,
    context: *mut std::ffi::c_void,
    bank_fd: unsafe extern "C" fn(
        *mut std::ffi::c_void,
        *const u8,
        usize,
        *const u8,
        usize,
        bool,
    ) -> i32,
    meter: *mut std::ffi::c_void,
    report: extern "C" fn(*mut std::ffi::c_void, u8),
    newer_format: &mut bool,
) -> *mut Mobile {
    let bytes = unsafe { slice::from_raw_parts(data, len) };
    let name = unsafe { CStr::from_ptr(name) }.to_string_lossy();
    let path = Path::new(name.as_ref());
    let decode = || -> anyhow::Result<_> {
        #[cfg(unix)]
        if bytes.starts_with(b"PK")
            && zip::ZipArchive::new(std::io::Cursor::new(bytes))
                .is_ok_and(|z| z.index_for_name("performance.json").is_some())
        {
            use std::os::fd::FromRawFd;
            let project = amm_runtime::linked::read_with_banks(
                std::io::Cursor::new(bytes),
                |hint, names, retry| {
                    let names = names.join("\n");
                    let fd = unsafe {
                        bank_fd(
                            context,
                            hint.as_ptr(),
                            hint.len(),
                            names.as_ptr(),
                            names.len(),
                            retry,
                        )
                    };
                    anyhow::ensure!(fd >= 0, "악기 연결 취소");
                    let file = unsafe { std::fs::File::from_raw_fd(fd) };
                    amm_runtime::linked::bank_candidate(amm_runtime::bank::Bank::read(file))
                },
            )?;
            let p = amm_runtime::Player::from_project(project, 48000, Layout::Stereo)?;
            return Ok(Playback::sequence(p, path, false));
        }
        Playback::decode(bytes, path, 48000, Layout::Stereo)
    };
    match amm_runtime::progress::observe(move |n| report(meter, n), decode) {
        Ok((mut player, mut view)) => {
            if let Playback::Sequence(p) = &mut player {
                p.set_voice_policy(amm_runtime::mixer::VoicePolicy::Auto);
            }
            Box::into_raw(Box::new(Mobile {
                metadata: serde_json::to_vec(&serde_json::json!({
                    "song_info": std::mem::take(&mut view.info),
                    "lyric_lines": view.lyrics.lines().collect::<Vec<_>>(),
                }))
                .expect("validated song metadata"),
                player,
                view,
                frame: Vec::new(),
                signal: Default::default(),
                spectrum: Default::default(),
            }))
        }
        Err(error) => {
            *newer_format = error.is::<amm_runtime::archive::NewerFormat>();
            ptr::null_mut()
        }
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn mobile_free(song: *mut Mobile) {
    drop(unsafe { Box::from_raw(song) })
}
#[unsafe(no_mangle)]
extern "C" fn mobile_title(s: &Mobile, size: &mut usize) -> *const u8 {
    *size = s.view.title.len();
    s.view.title.as_ptr()
}
#[unsafe(no_mangle)]
extern "C" fn mobile_metadata(s: &Mobile, size: &mut usize) -> *const u8 {
    *size = s.metadata.len();
    s.metadata.as_ptr()
}
#[unsafe(no_mangle)]
extern "C" fn mobile_length(s: &Mobile) -> f64 {
    s.view.end
}

// Android 미디어 카드의 초 단위를 엔진의 탐색 단위로 환산한다.
// 트래커는 초를 직접 사용하고 AMM과 MIDI는 템포가 바뀌는 악보에서 박을 찾는다.
#[unsafe(no_mangle)]
extern "C" fn mobile_position_for_seconds(s: &Mobile, seconds: f64) -> f64 {
    let end = s.view.end;
    if seconds <= 0. || !seconds.is_finite() {
        return 0.;
    }
    if matches!(s.player, Playback::Tracker(_)) {
        return seconds.min(end);
    }
    if seconds >= s.player.score_seconds(end) {
        return end;
    }
    let (mut low, mut high) = (0., end);
    for _ in 0..48 {
        let mid = (low + high) * 0.5;
        if s.player.score_seconds(mid) < seconds {
            low = mid;
        } else {
            high = mid;
        }
    }
    high
}

#[unsafe(no_mangle)]
extern "C" fn mobile_seek(
    s: &mut Mobile,
    at: f64,
    meter: *mut std::ffi::c_void,
    report: extern "C" fn(*mut std::ffi::c_void, u8),
) {
    amm_runtime::progress::observe(move |n| report(meter, n), || s.player.seek(at));
    s.signal = Default::default();
    s.spectrum = Default::default()
}
#[unsafe(no_mangle)]
unsafe extern "C" fn mobile_prepare_cache(s: &mut Mobile, directory: *const c_char) {
    use amm_runtime::checkpoint::Cache;
    static CACHE: std::sync::OnceLock<Cache> = std::sync::OnceLock::new();
    if let Playback::Sequence(p) = &mut s.player {
        let cache = CACHE.get_or_init(|| {
            let path = unsafe { CStr::from_ptr(directory) }.to_string_lossy();
            Cache::new(Some(Path::new(path.as_ref()).join("playback")), 64 << 20)
        });
        p.enable_playback_cache(cache.clone());
    }
}
#[unsafe(no_mangle)]
extern "C" fn mobile_pause(s: &mut Mobile) -> bool {
    let was_playing = s.player.playing();
    s.player.pause();
    was_playing
}
#[unsafe(no_mangle)]
extern "C" fn mobile_play(s: &mut Mobile) {
    s.player.play()
}
#[unsafe(no_mangle)]
extern "C" fn mobile_volume(s: &mut Mobile, percent: u8) {
    s.player.volume(percent);
}
#[unsafe(no_mangle)]
extern "C" fn mobile_output(s: &mut Mobile, channels: u16, rate: u32) {
    if let Some(layout) = Layout::from_channels(channels) {
        let _ = s.player.configure_output(rate, layout);
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn mobile_render(
    s: &mut Mobile,
    buf: *mut f32,
    capacity: usize,
    repeat: bool,
) -> usize {
    if !s.player.playing() {
        return 0;
    }
    let count = capacity.min(512 * s.player.output_layout().channels());
    let block = unsafe { slice::from_raw_parts_mut(buf, count) };
    s.player.render(block, repeat);
    for frame in block.chunks_exact(s.player.output_layout().channels()) {
        s.signal
            .push(frame.iter().sum::<f32>() / frame.len() as f32);
    }
    count
}
// Four scalars, 256 waveform samples, 36 spectrum levels, 36 peak caps, then each lane's RGB, count and normalized (start, end) pairs.
// Both endpoints are normalized around the playhead at x=0.5.
#[unsafe(no_mangle)]
extern "C" fn mobile_frame(s: &mut Mobile, len: &mut usize) -> *const f32 {
    let center = s.player.timeline_position(&mut s.view);
    let span = s.view.span.max(1.);
    let (elapsed, total) = s.player.seconds();
    s.frame.clear();
    s.frame.extend([
        s.player.position() as f32,
        elapsed as f32,
        total as f32,
        s.view.lanes.len() as f32,
    ]);
    let pcm = s.signal.ordered();
    s.frame.extend(analyzer::waveform(&pcm));
    s.spectrum.update(&pcm, s.player.output_rate());
    s.frame.extend(s.spectrum.levels);
    s.frame.extend(s.spectrum.peaks);
    for lane in &s.view.lanes {
        let [r, g, b] = lane.color;
        let notes = lane.visible(center - span / 2., center + span / 2.);
        s.frame
            .extend([u32::from_be_bytes([0, r, g, b]) as f32, notes.len() as f32]);
        for &(a, b, _) in notes {
            s.frame.extend([
                ((a - center) / span + 0.5) as f32,
                ((b - center) / span + 0.5) as f32,
            ]);
        }
    }
    // 본문은 로드 때 한 번만 보낸다. Java의 색상 범위는 UTF-16 단위다.
    let lyric = s.view.lyrics.frame(
        s.player.score_seconds(s.player.position()),
        s.player.score_seconds(s.view.end),
    );
    let mut ranges = 0;
    if let Some(cue) = lyric {
        let mut start = 0;
        for line in cue.lines() {
            let end = start + line.sung.encode_utf16().count();
            if end > start {
                s.frame.extend([start as f32, end as f32]);
                ranges += 1;
            }
            start = end + line.remaining.encode_utf16().count() + 1;
        }
    }
    s.frame
        .extend([ranges as f32, lyric.map_or(-1., |f| f.index as f32)]);
    *len = s.frame.len();
    s.frame.as_ptr()
}

#[unsafe(no_mangle)]
extern "C" fn mobile_lane_name(s: &Mobile, index: usize, size: &mut usize) -> *const u8 {
    let name = s.view.lanes.get(index).map_or("", |l| l.name.as_str());
    *size = name.len();
    name.as_ptr()
}
