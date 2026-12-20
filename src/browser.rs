//! 일반 웹 링크에만 클릭한 창의 활성화 정보를 전달한다.
//! 메일·백그라운드 열기와 클립보드 명령은 egui가 그대로 처리한다.
use eframe::egui::{self, OutputCommand};
use std::time::{Duration, Instant};
use winit::window::WindowLevel;

#[cfg(target_os = "linux")]
#[path = "browser_linux.rs"]
pub mod linux;

#[derive(Default)]
pub struct Browser {
    pause: Option<Pause>,
}

enum Pause {
    Waiting(Instant),
    Away,
}

impl Browser {
    // 사용자가 다른 창에 머무는 동안에는 '항상 위'를 복원하지 않는다.
    // 브라우저가 포커스를 받지 못했을 때만 제한 시간으로 복구한다.
    fn restore(&mut self, pinned: bool, focused: bool, now: Instant) -> bool {
        if !pinned {
            self.pause = None;
            return false;
        }
        match self.pause {
            None => return false,
            Some(_) if !focused => {
                self.pause = Some(Pause::Away);
                return false;
            }
            Some(Pause::Waiting(until)) if now < until => return false,
            _ => self.pause = None,
        }
        true
    }

    pub fn update(&mut self, ctx: &egui::Context, frame: &eframe::Frame, pinned: bool) {
        let Some(window) = frame.winit_window() else {
            return;
        };
        if self.pause.is_some() && self.restore(pinned, window.has_focus(), Instant::now()) {
            window.set_window_level(WindowLevel::AlwaysOnTop);
        }
        // 잠금 안에서 운영체제를 호출하면 창 이벤트가 재진입할 수 있다.
        for link in ctx.output_mut(take_links) {
            if pinned {
                window.set_window_level(WindowLevel::Normal);
                let limit = Duration::from_secs(3);
                self.pause = Some(Pause::Waiting(Instant::now() + limit));
                ctx.request_repaint_after(limit);
            }
            if !launch(window, &link.url) {
                ctx.open_url(link);
            }
        }
    }
}

fn take_links(output: &mut egui::PlatformOutput) -> Vec<egui::OpenUrl> {
    let mut links = Vec::new();
    output.commands.retain(|cmd| {
        if let OutputCommand::OpenUrl(link) = cmd
            && !link.new_tab
            && (link.url.starts_with("https://") || link.url.starts_with("http://"))
            && !link.url.contains('\0')
        {
            links.push(link.clone());
            return false;
        }
        true
    });
    links
}

#[cfg(target_os = "linux")]
use linux::launch;

#[cfg(target_os = "windows")]
fn launch(window: &winit::window::Window, url: &str) -> bool {
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(handle) = window.window_handle() else {
        return false;
    };
    let RawWindowHandle::Win32(hwnd) = handle.as_raw() else {
        return false;
    };
    let wide: Vec<u16> = url.encode_utf16().chain([0]).collect();
    // 클릭한 창을 소유자로 지정한다. 다른 프로세스의 창을 임의로 찾지 않는다.
    let result = unsafe {
        ShellExecuteW(
            hwnd.hwnd.get() as _,
            windows_sys::w!("open"),
            wide.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    result as isize > 32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_foreground_urls_are_handled_once() {
        let mut out = egui::PlatformOutput::default();
        out.commands.push(OutputCommand::CopyText("copy".into()));
        for (url, new_tab) in [
            ("https://example.org", false),
            ("http://example.org", true),
            ("mailto:test@example.org", false),
            ("file:///test", false),
        ] {
            out.commands.push(OutputCommand::OpenUrl(egui::OpenUrl {
                url: url.into(),
                new_tab,
            }));
        }
        let links = take_links(&mut out);
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].url, "https://example.org");
        assert!(take_links(&mut out).is_empty());
        assert_eq!(out.commands.len(), 4);
        assert!(matches!(out.commands[0], OutputCommand::CopyText(_)));
    }

    #[test]
    fn pin_recovers_on_return_or_timeout_unless_disabled() {
        let now = Instant::now();
        let later = now + Duration::from_secs(3);
        let mut state = Browser {
            pause: Some(Pause::Waiting(later)),
        };
        assert!(!state.restore(true, true, now));
        assert!(!state.restore(true, false, now));
        assert!(!state.restore(true, false, later));
        assert!(state.restore(true, true, later));
        assert!(!state.restore(true, true, later));
        state.pause = Some(Pause::Waiting(later));
        assert!(state.restore(true, true, later));
        state.pause = Some(Pause::Away);
        assert!(!state.restore(false, true, now));
        assert!(!state.restore(true, true, later));
    }
}
