use super::{Stroke, device_id, key_name};
use std::cell::RefCell;
use std::collections::BTreeMap;
use windows_sys::Win32::UI::{
    Input::*,
    WindowsAndMessaging::{MSG, WM_INPUT, WM_INPUT_DEVICE_CHANGE},
};
use winit::platform::windows::EventLoopBuilderExtWindows;

#[derive(Default)]
struct Queue {
    devices: BTreeMap<usize, String>,
    pending: Vec<Stroke>,
    changed: bool,
}
thread_local! {static INPUT:RefCell<Queue>=RefCell::default();}

// winit이 등록한 포그라운드 WM_INPUT만 복사한다. 시스템 단축키와 일반 창 메시지는 그대로 전달한다.
pub(crate) fn install(builder: &mut winit::event_loop::EventLoopBuilder<eframe::UserEvent>) {
    builder.with_msg_hook(|ptr| {
        // SAFETY: winit이 콜백 동안만 유효한 MSG를 제공하며 RAWINPUT의 종류를 검사한 뒤 읽는다.
        let msg = unsafe { &*ptr.cast::<MSG>() };
        if msg.message == WM_INPUT_DEVICE_CHANGE {
            INPUT.with_borrow_mut(|q| q.changed = true);
        }
        if msg.message == WM_INPUT && msg.wParam == 0 {
            INPUT.with_borrow_mut(|q| {
                if q.devices.is_empty() {
                    return;
                }
                let mut raw = RAWINPUT::default();
                let mut size = size_of::<RAWINPUT>() as u32;
                let n = unsafe {
                    GetRawInputData(
                        msg.lParam as _,
                        RID_INPUT,
                        (&mut raw as *mut RAWINPUT).cast(),
                        &mut size,
                        size_of::<RAWINPUTHEADER>() as _,
                    )
                };
                if n == u32::MAX || raw.header.dwType != RIM_TYPEKEYBOARD {
                    return;
                }
                let Some(device) = q.devices.get(&(raw.header.hDevice as usize)) else {
                    q.changed = true;
                    return;
                };
                let k = unsafe { raw.data.keyboard };
                let scan = match k.VKey {
                    0x7C..=0x87 => k.VKey - 0x7C + 183, // F13~F24 매크로 키
                    _ => k.MakeCode,
                };
                let scan = if k.Flags & 2 != 0 {
                    match scan {
                        28 => 96,
                        53 => 98,
                        71 => 102,
                        72 => 103,
                        73 => 104,
                        75 => 105,
                        77 => 106,
                        79 => 107,
                        80 => 108,
                        81 => 109,
                        82 => 110,
                        83 => 111,
                        _ => return,
                    }
                } else {
                    scan
                };
                if k.Flags & 4 == 0
                    && let Some(key) = key_name(scan)
                {
                    q.pending.push((device.clone(), key, k.Flags & 1 == 0));
                }
            });
        }
        false
    });
}

#[derive(Default)]
pub(super) struct Reader;
impl Reader {
    pub fn scan(&mut self) -> Vec<String> {
        let mut count = 0;
        let size = size_of::<RAWINPUTDEVICELIST>() as u32;
        // SAFETY: 먼저 필요한 크기를 질의한다. 목록이 커져 재시도가 필요한 경우 병합 입력을 유지한다.
        if unsafe { GetRawInputDeviceList(std::ptr::null_mut(), &mut count, size) } == u32::MAX
            || count == 0
        {
            return vec![];
        }
        let mut list = vec![RAWINPUTDEVICELIST::default(); count as usize];
        let n = unsafe { GetRawInputDeviceList(list.as_mut_ptr(), &mut count, size) };
        if n == u32::MAX {
            return vec![];
        }
        INPUT.with_borrow_mut(|q| {
            q.devices.clear();
            q.changed = false;
            for item in list
                .iter()
                .take(n as usize)
                .filter(|d| d.dwType == RIM_TYPEKEYBOARD)
            {
                let mut path = [0u16; 1024];
                let mut len = path.len() as u32;
                let n = unsafe {
                    GetRawInputDeviceInfoW(
                        item.hDevice,
                        RIDI_DEVICENAME,
                        path.as_mut_ptr().cast(),
                        &mut len,
                    )
                };
                if n == u32::MAX || n == 0 {
                    continue;
                }
                let name = String::from_utf16_lossy(&path[..n as usize]);
                let label = name
                    .split('#')
                    .nth(1)
                    .unwrap_or("Keyboard")
                    .split('&')
                    .take(2)
                    .collect::<Vec<_>>()
                    .join(" ");
                q.devices
                    .insert(item.hDevice as usize, device_id(&label, &name));
            }
            q.devices.values().cloned().collect()
        })
    }
    pub fn changed(&self) -> bool {
        INPUT.with_borrow(|q| q.changed)
    }
    pub fn pause(&mut self) {
        INPUT.with_borrow_mut(|q| *q = Queue::default());
    }
    pub fn poll(&mut self, out: &mut Vec<Stroke>) -> Vec<String> {
        INPUT.with_borrow_mut(|q| {
            out.append(&mut q.pending);
            Vec::new()
        })
    }
}
