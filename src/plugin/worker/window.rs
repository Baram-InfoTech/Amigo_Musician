//! 한 워커에서 인스턴스 하나를 실행한다. 창과 타이머는 메인 스레드만 조작한다.
use super::*;
use clack_host::extensions::*;
use clap_sys::{ext::timer_support::*, host::clap_host};
use std::{cell::RefCell, ffi::CStr, sync::atomic::AtomicU8, time::Instant};

macro_rules! host_api {
    ($name:ident,$id:ident,$value:expr) => {
        #[derive(Clone, Copy)]
        pub(super) struct $name;
        // SAFETY: 호스트가 제공하는 정적 테이블이며, 각 ID와 일치하는 clap-sys 구조체를 쓴다.
        unsafe impl Extension for $name {
            const IDENTIFIERS: &[&CStr] = &[$id];
            type ExtensionSide = HostExtensionSide;
            unsafe fn from_raw(_: RawExtension<HostExtensionSide>) -> Self {
                Self
            }
        }
        unsafe impl ExtensionImplementation<Host> for $name {
            const IMPLEMENTATION: RawExtensionImplementation =
                RawExtensionImplementation::new(&$value);
        }
    };
}
host_api!(
    Windows,
    CLAP_EXT_GUI,
    clap_host_gui {
        resize_hints_changed: Some(hints),
        request_resize: Some(resize),
        request_show: Some(show),
        request_hide: Some(hide),
        closed: Some(closed),
    }
);
const SHOW: u8 = 1;
const HIDE: u8 = 2;
const DESTROY: u8 = 3;
static REQUEST: AtomicU8 = AtomicU8::new(0);
unsafe extern "C" fn hints(_: *const clap_host) {}
unsafe extern "C" fn resize(_: *const clap_host, _: u32, _: u32) -> bool {
    false
}
unsafe extern "C" fn show(_: *const clap_host) -> bool {
    REQUEST.store(SHOW, Release);
    true
}
unsafe extern "C" fn hide(_: *const clap_host) -> bool {
    REQUEST.store(HIDE, Release);
    true
}
unsafe extern "C" fn closed(_: *const clap_host, destroyed: bool) {
    REQUEST.store(if destroyed { DESTROY } else { HIDE }, Release);
}
host_api!(
    Timers,
    CLAP_EXT_TIMER_SUPPORT,
    clap_host_timer_support {
        register_timer: Some(register),
        unregister_timer: Some(unregister)
    }
);
struct Timer {
    id: u32,
    step: Duration,
    due: Instant,
}
thread_local! {
    static TIMERS:RefCell<Vec<Timer>>=const{RefCell::new(Vec::new())};
}
unsafe extern "C" fn register(_: *const clap_host, period: u32, out: *mut u32) -> bool {
    if out.is_null() {
        return false;
    }
    TIMERS.with_borrow_mut(|timers| {
        let Some(id) = (0..256).find(|i| !timers.iter().any(|t| t.id == *i)) else {
            return false;
        };
        let step = Duration::from_millis(period.max(1) as u64);
        timers.push(Timer {
            id,
            step,
            due: Instant::now() + step,
        });
        // SAFETY: CLAP의 등록 호출이 전달한 출력 ID 포인터다.
        unsafe {
            out.write(id);
        }
        true
    })
}
unsafe extern "C" fn unregister(_: *const clap_host, id: u32) -> bool {
    TIMERS.with_borrow_mut(|v| {
        let n = v.len();
        v.retain(|t| t.id != id);
        v.len() != n
    })
}
fn timers(p: &clap_plugin) -> Option<()> {
    let tick =
        unsafe { extension!(p, CLAP_EXT_TIMER_SUPPORT, clap_plugin_timer_support) }?.on_timer?;
    let now = Instant::now();
    // 콜백이 타이머를 해제할 수 있어 RefCell 대여를 먼저 끝낸다.
    while let Some(id) = TIMERS.with_borrow_mut(|v| {
        let t = v.iter_mut().find(|t| t.due <= now)?;
        t.due = now + t.step;
        Some(t.id)
    }) {
        unsafe {
            tick(p, id);
        }
    }
    Some(())
}
pub(super) fn update(p: &clap_plugin, open: &mut bool, floating: bool) {
    if TIMERS.with_borrow(|t| !t.is_empty()) {
        timers(p);
    }
    if !floating {
        return;
    }
    let request = REQUEST.swap(0, AcqRel);
    if request == DESTROY && *open {
        // 창이 이미 사라진 경우 hide를 부르지 않고 해제만 확인한다.
        if let Some(destroy) = gui(p).and_then(|g| g.destroy) {
            unsafe {
                destroy(p);
            }
        }
        *open = false;
    } else if TOGGLE.swap(false, AcqRel) || request == SHOW && !*open || request == HIDE && *open {
        editor(p, open);
    }
}
