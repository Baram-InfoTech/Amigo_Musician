//! 파형 편집용 별도 연산 장치. 백그라운드 작업에서만 초기화하며 오디오 콜백과 GL 상태를 공유하지 않는다.
use std::{
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use wgpu::{util::DeviceExt, *};

struct Engine {
    device: Device,
    queue: Queue,
    kernels: [ComputePipeline; 5],
}
#[derive(Clone, Copy)]
enum Kernel {
    Pitch,
    Loop,
    Align,
    Correlation,
    Quantize,
}

impl Engine {
    fn init() -> Option<Self> {
        let (device, queue, info) = crate::gpu_device::hardware()?;
        let scope = device.push_error_scope(ErrorFilter::Validation);
        let shader = device.create_shader_module(include_wgsl!("shaders/edit.wgsl"));
        let kernels = ["resample", "loops", "alignment", "correlation", "quantize"].map(|label| {
            device.create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some(label),
                layout: None,
                module: &shader,
                entry_point: Some(label),
                compilation_options: Default::default(),
                cache: None,
            })
        });
        if let Some(e) = pollster::block_on(scope.pop()) {
            eprintln!("Amigo compute: {e}");
            return None;
        }
        if cfg!(test) || std::env::var_os("AMIGO_PROFILE").is_some() {
            eprintln!("Amigo compute: {} {:?}", info.name, info.backend);
        }
        Some(Self {
            device,
            queue,
            kernels,
        })
    }

    fn run(&self, kernel: Kernel, pcm: &[f32], params: &[u32], count: usize) -> Option<Vec<f32>> {
        let device = &self.device;
        let upload = |data: &[u8]| {
            device.create_buffer_init(&util::BufferInitDescriptor {
                label: None,
                contents: data,
                usage: BufferUsages::STORAGE,
            })
        };
        let size = (count * 4) as u64;
        let create = |usage| {
            device.create_buffer(&BufferDescriptor {
                label: None,
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let samples = upload(bytemuck::cast_slice(pcm));
        let options = upload(bytemuck::cast_slice(params));
        let result = create(BufferUsages::STORAGE | BufferUsages::COPY_SRC);
        let read = create(BufferUsages::MAP_READ | BufferUsages::COPY_DST);
        let pipeline = &self.kernels[kernel as usize];
        let bind = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: samples.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: options.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: result.as_entire_binding(),
                },
            ],
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &bind, &[]);
            let jobs = match kernel {
                Kernel::Align => 1,
                Kernel::Correlation => count * 128,
                Kernel::Loop | Kernel::Quantize => count,
                Kernel::Pitch => count / params[0] as usize,
            };
            pass.dispatch_workgroups(jobs.div_ceil(128) as u32, 1, 1);
        }
        encoder.copy_buffer_to_buffer(&result, 0, &read, 0, size);
        let submission = self.queue.submit([encoder.finish()]);
        crate::gpu_device::readback(
            device,
            submission,
            &read,
            Duration::from_secs(5),
            |mapped| {
                let floats: &[f32] = bytemuck::try_cast_slice(mapped).ok()?;
                floats
                    .iter()
                    .all(|x| x.is_finite())
                    .then(|| floats.to_vec())
            },
        )
    }
}

static DEVICE: OnceLock<Option<Engine>> = OnceLock::new();
static FAILED: AtomicBool = AtomicBool::new(false);

fn disabled() -> bool {
    static CPU: OnceLock<bool> = OnceLock::new();
    *CPU.get_or_init(|| std::env::var("AMIGO_COMPUTE").as_deref() == Ok("cpu"))
        || FAILED.load(Ordering::Relaxed)
}

// 장치 생성 비용이 짧은 편집보다 클 수 있다. 패널을 펼칠 때 한 번만 준비하고,
// 준비가 끝나기 전 들어온 요청은 대기하지 않고 CPU로 실행한다.
pub fn prepare() {
    static STARTED: std::sync::Once = std::sync::Once::new();
    if disabled() {
        return;
    }
    STARTED.call_once(|| {
        let _ = std::thread::Builder::new()
            .name("wave-compute".into())
            .spawn(|| {
                if std::panic::catch_unwind(|| DEVICE.get_or_init(Engine::init)).is_err() {
                    FAILED.store(true, Ordering::Relaxed);
                }
            });
    });
}

fn execute(kernel: Kernel, pcm: &[f32], params: &[u32], count: usize) -> Option<Vec<f32>> {
    if FAILED.load(Ordering::Relaxed)
        || count == 0
        || pcm.len() > MAX
        || count > MAX
        || params.len() > 2 * MAX + 2
    {
        return None;
    }
    let output = std::panic::catch_unwind(|| {
        DEVICE
            .get_or_init(Engine::init)
            .as_ref()?
            .run(kernel, pcm, params, count)
    })
    .ok()
    .flatten();
    if output.is_none() {
        FAILED.store(true, Ordering::Relaxed);
    }
    output
}

// 하나의 디스패치와 버퍼 크기를 제한한다. 큰 편집·장치 미지원·연산 실패는 원래 CPU 경로로 처리한다.
const MAX: usize = 8_000_000;
pub fn enabled() -> bool {
    !disabled() && DEVICE.get().is_some_and(Option::is_some)
}

pub fn pitch(x: &[f32], ch: usize, ratio: f64, m: usize) -> Option<Vec<f32>> {
    if !(1..=2).contains(&ch) || m > MAX / ch || x.len() > MAX {
        return None;
    }
    // 긴 음원에서도 소수부를 잃지 않도록 원본의 정수 프레임과 보간 비율을 분리한다.
    let mut params = Vec::with_capacity(2 + 2 * m);
    params.extend([ch as u32, ((1. / ratio.max(1.)) as f32).to_bits()]);
    for i in 0..m {
        let t = i as f64 * ratio;
        params.push(t as u32);
        params.push((t.fract() as f32).to_bits());
    }
    execute(Kernel::Pitch, x, &params, m * ch)
}

pub fn alignment(data: &[f32], ch: usize, hop: usize, centers: &[usize]) -> Option<Vec<f32>> {
    if !(1..=2).contains(&ch) || centers.is_empty() || centers.len() > 1024 {
        return None;
    }
    let mut params = vec![ch as u32, hop as u32];
    params.extend(centers.iter().map(|&k| k as u32));
    let result = execute(Kernel::Align, data, &params, centers.len())?;
    result
        .iter()
        .zip(centers)
        .all(|(&v, &k)| {
            (v as usize).abs_diff(k) <= hop / 2 && v as usize + 2 * hop <= data.len() / ch
        })
        .then_some(result)
}

pub fn loops(x: &[f32], ch: usize, win: usize, stride: usize, step: usize) -> Option<Vec<f32>> {
    if !(1..=2).contains(&ch) || x.len() > MAX {
        return None;
    }
    let n = x.len() / ch;
    let rows = (n * 2 / 5 - n / 5).div_ceil(stride);
    let cols = (n * 4 / 5 - n * 3 / 5).div_ceil(step);
    let params = [ch, win, n / 5, stride, n * 3 / 5, step, cols].map(|n| n as u32);
    execute(Kernel::Loop, x, &params, rows * cols)
}

pub fn integer_pcm(pcm: &[f32], bits: u16) -> Option<Vec<f32>> {
    if disabled() || !matches!(bits, 16 | 24) {
        return None;
    }
    execute(Kernel::Quantize, pcm, &[1 << (bits - 1)], pcm.len())
}

pub fn correlation(x: &[f64], max: usize) -> Option<Vec<f32>> {
    let pcm: Vec<_> = x.iter().map(|&v| v as f32).collect();
    execute(Kernel::Correlation, &pcm, &[x.len() as u32], max + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{stretch::process, wave_tools::loop_points};
    use std::time::Instant;

    #[test]
    fn unsupported_formats_skip_gpu() {
        assert!(pitch(&[0.; 4], 4, 1., 1).is_none());
        assert!(pitch(&[0.; 2], 2, 1., MAX).is_none());
        assert!(alignment(&[0.; 2], 2, 32, &[0; 1025]).is_none());
    }

    fn median<T>(mut f: impl FnMut() -> T) -> f64 {
        let mut ms = [0.; 5];
        for v in &mut ms {
            let t = Instant::now();
            std::hint::black_box(f());
            *v = t.elapsed().as_secs_f64() * 1000.;
        }
        ms.sort_by(f64::total_cmp);
        ms[2]
    }

    #[test]
    #[ignore = "GPU가 연결된 PC에서만 실행"]
    fn compare_hardware() {
        let x: Vec<_> = (0..480000)
            .flat_map(|i| {
                let t = i as f64 / 48000.;
                let a = (t * 1382.3).sin() * 0.35 + (t * 3456.1).sin() * 0.14;
                [
                    (a * (0.8 + 0.15 * (t * 4.).sin())) as f32,
                    (a + (t * 679.).sin() * 0.1) as f32,
                ]
            })
            .collect();
        let t = Instant::now();
        pitch(&x, 2, 1.25, 384000).expect("실제 GPU를 초기화할 수 없음");
        eprintln!("cold pitch {:.3} ms", t.elapsed().as_secs_f64() * 1000.);
        alignment(&x, 2, 800, &[800, 1600]).unwrap();
        loops(&x, 2, 137, 4000, 200).unwrap();
        let tone: Vec<_> = (0..5000)
            .map(|i| (i as f64 * std::f64::consts::TAU * 440. / 16000.).sin())
            .collect();
        let track = |gpu| crate::wave_tools::correlations(&tone, 457, gpu);
        assert!(correlation(&tone, 457).is_some());
        let cpu = track(false);
        let gpu = track(true);
        for (i, &v) in cpu.iter().enumerate().skip(1) {
            assert!((v - gpu[i]).abs() < 1e-5);
        }
        eprintln!(
            "correlation cpu {:.3} gpu {:.3} ms",
            median(|| track(false)),
            median(|| track(true))
        );
        for (label, time, key) in [
            ("pitch", 0.8, 12. * 1.25f64.log2()),
            ("stretch", 1.2, 0.),
            ("both", 1., 3.),
        ] {
            let run = |gpu| process(&x, 2, 48000, time, key, gpu).unwrap();
            let a = run(false);
            let b = run(true);
            assert_eq!(a.len(), b.len());
            let peak = a
                .iter()
                .zip(&b)
                .map(|(x, y)| (x - y).abs())
                .fold(0., f32::max);
            let rms = (a
                .iter()
                .zip(&b)
                .map(|(x, y)| f64::from(x - y).powi(2))
                .sum::<f64>()
                / a.len() as f64)
                .sqrt();
            eprintln!(
                "{label} cpu {:.3} gpu {:.3} ms max {peak:.8} rms {rms:.9}",
                median(|| run(false)),
                median(|| run(true))
            );
            assert!(peak < 0.0001);
        }
        let run = |gpu| loop_points(&x, 2, 48000, gpu).unwrap();
        assert_eq!(run(false), run(true));
        eprintln!(
            "loop cpu {:.3} gpu {:.3} ms {:?}",
            median(|| run(false)),
            median(|| run(true)),
            run(true)
        );
        alignment(&x, 2, 800, &[800, 1600]).unwrap();
    }
}
