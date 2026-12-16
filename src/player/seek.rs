//! 위치 복원 중에는 렌더러와 화면이 잠금을 기다리지 않게 재생기만 작업 스레드로 옮긴다.
use super::{App, Playback, session::Transport};
use crate::busy::Task;
use amm_runtime::spatial::Layout;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

pub(super) struct Seeking {
    pub target: Transport,
    pub seconds: (f64, f64),
    clock: Option<Arc<amm_runtime::SongTime>>,
    requested: Arc<AtomicU64>,
    pub(super) task: Task<(Playback, f64)>,
}

impl Seeking {
    pub fn move_to(&mut self, position: f64) {
        self.target.position = position;
        self.seconds.0 = self
            .clock
            .as_ref()
            .map_or(position, |clock| clock.seconds(position));
        self.requested.store(position.to_bits(), Ordering::Relaxed);
    }
}

impl App {
    pub(super) fn seek(&mut self, position: f64) {
        if !position.is_finite() {
            return;
        }
        let position = position.clamp(0., self.overview.end);
        self.finished = false;
        if let Some(pending) = &mut self.seeking {
            // 드래그마다 작업을 쌓지 않고 최신 목적지 하나만 남긴다.
            pending.move_to(position);
            return;
        }
        let Some(player) = self.song.lock().unwrap().take() else {
            return;
        };
        let playing = self.output.as_ref().map_or(player.playing(), |out| {
            out.renderer
                .shared
                .queue
                .lock()
                .unwrap()
                .playing(player.playing())
        });
        self.reset_buffer(true);
        self.prepare_seek(player, Transport { position, playing }, None);
    }

    pub(super) fn prepare_seek(
        &mut self,
        mut player: Playback,
        target: Transport,
        output: Option<(u32, Layout)>,
    ) {
        let position = target.position;
        let seconds = (player.score_seconds(position), player.seconds().1);
        let end = self.overview.end;
        let clock = match &player {
            Playback::Sequence(p) => Some(p.score_clock()),
            Playback::Tracker(_) => None,
        };
        let requested = Arc::new(AtomicU64::new(position.to_bits()));
        let latest = requested.clone();
        let job = Task::interruptible("player-seek", move |cancelled| {
            player.pause();
            if let Some((rate, layout)) = output {
                let changed = player.output_layout() != layout || player.output_rate() != rate;
                player.configure_output(rate, layout)?;
                if changed && let Playback::Sequence(engine) = &mut player {
                    // 출력 채널 수나 샘플레이트가 바뀌면 믹서와 장치 버퍼도 다시 만든다.
                    crate::audio_gpu::configure(engine, crate::audio_gpu::Mode::Ahead);
                }
            }
            let mut current = position;
            loop {
                let changed = || latest.load(Ordering::Relaxed) != current.to_bits();
                let complete = match &mut player {
                    Playback::Sequence(p) => p.seek_interruptible(current, || {
                        cancelled.load(Ordering::Relaxed) || changed()
                    }),
                    Playback::Tracker(_) => {
                        player.seek(current);
                        true
                    }
                };
                if cancelled.load(Ordering::Relaxed) {
                    anyhow::bail!("재생 위치 이동 취소");
                }
                // 변경을 관찰한 뒤 같은 위치로 돌아온 경우에도 중단된 결과를 게시하지 않는다.
                if complete && !changed() {
                    break;
                }
                current = f64::from_bits(latest.load(Ordering::Relaxed));
            }
            if target.playing && current < end {
                player.play();
            }
            Ok((player, current))
        });
        match job {
            Ok(task) => {
                self.seeking = Some(Seeking {
                    task,
                    target,
                    seconds,
                    clock,
                    requested,
                })
            }
            Err(error) => self.file_error = error.to_string(),
        }
    }

    pub(super) fn poll_seek(&mut self) {
        let Some(result) = self.seeking.as_ref().and_then(|job| job.task.poll()) else {
            return;
        };
        let job = self.seeking.take().unwrap();
        let (mut player, started) = match result {
            Ok(player) => player,
            Err(error) => {
                self.file_error = format!("재생 위치 이동 실패 · {error}");
                return;
            }
        };
        if started != job.target.position {
            self.prepare_seek(player, job.target, None);
            return;
        }
        let play = job.target.playing && self.output.is_some() && started < self.overview.end;
        player.volume(self.volume);
        if play && !player.playing() {
            player.play();
        } else if !play {
            player.pause();
        }
        let mut song = self.song.lock().unwrap();
        *song = Some(player);
        self.reset_buffer(!play);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        path::Path,
        time::{Duration, Instant},
    };

    #[test]
    fn dragging_keeps_the_latest_target_and_clearing_discards_pending_audio() -> anyhow::Result<()>
    {
        let mut app = App::new(
            #[cfg(target_os = "linux")]
            None,
        );
        let path = Path::new("examples/first-light.amm");
        let (p, overview) = Playback::open_list_entry(path, 48000, Layout::Stereo, false)?;
        app.install(p, overview, path, false);
        let end = app.overview.end;
        assert!(end > 0.);
        app.seek(end * 0.9);
        app.toggle();
        assert!(app.seeking.as_ref().unwrap().target.playing);
        app.seek(end * 0.3);
        app.seek(end * 0.1);
        app.toggle();
        assert!(app.song.try_lock().unwrap().is_none());
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.seeking.is_some() {
            app.poll_seek();
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(1));
        }
        {
            let song = app.song.lock().unwrap();
            let p = song.as_ref().unwrap();
            assert!((p.position() - end * 0.1).abs() < 0.001);
            assert!(!p.playing());
        }
        app.seek(end * 0.7);
        app.clear_playback();
        app.poll_seek();
        assert!(app.seeking.is_none() && app.song.lock().unwrap().is_none());
        assert!(app.buffering.is_none());
        Ok(())
    }
}
