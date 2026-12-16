//! The stable libopenmpt C ABI. The library owns decoded samples and all returned strings.
use anyhow::{Context, Result, bail};
use libloading::Library;
use std::{
    ffi::{CStr, c_char, c_int, c_void},
    ptr::{self, NonNull},
    sync::OnceLock,
};

type Handle = *mut c_void;
type Log = unsafe extern "C" fn(*const c_char, *mut c_void);
type ErrorHandler = unsafe extern "C" fn(c_int, *mut c_void) -> c_int;

macro_rules! api {
    ($($name:ident($($arg:ty),*) -> $ret:ty),+ $(,)?) => {
        struct Api {
            $($name: unsafe extern "C" fn($($arg),*) -> $ret,)+
            _library: Library,
        }
        impl Api {
            fn load() -> Result<Self> {
                #[cfg(windows)]
                let path = std::env::current_exe()?.with_file_name("libopenmpt.dll");
                #[cfg(target_os = "macos")]
                let path = "libopenmpt.0.dylib";
                #[cfg(target_os="android")]
                let path="libopenmpt.so";
                #[cfg(not(any(windows, target_os = "macos", target_os="android")))]
                let path = "libopenmpt.so.0";
                // Signatures below match libopenmpt.h. Keep the library alive for all handles.
                unsafe {
                    let lib = Library::new(path).context("libopenmpt 디코더를 불러올 수 없습니다")?;
                    Ok(Self {
                        $($name: *lib.get(concat!("openmpt_", stringify!($name), "\0").as_bytes())?,)+
                        _library: lib,
                    })
                }
            }
        }
    }
}
api! {
    module_create_from_memory2(*const c_void, usize, Option<Log>, Handle, Option<ErrorHandler>, Handle, *mut c_int, *mut *const c_char, *const c_void) -> Handle,
    module_destroy(Handle) -> (),
    free_string(*const c_char) -> (),
    get_supported_extensions() -> *const c_char,
    module_get_metadata(Handle, *const c_char) -> *const c_char,
    module_get_channel_name(Handle, i32) -> *const c_char,
    module_get_num_channels(Handle) -> i32,
    module_get_duration_seconds(Handle) -> f64,
    module_get_position_seconds(Handle) -> f64,
    module_set_position_seconds(Handle, f64) -> f64,
    module_get_current_order(Handle) -> i32,
    module_get_num_orders(Handle) -> i32,
    module_get_order_pattern(Handle,i32) -> i32,
    module_get_current_estimated_bpm(Handle) -> f64,
    module_get_current_speed(Handle) -> i32,
    module_get_current_tempo(Handle) -> i32,
    module_get_num_instruments(Handle) -> i32,
    module_get_instrument_name(Handle,i32) -> *const c_char,
    module_get_sample_name(Handle,i32) -> *const c_char,
    module_get_current_row(Handle) -> i32,
    module_get_current_pattern(Handle) -> i32,
    module_get_pattern_num_rows(Handle, i32) -> i32,
    module_get_pattern_row_channel_command(Handle, i32, i32, i32, c_int) -> u8,
    module_read_float_mono(Handle, i32, usize, *mut f32) -> usize,
    module_read_interleaved_float_stereo(Handle, i32, usize, *mut f32) -> usize,
    module_read_interleaved_float_quad(Handle, i32, usize, *mut f32) -> usize,
    module_select_subsong(Handle, i32) -> c_int,
}

impl Api {
    fn shared() -> Result<&'static Self> {
        static API: OnceLock<std::result::Result<Api, String>> = OnceLock::new();
        API.get_or_init(|| Self::load().map_err(|e| format!("{e:#}")))
            .as_ref()
            .map_err(|msg| anyhow::anyhow!("{msg}"))
    }
    // Only call with an owned string returned by this library, exactly once.
    unsafe fn take_string(&self, p: *const c_char) -> String {
        if p.is_null() {
            return String::new();
        }
        unsafe {
            let text = CStr::from_ptr(p).to_string_lossy().into_owned();
            (self.free_string)(p);
            text
        }
    }
}
pub(super) fn extensions() -> Vec<String> {
    Api::shared()
        .map(|api| unsafe {
            api.take_string((api.get_supported_extensions)())
                .split(';')
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

pub(super) struct Module {
    api: &'static Api,
    handle: NonNull<c_void>,
}
// A module can move between threads. All access after opening is serialized by the song mutex.
unsafe impl Send for Module {}
impl Drop for Module {
    fn drop(&mut self) {
        unsafe { (self.api.module_destroy)(self.handle.as_ptr()) }
    }
}
unsafe extern "C" fn quiet_log(_: *const c_char, _: Handle) {}

impl Module {
    pub fn open(bytes: &[u8]) -> Result<Self> {
        let api = Api::shared()?;
        let mut error = ptr::null();
        unsafe {
            let raw = (api.module_create_from_memory2)(
                bytes.as_ptr().cast(),
                bytes.len(),
                Some(quiet_log),
                ptr::null_mut(),
                None,
                ptr::null_mut(),
                ptr::null_mut(),
                &mut error,
                ptr::null(),
            );
            let detail = api.take_string(error);
            let Some(handle) = NonNull::new(raw) else {
                bail!("재생할 수 없는 모듈 파일입니다. {detail}");
            };
            // Include every subsong in a single seekable transport.
            (api.module_select_subsong)(raw, -1);
            Ok(Self { api, handle })
        }
    }
    pub fn metadata(&self, key: &CStr) -> String {
        unsafe {
            self.api.take_string((self.api.module_get_metadata)(
                self.handle.as_ptr(),
                key.as_ptr(),
            ))
        }
    }
    pub fn channel_name(&self, index: i32) -> String {
        unsafe {
            self.api.take_string((self.api.module_get_channel_name)(
                self.handle.as_ptr(),
                index,
            ))
        }
    }
    pub fn channels(&self) -> i32 {
        unsafe { (self.api.module_get_num_channels)(self.handle.as_ptr()) }
    }
    pub fn duration(&self) -> f64 {
        unsafe { (self.api.module_get_duration_seconds)(self.handle.as_ptr()) }
    }
    pub fn position(&self) -> f64 {
        unsafe { (self.api.module_get_position_seconds)(self.handle.as_ptr()) }
    }
    pub fn seek(&mut self, seconds: f64) {
        unsafe {
            (self.api.module_set_position_seconds)(self.handle.as_ptr(), seconds);
        }
    }
    pub fn cursor(&self) -> (i32, i32) {
        unsafe {
            (
                (self.api.module_get_current_pattern)(self.handle.as_ptr()),
                (self.api.module_get_current_row)(self.handle.as_ptr()),
            )
        }
    }
    pub fn order(&self) -> i32 {
        unsafe { (self.api.module_get_current_order)(self.handle.as_ptr()) }
    }
    pub fn orders(&self) -> i32 {
        unsafe { (self.api.module_get_num_orders)(self.handle.as_ptr()) }
    }
    pub fn pattern(&self, order: i32) -> i32 {
        unsafe { (self.api.module_get_order_pattern)(self.handle.as_ptr(), order) }
    }
    pub fn row_seconds(&self) -> f64 {
        unsafe {
            2.5 * f64::from((self.api.module_get_current_speed)(self.handle.as_ptr()).max(1))
                / f64::from((self.api.module_get_current_tempo)(self.handle.as_ptr()).max(1))
        }
    }
    pub fn rows_per_beat(&self) -> f64 {
        let bpm = unsafe { (self.api.module_get_current_estimated_bpm)(self.handle.as_ptr()) };
        if bpm > 0. {
            (60. / bpm / self.row_seconds()).clamp(1., 32.)
        } else {
            4.
        }
    }
    pub fn instrument(&self, pattern: i32, row: i32, channel: i32) -> Option<(usize, String)> {
        let h = self.handle.as_ptr();
        unsafe {
            let id = (self.api.module_get_pattern_row_channel_command)(h, pattern, row, channel, 1);
            if id == 0 {
                return None;
            }
            let name = if (self.api.module_get_num_instruments)(h) > 0 {
                self.api.module_get_instrument_name
            } else {
                self.api.module_get_sample_name
            };
            Some((
                usize::from(id),
                self.api.take_string(name(h, i32::from(id) - 1)),
            ))
        }
    }
    pub fn rows(&self, pattern: i32) -> i32 {
        unsafe { (self.api.module_get_pattern_num_rows)(self.handle.as_ptr(), pattern) }
    }
    pub fn note(&self, pattern: i32, row: i32, channel: i32) -> Option<u8> {
        let note = unsafe {
            (self.api.module_get_pattern_row_channel_command)(
                self.handle.as_ptr(),
                pattern,
                row,
                channel,
                0,
            )
        };
        (1..=120).contains(&note).then(|| note - 1)
    }
    pub fn render(&mut self, rate: u32, channels: usize, pcm: &mut [f32]) -> usize {
        let read = match channels {
            1 => self.api.module_read_float_mono,
            2 => self.api.module_read_interleaved_float_stereo,
            4 => self.api.module_read_interleaved_float_quad,
            _ => unreachable!("libopenmpt renders mono, stereo or quad"),
        };
        unsafe {
            read(
                self.handle.as_ptr(),
                rate as i32,
                pcm.len() / channels,
                pcm.as_mut_ptr(),
            )
        }
    }
}
