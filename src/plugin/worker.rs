//! 이 모듈만 사용자가 고른 바이너리를 로드한다. 프로세스 분리는 보안 샌드박스가 아니다.
use super::*;
use anyhow::Context;
use clack_host::{events::event_types::*, prelude::*};
use clap_sys::{
    ext::{audio_ports::*, gui::*, latency::*, note_ports::*, params::*, tail::*},
    plugin::clap_plugin,
};
use std::{
    io::{self, BufReader, BufWriter},
    path::Path,
    sync::atomic::{AtomicBool, Ordering::*},
    time::Duration,
};

static CALLBACK: AtomicBool = AtomicBool::new(false);
static TOGGLE: AtomicBool = AtomicBool::new(false);
static RESTART: AtomicBool = AtomicBool::new(false);
struct Host;
impl<'a> SharedHandler<'a> for Host {
    fn request_restart(&self) {
        RESTART.store(true, Release);
    }
    fn request_process(&self) {}
    fn request_callback(&self) {
        CALLBACK.store(true, Release);
    }
}
impl HostHandlers for Host {
    fn declare_extensions(builder: &mut HostExtensions<Self>, _: &Host) {
        builder.register::<window::Windows>();
        builder.register::<window::Timers>();
    }
    type Shared<'a> = Host;
    type MainThread<'a> = ();
    type AudioProcessor<'a> = ();
}

// SAFETY: 초기화한 인스턴스의 메인 스레드에서 해당 ID에 명시된 구조체만 조회한다.
// 빌린 참조는 플러그인 인스턴스가 소멸하기 전에 해제한다.
macro_rules! extension {
    ($p:expr,$id:ident,$ty:ty) => {
        ($p.get_extension?)($p, $id.as_ptr()).cast::<$ty>().as_ref()
    };
}
mod window;
fn gui(p: &clap_plugin) -> Option<&clap_plugin_gui> {
    unsafe { extension!(p, CLAP_EXT_GUI, clap_plugin_gui) }
}
fn inspect(p: &clap_plugin, name: String, instrument: bool) -> Option<Info> {
    unsafe {
        let ports = extension!(p, CLAP_EXT_AUDIO_PORTS, clap_plugin_audio_ports)?;
        for input in [true, false] {
            let mut info = std::mem::zeroed();
            let expected = if input && instrument { 0 } else { 1 };
            if (ports.count?)(p, input) != expected
                || expected != 0
                    && (!(ports.get?)(p, 0, input, &mut info) || info.channel_count != 2)
            {
                return None;
            }
        }
        let mut midi = false;
        if instrument {
            let notes = extension!(p, CLAP_EXT_NOTE_PORTS, clap_plugin_note_ports)?;
            let mut info = std::mem::zeroed();
            if (notes.count?)(p, true) == 0 || !(notes.get?)(p, 0, true, &mut info) {
                return None;
            }
            midi = info.supported_dialects & CLAP_NOTE_DIALECT_CLAP == 0;
            if midi && info.supported_dialects & CLAP_NOTE_DIALECT_MIDI == 0 {
                return None;
            }
        }
        let latency = extension!(p, CLAP_EXT_LATENCY, clap_plugin_latency)
            .and_then(|e| e.get)
            .map_or(0, |f| f(p)) as usize;
        let tail = extension!(p, CLAP_EXT_TAIL, clap_plugin_tail)
            .and_then(|e| e.get)
            .map_or(0, |f| f(p)) as usize;
        let floating = gui(p).is_some_and(|g| {
            g.show.is_some()
                && g.destroy.is_some()
                && g.create.is_some()
                && g.is_api_supported
                    .is_some_and(|f| f(p, std::ptr::null(), true))
        });
        let mut params = Vec::new();
        if let Some(ext) = extension!(p, CLAP_EXT_PARAMS, clap_plugin_params) {
            for i in 0..(ext.count?)(p).min(4096) {
                let mut a: clap_param_info = std::mem::zeroed();
                if !(ext.get_info?)(p, i, &mut a)
                    || a.flags & (CLAP_PARAM_IS_HIDDEN | CLAP_PARAM_IS_READONLY) != 0
                    || a.id == u32::MAX
                {
                    continue;
                }
                let mut value = a.default_value;
                if let Some(get) = ext.get_value {
                    get(p, a.id, &mut value);
                }
                if !value.is_finite()
                    || !a.min_value.is_finite()
                    || !a.max_value.is_finite()
                    || a.min_value >= a.max_value
                {
                    continue;
                }
                let bytes: Vec<_> = a
                    .name
                    .iter()
                    .take_while(|&&c| c != 0)
                    .map(|&c| c as u8)
                    .collect();
                params.push(Parameter {
                    id: a.id,
                    name: String::from_utf8_lossy(&bytes).into_owned(),
                    min: a.min_value,
                    max: a.max_value,
                    value,
                    stepped: a.flags & CLAP_PARAM_IS_STEPPED != 0,
                });
            }
        }
        Some(Info {
            name,
            instrument,
            midi,
            latency,
            tail,
            floating,
            params,
        })
    }
}
fn editor(p: &clap_plugin, open: &mut bool) {
    let Some(g) = gui(p) else { return };
    // SAFETY: 같은 메인 스레드에서 생성/표시/파괴 순서를 지킨다.
    unsafe {
        if *open {
            if let Some(hide) = g.hide {
                hide(p);
            }
            g.destroy.unwrap()(p);
            *open = false;
        } else if g.create.unwrap()(p, std::ptr::null(), true) {
            *open = g.show.unwrap()(p);
            if !*open {
                g.destroy.unwrap()(p);
            }
        }
    }
}
fn pump() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let mut msg = std::mem::zeroed();
        while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
fn run(path: &Path, rate: u32) -> Result<()> {
    ensure!(
        path.is_absolute()
            && path
                .extension()
                .is_some_and(|v| v.eq_ignore_ascii_case("clap")),
        "CLAP 경로를 확인하세요."
    );
    let host = HostInfo::new(
        "Amigo Musician",
        "Baram InfoTech LLC",
        "https://baram.it",
        env!("CARGO_PKG_VERSION"),
    )?;
    // SAFETY: 사용자가 신뢰하는 바이너리를 직접 고른 경우에만 실행한다.
    let entry = unsafe { PluginEntry::load(path) }?;
    let factory = entry.get_plugin_factory().context("CLAP 팩토리 없음")?;
    let desc = factory
        .plugin_descriptors()
        .find(|d| {
            d.features()
                .any(|f| matches!(f.to_bytes(), b"instrument" | b"audio-effect"))
        })
        .context("지원하는 CLAP 악기나 효과 없음")?;
    let synth = desc.features().any(|f| f.to_bytes() == b"instrument");
    let id = desc.id().context("CLAP ID 없음")?;
    let mut instance = PluginInstance::<Host>::new(|_| Host, |_| (), &entry, id, &host)?;
    let audio = instance.activate(
        |_, _| (),
        PluginAudioConfiguration {
            sample_rate: rate as f64,
            min_frames_count: BLOCK as u32,
            max_frames_count: BLOCK as u32,
        },
    )?;
    let info = inspect(
        instance.plugin_shared_handle().as_raw(),
        desc.name().unwrap_or(id).to_string_lossy().into_owned(),
        synth,
    )
    .context("스테레오 입출력 효과 또는 노트 입력과 스테레오 출력이 있는 악기를 선택하세요.")?;
    let mut open = false;
    let (audio, result) = std::thread::scope(|s| {
        let handle = s.spawn(|| {
            let mut processor = audio.start_processing().expect("CLAP 처리 시작 실패");
            let result = serve(&mut processor, &info);
            (processor.stop_processing(), result)
        });
        while !handle.is_finished() {
            if CALLBACK.swap(false, AcqRel) {
                instance.call_on_main_thread_callback();
            }
            window::update(
                instance.plugin_shared_handle().as_raw(),
                &mut open,
                info.floating,
            );
            pump();
            std::thread::sleep(Duration::from_millis(8));
        }
        handle.join()
    })
    .map_err(|_| anyhow::anyhow!("CLAP 처리 중단"))?;
    if open {
        editor(instance.plugin_shared_handle().as_raw(), &mut open);
    }
    instance.deactivate(audio);
    result
}
fn serve(processor: &mut StartedPluginAudioProcessor<Host>, info: &Info) -> Result<()> {
    let mut input = BufReader::new(io::stdin().lock());
    let mut output = BufWriter::new(io::stdout().lock());
    let meta = serde_json::to_vec(info)?;
    output.write_all(&(meta.len() as u32).to_le_bytes())?;
    output.write_all(&meta)?;
    output.flush()?;
    let mut inputs = AudioPorts::with_capacity(2, 1);
    let mut outputs = AudioPorts::with_capacity(2, 1);
    let mut events = EventBuffer::new();
    loop {
        let [kind] = take(&mut input)?;
        ensure!(
            !RESTART.load(Acquire),
            "포트나 지연 시간이 바뀌었습니다. CLAP을 다시 여세요."
        );
        match kind {
            QUIT => return Ok(()),
            RESET => {
                processor.reset();
            }
            EDITOR => TOGGLE.store(true, Release),
            PARAM => {
                let id = ClapId::from_raw(u32::from_le_bytes(take(&mut input)?))
                    .context("잘못된 매개변수")?;
                let v = f64::from_le_bytes(take(&mut input)?);
                events.push(&ParamValueEvent::new(0, id, Pckn::match_all(), v));
                continue;
            }
            AUDIO => {
                let n = u32::from_le_bytes(take(&mut input)?);
                for _ in 0..n {
                    let e = super::Event::read(&mut input)?;
                    let time = e.offset as u32;
                    let addr = Pckn::new(0u16, 0u16, e.key as u16, e.id);
                    if info.midi {
                        let velocity = if e.on {
                            (e.velocity * 127.).round().clamp(1., 127.) as u8
                        } else {
                            0
                        };
                        events.push(&MidiEvent::new(
                            time,
                            0,
                            [if e.on { 0x90 } else { 0x80 }, e.key, velocity],
                        ));
                    } else if e.on {
                        events.push(&NoteOnEvent::new(time, addr, e.velocity as f64));
                    } else {
                        events.push(&NoteOffEvent::new(time, addr, 0.));
                    }
                }
                let mut pcm = read_pcm(&mut input)?;
                let mut x = [[0f32; BLOCK]; 2];
                let mut y = [[0f32; BLOCK]; 2];
                for (i, f) in pcm.iter().enumerate() {
                    x[0][i] = f[0];
                    x[1][i] = f[1];
                }
                let src = if info.instrument {
                    InputAudioBuffers::empty()
                } else {
                    inputs.with_input_buffers([AudioPortBuffer {
                        latency: 0,
                        channels: AudioPortBufferType::f32_input_only(
                            x.iter_mut().map(InputChannel::variable),
                        ),
                    }])
                };
                let mut dst = outputs.with_output_buffers([AudioPortBuffer {
                    latency: 0,
                    channels: AudioPortBufferType::f32_output_only(
                        y.iter_mut().map(|v| v.as_mut_slice()),
                    ),
                }]);
                processor.process(
                    &src,
                    &mut dst,
                    &events.as_input(),
                    &mut OutputEvents::void(),
                    None,
                    None,
                )?;
                events.clear();
                for (i, f) in pcm.iter_mut().enumerate() {
                    *f = [y[0][i], y[1][i]];
                }
                write_pcm(&mut output, &pcm)?;
            }
            _ => anyhow::bail!("CLAP 통신 오류"),
        }
        output.write_all(&[READY])?;
        output.flush()?;
    }
}
pub fn worker_requested() -> bool {
    let Some(folder) = std::env::var_os(WORK) else {
        return false;
    };
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(std::ffi::OsStr::new("--clap-worker")) {
        return false;
    }
    if let Some(file) = args.next()
        && let Err(e) = run(
            Path::new(&file),
            args.next()
                .and_then(|s| s.to_str()?.parse().ok())
                .unwrap_or(48000),
        )
    {
        let _ = std::fs::write(Path::new(&folder).join("error"), e.to_string());
        std::process::exit(1);
    }
    true
}
