//! 탐색 전용 상태. 음원과 장치 자원은 저장하지 않고, 복원 시 현재 프로젝트에 연결한다.
use super::{Mixer, Player, Transport};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    sync::{Arc, Mutex, OnceLock, Weak},
    time::{Duration, Instant},
};

type Key = [u8; 32];
const MIB: usize = 1024 * 1024;
const MAX_IMAGE: usize = 64 * MIB;
const VERSION: &[u8] = concat!("amigo.seek.v1.", env!("CARGO_PKG_VERSION")).as_bytes();

#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub bytes: usize,
    pub entries: usize,
    pub restored_frame: u64,
    pub disk_hit: bool,
}

struct Entry {
    data: Arc<[u8]>,
    used: u64,
    slot: usize,
}

#[derive(Default)]
struct Memory {
    entries: HashMap<Key, Entry>,
    used: usize,
    tick: u64,
}

struct Storage {
    memory: Mutex<Memory>,
    writes: AtomicUsize,
    limit: usize,
    directory: Option<PathBuf>,
}

#[derive(Clone)]
pub struct Cache(Arc<Storage>);

impl Cache {
    pub fn new(directory: Option<PathBuf>, limit: usize) -> Self {
        Self(Arc::new(Storage {
            memory: Default::default(),
            writes: AtomicUsize::new(0),
            limit,
            directory,
        }))
    }
    pub fn shared() -> Self {
        static INSTANCE: OnceLock<Cache> = OnceLock::new();
        INSTANCE
            .get_or_init(|| {
                let dir = if cfg!(target_os = "windows") {
                    std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
                } else {
                    std::env::var_os("XDG_CACHE_HOME")
                        .map(PathBuf::from)
                        .or_else(|| {
                            std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache"))
                        })
                };
                Self::new(
                    dir.filter(|d| d.is_absolute())
                        .map(|d| d.join("amigo/playback")),
                    256 * MIB,
                )
            })
            .clone()
    }

    fn remember(&self, key: Key, slot: usize, data: Arc<[u8]>) {
        if data.len() > self.0.limit {
            return;
        }
        let mut m = self.0.memory.lock().unwrap();
        if m.entries.contains_key(&key) {
            return;
        }
        while m.used + data.len() > self.0.limit {
            // 최근 탐색 지점을 보호하고 나머지는 긴 간격의 체크포인트부터 남긴다.
            let Some(id) = m
                .entries
                .iter()
                .min_by_key(|(_, e)| (m.tick - e.used < 4, e.slot.trailing_zeros().min(5), e.used))
                .map(|(k, _)| *k)
            else {
                break;
            };
            m.used -= m.entries.remove(&id).unwrap().data.len();
        }
        m.used += data.len();
        m.tick += 1;
        let used = m.tick;
        m.entries.insert(key, Entry { data, used, slot });
    }

    fn path(&self, key: &Key) -> Option<PathBuf> {
        let name = key.iter().map(|b| format!("{b:02x}")).collect::<String>();
        Some(self.0.directory.as_ref()?.join(format!("{name}.zst")))
    }
    fn put(&self, key: Key, slot: usize, bytes: Vec<u8>) {
        let data: Arc<[u8]> = bytes.into();
        self.remember(key, slot, data.clone());
        if let Some(path) = self.path(&key)
            && write_disk(&path, &key, &data).is_ok()
        {
            let step = self.0.writes.fetch_add(data.len() + 32, Ordering::Relaxed);
            let limit = if cfg!(target_os = "android") {
                128 * MIB
            } else {
                1024 * MIB
            };
            if step == 0 || step / (4 * MIB) != step.wrapping_add(data.len() + 32) / (4 * MIB) {
                trim_disk(path.parent().unwrap(), limit);
            }
        }
    }
    fn get(&self, key: &Key) -> Option<(Arc<[u8]>, bool)> {
        {
            let mut m = self.0.memory.lock().unwrap();
            m.tick += 1;
            let tick = m.tick;
            if let Some(entry) = m.entries.get_mut(key) {
                entry.used = tick;
                return Some((entry.data.clone(), false));
            }
        }
        let mut f = std::fs::File::open(self.path(key)?).ok()?;
        let mut sum = [0u8; 32];
        f.read_exact(&mut sum).ok()?;
        let mut data = Vec::new();
        f.take(MAX_IMAGE as u64 + 1).read_to_end(&mut data).ok()?;
        if data.len() > MAX_IMAGE || checksum(key, &data) != sum {
            return None;
        }
        Some((data.into(), true))
    }
}
// 쓰기 4 MiB마다 점검한다. 전용 디렉터리 안의 자체 키 파일만 오래된 순으로 정리한다.
fn trim_disk(dir: &Path, limit: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files = Vec::new();
    let mut size = 0u64;
    for entry in entries.flatten() {
        let name = entry.file_name();
        if !name
            .to_str()
            .and_then(|s| s.strip_suffix(".zst"))
            .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_file() {
            size = size.saturating_add(meta.len());
            files.push((meta.modified().ok(), entry.path(), meta.len()));
        }
    }
    if size <= limit as u64 {
        return;
    }
    files.sort_unstable();
    for (_, path, len) in files {
        if std::fs::remove_file(path).is_ok() {
            size = size.saturating_sub(len);
        }
        if size <= limit as u64 * 9 / 10 {
            break;
        }
    }
}
fn checksum(key: &Key, bytes: &[u8]) -> Key {
    Sha256::new()
        .chain_update(key)
        .chain_update(bytes)
        .finalize()
        .into()
}
fn write_disk(path: &Path, key: &Key, bytes: &[u8]) -> std::io::Result<()> {
    let parent = path.parent().unwrap();
    std::fs::create_dir_all(parent)?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    temp.write_all(&checksum(key, bytes))?;
    temp.write_all(bytes)?;
    temp.persist(path)?;
    Ok(())
}

// 메모리에 이미 있는 불변 PCM은 재생할 때마다 전부 다시 읽지 않는다.
fn pcm_digest(pcm: &Arc<crate::pcm::Pcm>) -> Key {
    if let crate::pcm::Pcm::Mapped(m) = pcm.as_ref() {
        return m.digest;
    }
    type Map = HashMap<usize, (Weak<crate::pcm::Pcm>, Key)>;
    static MAP: OnceLock<Mutex<Map>> = OnceLock::new();
    let map = MAP.get_or_init(Default::default);
    let id = Arc::as_ptr(pcm) as usize;
    if let Some((weak, k)) = map.lock().unwrap().get(&id)
        && weak.strong_count() > 0
    {
        return *k;
    }
    let hash = Sha256::digest(bytemuck::cast_slice(pcm.as_slice())).into();
    let mut m = map.lock().unwrap();
    if m.len() > 4096 {
        m.retain(|_, (p, _)| p.strong_count() > 0);
    }
    m.insert(id, (Arc::downgrade(pcm), hash));
    hash
}

#[derive(Clone)]
pub(super) struct Session {
    cache: Cache,
    pub(super) period: u64,
    keys: Arc<Vec<Key>>,
    restored: u64,
    disk: bool,
    limit: Option<usize>,
    active: Option<Arc<AtomicBool>>,
    backend: Option<String>,
}

impl Session {
    fn new(player: &Player, cache: Cache) -> Option<Self> {
        Self::for_path(player, cache, false)
    }
    fn for_path(player: &Player, cache: Cache, export: bool) -> Option<Self> {
        let p = &player.project;
        if (!export && (!player.notes.needs_replay(player.end) || player.mixer.pre_master))
            || (export
                && p.control_events()
                    .any(|(_, a)| matches!(a, crate::project::Action::Jump { .. })))
            || player.mixer.render_mode != crate::mixer::RenderMode::Auto
            || (0..p.tracks.len()).any(|i| player.position_override(i).is_some())
        {
            return None;
        }
        let period = if cfg!(target_os = "android") { 20 } else { 10 };
        let count = (player.duration / period as f64).floor() as usize;
        if count == 0 || count > 100_000 {
            return None;
        }
        let mut hash = Sha256::new();
        hash.update(VERSION);
        let backend = player.convolution_backend().map(str::to_owned);
        if let Some(id) = &backend {
            hash.update(b"convolution");
            hash.update(id.as_bytes());
        }
        if export {
            // 내보내기는 탐색과 블록 크기, 스템의 마스터 처리 여부가 다르다.
            hash.update(b"export-v1");
            hash.update(EXPORT_FRAMES.to_le_bytes());
            hash.update([player.mixer.pre_master as u8]);
            hash.update(player.end.to_bits().to_le_bytes());
        }
        if let Some(n) = player.mixer.reduced_pool() {
            hash.update(b"workers");
            hash.update(n.to_le_bytes());
        }
        let limit = player.voice_stats().limit;
        if let Some(n) = limit {
            hash.update(b"voices");
            hash.update(n.to_le_bytes());
        }
        let info = &p.song_info;
        hash.update(
            rmp_serde::to_vec_named(&(
                player.rate,
                player.layout,
                player.volume_percent,
                player.monitored,
                period,
                p.bpm,
                p.tracker_end,
                p.mute_all_channels,
                &p.patches,
                &p.controls,
                &info.initial_controls,
                &info.console,
                &info.master_effects,
            ))
            .ok()?,
        );
        for s in &p.samples {
            hash.update(s.rate.to_le_bytes());
            hash.update(s.channels.to_le_bytes());
            hash.update(pcm_digest(&s.pcm));
        }
        // 노트는 시간순으로 누적 해시한다. 뒤쪽 편집은 그보다 앞선 캐시 키를 바꾸지 않는다.
        let mut events = Vec::new();
        for (index, t) in p.tracks.iter().enumerate() {
            hash.update(
                rmp_serde::to_vec_named(&(
                    index,
                    t.patch,
                    t.mute,
                    t.solo,
                    t.volume,
                    t.use_channel_patch,
                    t.position,
                    t.ensemble,
                    t.effects,
                ))
                .ok()?,
            );
            events.extend(t.notes.iter().map(|n| (index, n)));
        }
        events.sort_by(|a, b| a.1.at.total_cmp(&b.1.at));
        let mut events = events.into_iter().peekable();
        let mut keys = vec![];
        for slot in 1..=count {
            // 자연스러운 렌더 블록 끝까지 여유를 둬 경계 바로 뒤의 수정도 반영한다.
            let seconds = (slot * period) as f64 + 65536. / player.rate as f64;
            while events
                .peek()
                .is_some_and(|e| player.clock.seconds(e.1.at) <= seconds)
            {
                hash.update(rmp_serde::to_vec_named(&events.next()?).ok()?);
            }
            keys.push(
                hash.clone()
                    .chain_update((slot as u64).to_le_bytes())
                    .finalize()
                    .into(),
            );
        }
        Some(Self {
            cache,
            keys: Arc::new(keys),
            period: period as u64 * player.rate as u64,
            restored: 0,
            disk: false,
            limit,
            active: None,
            backend,
        })
    }

    pub(super) fn save(&self, p: &Player, frame: u64) {
        if self.backend.as_deref() != p.convolution_backend() {
            return;
        }
        let slot = (frame / self.period) as usize;
        let Some(key) = self.keys.get(slot - 1) else {
            return;
        };
        let state = (frame, p.elapsed, &p.transport, &p.mixer, p.mixer.history());
        if let Ok(bytes) = rmp_serde::to_vec_named(&state)
            && bytes.len() <= MAX_IMAGE
            && let Ok(data) = zstd::bulk::compress(&bytes, 1)
        {
            self.cache.put(*key, slot, data);
        }
    }

    pub(super) fn restore(
        &mut self,
        p: &mut Player,
        target: u64,
        cancelled: &impl Fn() -> bool,
    ) -> u64 {
        self.restored = 0;
        if self.backend.as_deref() != p.convolution_backend() {
            return 0;
        }
        self.disk = false;
        let last = self.keys.len().min((target / self.period) as usize);
        for slot in (1..=last).rev() {
            if cancelled() {
                break;
            }
            let key = self.keys[slot - 1];
            let Some((bytes, disk)) = self.cache.get(&key) else {
                continue;
            };
            let Ok(raw) = zstd::bulk::decompress(&bytes, MAX_IMAGE) else {
                continue;
            };
            type Image = (u64, f64, Transport, Mixer, Option<crate::fx::History>);
            let Ok((frame, elapsed, mut tr, mixer, history)) = rmp_serde::from_slice::<Image>(&raw)
            else {
                continue;
            };
            if frame > target
                || frame / self.period != slot as u64
                || !tr.playing
                || tr.performance.reconnect(&p.project).is_none()
            {
                continue;
            }
            if p.mixer.restore(mixer, &p.project, history).is_none() {
                continue;
            }
            tr.set_playback_end(p.end);
            p.transport = tr;
            p.elapsed = elapsed;
            self.restored = frame;
            self.disk = disk;
            if disk {
                self.cache.remember(key, slot, bytes);
            }
            return frame;
        }
        0
    }
}

/// 악보의 목표 위치가 블록 중간에 있을 때도 기존 렌더와 같은 블록 끝에서만 저장한다.
pub const EXPORT_FRAMES: usize = 4096;

impl Player {
    /// 새 오프라인 플레이어에서 사용한다. 출력하지 않는 앞부분도 필터와 리미터를 통과한다.
    pub fn render_export(
        &mut self,
        cache: Option<Cache>,
        start: u64,
        end: u64,
        stop_at_end: bool,
        mut emit: impl FnMut(u64, &[f32]) -> anyhow::Result<()>,
    ) -> anyhow::Result<u64> {
        anyhow::ensure!(
            start < end && self.elapsed == 0. && !self.ended,
            "내보내기 위치 오류"
        );
        let channels = self.layout.channels();
        let mut session = cache.and_then(|c| Session::for_path(self, c, true));
        self.play();
        let restored = session
            .as_mut()
            .map_or(0, |s| s.restore(self, start, &|| false));
        if restored > 0 {
            self.rx.try_iter().for_each(drop);
        }
        let mut position = restored;
        let mut block = vec![0.; EXPORT_FRAMES * channels];
        while position < end {
            let frames = (end - position).min(EXPORT_FRAMES as u64) as usize;
            let samples = &mut block[..frames * channels];
            self.render_for_playlist(samples);
            let next = position + frames as u64;
            if let Some(s) = &session
                && frames == EXPORT_FRAMES
                && self.transport.playing
                && position / s.period != next / s.period
            {
                s.save(self, next);
            }
            let skip = start.saturating_sub(position).min(frames as u64) as usize;
            emit(next, &samples[skip * channels..])?;
            position = next;
            if stop_at_end && !self.playing() {
                break;
            }
        }
        Ok(restored)
    }
    /// 백그라운드 재생이 없는 오프라인 작업용. 실제로 탐색한 구간만 저장한다.
    pub fn enable_seek_cache(&mut self, cache: Cache) {
        self.cache_config = Some((cache, false));
        self.checkpoints = None;
        self.prepare_cache();
    }
    /// 로딩/탐색 작업 스레드에서 준비한다. 오디오 콜백은 재생 신호만 보낸다.
    pub fn enable_playback_cache(&mut self, cache: Cache) {
        self.cache_config = Some((cache, true));
        self.checkpoints = None;
        self.prepare_cache();
    }
    pub(super) fn prepare_cache(&mut self) {
        let Some((cache, warm)) = &self.cache_config else {
            return;
        };
        if self
            .checkpoints
            .as_ref()
            .is_some_and(|s| s.limit == self.voice_stats().limit)
        {
            return;
        }
        self.checkpoints = Session::new(self, cache.clone()).map(|mut session| {
            if *warm
                && session.backend.is_none()
                && std::thread::available_parallelism().is_ok_and(|n| n.get() >= 2)
            {
                session.start_worker(self);
            }
            session
        });
    }
    pub(super) fn warm_cache(&self, playing: bool) {
        if let Some(flag) = self.checkpoints.as_ref().and_then(|s| s.active.as_ref()) {
            flag.store(playing, Ordering::Relaxed);
        }
    }
    pub fn seek_cache_stats(&self) -> Stats {
        let Some(s) = &self.checkpoints else {
            return Stats::default();
        };
        let m = s.cache.0.memory.lock().unwrap();
        Stats {
            bytes: m.used,
            entries: m.entries.len(),
            restored_frame: s.restored,
            disk_hit: s.disk,
        }
    }
}

// 실제 오디오 블록은 장치마다 길이가 다르고 연주면의 생음도 섞인다.
// 별도 플레이어에서 탐색과 같은 블록으로 계산해야 다음 탐색의 PCM이 동일하다.
impl Session {
    fn start_worker(&mut self, player: &Player) {
        let mut session = self.clone();
        let active = Arc::new(AtomicBool::new(false));
        let signal = Arc::downgrade(&active);
        self.active = Some(active);
        let project = player.project.clone();
        let pool = player.mixer.reduced_pool();
        let end = player.end;
        let (rate, layout, volume, monitored) = (
            player.rate,
            player.layout,
            player.volume_percent,
            player.monitored,
        );
        let _ = std::thread::Builder::new()
            .name("amigo-checkpoints".into())
            .spawn(move || {
                let slice = std::cell::Cell::new(Instant::now());
                let cancelled = || {
                    if slice.get().elapsed() >= Duration::from_millis(8) {
                        std::thread::sleep(Duration::from_millis(12));
                        slice.set(Instant::now());
                    }
                    loop {
                        match signal.upgrade().map(|v| v.load(Ordering::Relaxed)) {
                            None => return true,
                            Some(true) => return false,
                            Some(false) => std::thread::sleep(Duration::from_millis(80)),
                        }
                    }
                };
                if cancelled() {
                    return;
                }
                // 마지막 구간까지 이미 준비됐다면 보이스 풀을 새로 띄우지 않는다.
                if let Some(key) = session.keys.last()
                    && (session
                        .cache
                        .0
                        .memory
                        .lock()
                        .unwrap()
                        .entries
                        .contains_key(key)
                        || session.cache.path(key).is_some_and(|path| path.is_file()))
                {
                    return;
                }
                let Ok(mut worker) = Player::from_sequence(project, end, rate, layout) else {
                    return;
                };
                if worker.mixer.reduced_pool() != pool {
                    return;
                }
                worker.volume(volume);
                if let Some(n) = session.limit {
                    worker.set_voice_policy(crate::mixer::VoicePolicy::Fixed(n));
                }
                if monitored {
                    worker.monitor(crate::fx::Meters::new(1));
                }
                worker.replay_to(worker.end, &cancelled, Some(&mut session));
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        project::{Family, Note, PlayMode, Project},
        spatial::Layout,
    };

    fn song() -> Project {
        let mut p = Project::empty();
        p.bpm = 120.;
        p.tracker_end = Some(100.);
        let wave = (0..128)
            .map(|i| ((i as f32 * std::f32::consts::TAU / 128.).sin() * 12000.) as i16)
            .collect();
        let id = p.add("loop", 8000, wave, 60, Family::Keys);
        let patch = &mut p.patches[id];
        patch.tracker = Some(Default::default());
        patch.mode = PlayMode::Loop;
        patch.points = [0, 0, 128, 128];
        p.track("track", id);
        p.tracks[0].notes.push(Note {
            pitch_curve: None,
            articulation: Some(Default::default()),
            at: 0.,
            len: 90.,
            key: 60,
            strength: 0.8,
            patch: Some(id),
        });
        let fx = &mut p.song_info.master_effects;
        fx.delay = true;
        fx.wet = 0.3;
        fx.compressor = true;
        p.song_info.console.impulse = Some(id);
        p
    }
    fn player(p: Project) -> Player {
        Player::from_project(p, 8000, Layout::Stereo).unwrap()
    }
    fn pcm(p: &mut Player) -> Vec<u8> {
        p.seek(54.);
        p.play();
        let mut samples = vec![0.; 16000];
        for chunk in samples.chunks_mut(256) {
            p.render(chunk);
        }
        p.pause();
        assert!(samples.iter().any(|v| v.abs() > 0.01));
        bytemuck::cast_slice(&samples).to_vec()
    }
    #[test]
    fn export_restores_only_complete_blocks_and_separates_stems() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = || Cache::new(Some(tmp.path().to_owned()), 16 * MIB);
        let run = |mut p: Player, cache: Option<Cache>, start: u64, end: u64| {
            let mut out = Vec::new();
            let at = p
                .render_export(cache, start, end, false, |_, pcm| {
                    out.extend_from_slice(pcm);
                    Ok(())
                })
                .unwrap();
            (at, out)
        };
        let a = 8000 * 22 + 397;
        let b = a + 13047;
        let base = run(player(song()), None, a, b);
        assert_eq!(base.1.len(), 2 * (b - a) as usize);
        assert_eq!(run(player(song()), Some(cache()), a, b), base);
        let (restored, pcm) = run(player(song()), Some(cache()), a, b);
        assert!(restored > 0 && restored <= a && restored % 4096 == 0);
        assert_eq!(pcm, base.1);
        let stem = || Player::from_stem(song(), 0, 8000).unwrap();
        let first = run(stem(), Some(cache()), a, b);
        assert_eq!(first.0, 0);
        let second = run(stem(), Some(cache()), a, b);
        assert_eq!(second.0, restored);
        assert_eq!(second.1, first.1);
        let mut changed = player(song());
        changed.volume(77);
        assert_eq!(run(changed, Some(cache()), a, b).0, 0);
    }

    #[test]
    fn memory_disk_and_damaged_latest_restore_exact_pcm() {
        let dir = tempfile::tempdir().unwrap();
        let cache = || Cache::new(Some(dir.path().into()), 4 * MIB);
        let mut p = player(song());
        let reference = pcm(&mut p);
        let mut p = player(song());
        p.enable_seek_cache(cache());
        assert!(reference == pcm(&mut p));
        assert_eq!(p.seek_cache_stats().entries, 2);
        assert!(reference == pcm(&mut p));
        let second = p.seek_cache_stats().restored_frame;
        assert!(second >= 160000 && !p.seek_cache_stats().disk_hit);
        let mut disk = player(song());
        disk.enable_seek_cache(cache());
        assert!(reference == pcm(&mut disk));
        assert!(disk.seek_cache_stats().disk_hit);
        let s = disk.checkpoints.as_ref().unwrap();
        std::fs::write(s.cache.path(&s.keys[1]).unwrap(), b"broken").unwrap();
        let mut fallback = player(song());
        fallback.enable_seek_cache(cache());
        assert!(reference == pcm(&mut fallback));
        assert!((80000..160000).contains(&fallback.seek_cache_stats().restored_frame));
    }
    #[test]
    fn editing_reuses_only_safe_prefix() {
        let cache = Cache::new(None, 4 * MIB);
        let mut p = player(song());
        p.enable_seek_cache(cache.clone());
        p.seek(54.);
        let mut edit = song();
        edit.title = "metadata".into();
        let mut note = edit.tracks[0].notes[0].clone();
        note.at = 38.;
        note.len = 20.;
        note.key = 72;
        edit.tracks[0].notes.push(note);
        let mut q = player(edit.clone());
        q.enable_seek_cache(cache.clone());
        assert!(pcm(&mut q) == pcm(&mut player(edit.clone())));
        assert!((80000..160000).contains(&q.seek_cache_stats().restored_frame));
        edit.tracks[0].notes[0].key = 61;
        let mut q = player(edit);
        q.enable_seek_cache(cache);
        q.seek(54.);
        assert_eq!(q.seek_cache_stats().restored_frame, 0);
        q.volume(80);
        q.seek(54.);
        assert_eq!(q.seek_cache_stats().restored_frame, 0);
        q.seek(54.);
        assert!(q.seek_cache_stats().restored_frame > 0);
        assert!(!q.seek_interruptible(54., || true));
        assert!(!q.playing());
    }
    #[test]
    fn memory_cap_and_disk_sweep_are_scoped() {
        let dir = tempfile::tempdir().unwrap();
        let other = dir.path().join("unrelated.zst");
        std::fs::write(&other, b"keep").unwrap();
        let cache = Cache::new(Some(dir.path().into()), 20);
        for i in 1..=12u8 {
            cache.put([i; 32], i as usize, vec![i; 10]);
        }
        assert_eq!(cache.0.memory.lock().unwrap().used, 20);
        trim_disk(dir.path(), 100);
        assert_eq!(std::fs::read(other).unwrap(), b"keep");
        assert!(std::fs::read_dir(dir.path()).unwrap().count() <= 3);
    }
    #[test]
    fn editor_reconnects_current_meters_and_invalidates_audio_changes() {
        let cache = Cache::new(None, 4 * MIB);
        let mut original = player(song());
        original.monitor(crate::fx::Meters::new(2));
        original.enable_seek_cache(cache.clone());
        original.seek(54.);
        let mut p = player(song());
        let meters = crate::fx::Meters::new(2);
        p.monitor(meters.clone());
        p.enable_seek_cache(cache.clone());
        p.seek(54.);
        assert!(p.seek_cache_stats().restored_frame >= 160000);
        let mut mixer = Mixer::with_output(8000, Layout::Stereo);
        p.attach_to_mixer(&mut mixer);
        p.render_editor(&mut mixer, 512, |_, _| {});
        assert!(meters.read(0)[0] > 0.);
        let mut changed = song();
        changed.samples[0] = crate::project::Sample::from_i16(8000, vec![200; 128]);
        let mut other = player(changed);
        other.monitor(crate::fx::Meters::new(2));
        other.enable_seek_cache(cache.clone());
        other.seek(54.);
        assert_eq!(other.seek_cache_stats().restored_frame, 0);
        other.set_output_layout(Layout::Mono);
        other.seek(54.);
        assert_eq!(other.seek_cache_stats().restored_frame, 0);
        let mut direct = song();
        direct.tracker_end = None;
        let mut direct = player(direct);
        direct.enable_playback_cache(cache);
        direct.seek(54.);
        assert!(direct.checkpoints.is_none());
    }
    #[test]
    fn background_waits_for_playback_then_warms_without_live_input() {
        let mut p = player(song());
        let mut session = Session::new(&p, Cache::new(None, 4 * MIB)).unwrap();
        session.start_worker(&p);
        p.checkpoints = Some(session);
        assert_eq!(p.seek_cache_stats().entries, 0);
        p.play();
        p.render(&mut [0.; 256]);
        let start = Instant::now();
        while p.seek_cache_stats().entries < 2 && start.elapsed() < Duration::from_secs(8) {
            std::thread::sleep(Duration::from_millis(10));
        }
        p.pause();
        assert!(pcm(&mut p) == pcm(&mut player(song())));
        assert!(p.seek_cache_stats().restored_frame >= 160000);
    }
}
