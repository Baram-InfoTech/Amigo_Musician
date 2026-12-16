//! 긴 임펄스 응답의 주파수 영역 곱셈을 렌더 작업자에서만 실행한다.
//! 오디오 장치 콜백은 완료된 PCM만 읽고 GPU 핸들을 보유하지 않는다.
use amm_runtime::{
    Player,
    fx::{ConvolutionTail, Spectrum},
};
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::OnceLock,
    time::{Duration, Instant},
};
use wgpu::{util::DeviceExt, *};

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Offline(u64),
    Ahead,
}

const BATCH: usize = 16;
const BATCH_FRAMES: u64 = 256 * BATCH as u64;
static GPU: OnceLock<Option<Context>> = OnceLock::new();

#[derive(Debug, PartialEq)]
enum Policy {
    Cpu,
    Auto,
    Force(usize),
}

fn policy(option: &str, mode: Mode) -> Policy {
    match (option, mode) {
        ("" | "auto", _) => Policy::Auto,
        ("offline", Mode::Offline(_)) | ("ahead", Mode::Ahead) | ("all", _) => Policy::Force(BATCH),
        ("realtime", Mode::Ahead) => Policy::Force(1),
        _ => Policy::Cpu,
    }
}

// 초기화가 필요한 짧은 작업은 장치 조회조차 생략한다.
// 실제 선택은 해당 IR과 출력 채널로 전송·계산·읽기까지 측정한 뒤에 한다.
fn worth_probing(batches: u64, parts: usize, channels: usize, cold: bool) -> bool {
    let work = batches.saturating_mul((parts * channels) as u64);
    batches >= 8 && (!cold || work >= 32_000)
}

pub(crate) fn profitable(cpu: Duration, gpu: Duration, setup: Duration, batches: u64) -> bool {
    gpu.as_secs_f64() < cpu.as_secs_f64() * 0.85
        && cpu.saturating_sub(gpu).as_secs_f64() * batches as f64 > setup.as_secs_f64() * 1.25
}

pub fn configure(player: &mut Player, mode: Mode) -> bool {
    if std::env::var("AMIGO_COMPUTE").as_deref() == Ok("cpu") {
        return false;
    }
    let requested = std::env::var("AMIGO_GPU_AUDIO").unwrap_or_default();
    match policy(&requested, mode) {
        Policy::Cpu => false,
        Policy::Force(batch) => install(player, batch),
        Policy::Auto => automatic(player, mode),
    }
}

pub(crate) fn automatic(player: &mut Player, mode: Mode) -> bool {
    let project = player.project();
    if !project
        .song_info
        .console
        .tracks
        .iter()
        .take(project.tracks.len())
        .any(|t| t.sends[2] > 0.)
    {
        return false;
    }
    let frames = match mode {
        Mode::Offline(frames) => frames,
        Mode::Ahead => (player.duration_seconds() * f64::from(player.output_rate())) as u64,
    };
    build(player, BATCH, Some(frames / BATCH_FRAMES))
}

pub(crate) fn install(player: &mut Player, batch: usize) -> bool {
    build(player, batch, None)
}

fn build(player: &mut Player, batch: usize, auto: Option<u64>) -> bool {
    player.install_convolution_tail(batch, |ir, inputs, channels, direct| {
        let parts = ir.len() / inputs;
        if parts < 128
            || auto.is_some_and(|n| !worth_probing(n, parts, channels, GPU.get().is_none()))
        {
            return None;
        }
        catch_unwind(|| {
            let start = Instant::now();
            let context = GPU.get_or_init(Context::open).as_ref()?;
            let mut tail = Tail::new(context, ir, inputs, channels, direct, batch)?;
            if let Some(n) = auto {
                let (cpu, gpu) = tail.compare(ir)?;
                let setup = start.elapsed();
                let use_gpu = profitable(cpu, gpu, setup, n);
                if cfg!(test) || std::env::var_os("AMIGO_PROFILE").is_some() {
                    eprintln!("Amigo IR auto parts={parts} channels={channels} batches={n} cpu={cpu:?} gpu={gpu:?} setup={setup:?} use_gpu={use_gpu}");
                }
                if !use_gpu {
                    return None;
                }
                tail.guard = Some(BatchGuard { cpu, slow: 0 });
            }
            Some(tail)
        })
        .ok()
        .flatten()
        .map(|v| Box::new(v) as Box<dyn ConvolutionTail>)
    })
}

struct Context {
    device: Device,
    queue: Queue,
    pipeline: ComputePipeline,
    identity: String,
}
impl Context {
    fn open() -> Option<Self> {
        let (device, queue, info) = crate::gpu_device::hardware()?;
        let scope = device.push_error_scope(ErrorFilter::Validation);
        let module = device.create_shader_module(include_wgsl!("shaders/convolution.wgsl"));
        let pipeline = device.create_compute_pipeline(&ComputePipelineDescriptor {
            label: Some("Amigo IR"),
            layout: None,
            module: &module,
            entry_point: Some("convolve"),
            compilation_options: Default::default(),
            cache: None,
        });
        if let Some(error) = pollster::block_on(scope.pop()) {
            eprintln!("Amigo convolution: {error}");
            return None;
        }
        let identity = format!(
            "ir-v1/{:?}/{}/{}/{}",
            info.backend, info.name, info.driver, info.driver_info
        );
        if cfg!(test) || std::env::var_os("AMIGO_PROFILE").is_some() {
            eprintln!("{identity}");
        }
        Some(Self {
            device,
            queue,
            pipeline,
            identity,
        })
    }
}

// 초기 진단 이후에도 같은 크기의 작업을 비교한다. 이력 전체를 다시 전송한
// 직후와 일시적인 지연은 제외하고, 연속 3회 CPU보다 느리면 복귀한다.
struct BatchGuard {
    cpu: Duration,
    slow: u8,
}
impl BatchGuard {
    fn keep(&mut self, elapsed: Duration, reset: bool) -> bool {
        if reset || elapsed < self.cpu {
            self.slow = 0;
        } else {
            self.slow = self.slow.saturating_add(1);
        }
        self.slow < 3
    }
}

struct Tail {
    gpu: &'static Context,
    ring: Buffer,
    params: Buffer,
    result: Buffer,
    read: Buffer,
    bind: BindGroup,
    parts: usize,
    channels: usize,
    inputs: usize,
    direct: usize,
    batch: usize,
    key: String,
    guard: Option<BatchGuard>,
}
impl Tail {
    fn new(
        gpu: &'static Context,
        ir: &[Spectrum],
        inputs: usize,
        channels: usize,
        direct: usize,
        batch: usize,
    ) -> Option<Self> {
        let device = &gpu.device;
        let parts = ir.len() / inputs;
        let size = |n: usize| (n * size_of::<Spectrum>()) as u64;
        let limit = device.limits().max_storage_buffer_binding_size;
        if size(channels * parts) > limit || size(ir.len()) > limit {
            return None;
        }
        let create = |size, usage| {
            device.create_buffer(&BufferDescriptor {
                label: None,
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let impulse = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("IR"),
            contents: bytemuck::cast_slice(ir),
            usage: BufferUsages::STORAGE,
        });
        let ring = create(
            size(parts * channels),
            BufferUsages::STORAGE | BufferUsages::COPY_DST,
        );
        let params = create(20, BufferUsages::STORAGE | BufferUsages::COPY_DST);
        let result = create(
            size(channels * batch),
            BufferUsages::STORAGE | BufferUsages::COPY_SRC,
        );
        let read = create(
            result.size(),
            BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        );
        let entries = [&impulse, &ring, &params, &result];
        let bind = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &gpu.pipeline.get_bind_group_layout(0),
            entries: &std::array::from_fn::<_, 4, _>(|i| BindGroupEntry {
                binding: i as u32,
                resource: entries[i].as_entire_binding(),
            }),
        });
        Some(Self {
            gpu,
            ring,
            params,
            result,
            read,
            bind,
            parts,
            channels,
            inputs,
            direct,
            batch,
            guard: None,
            key: format!("{}/{}", gpu.identity, batch),
        })
    }

    // 장치 측정용 입력으로 IR 스펙트럼을 재사용한다. 실제 재생 첫 블록은 reset으로
    // 이력을 전부 교체하므로 재생 위치, 보이스, 체크포인트는 건드리지 않는다.
    fn compare(&mut self, ir: &[Spectrum]) -> Option<(Duration, Duration)> {
        let history: Vec<_> = ir
            .chunks_exact(self.parts)
            .cycle()
            .take(self.channels)
            .collect();
        let zero = [num_complex::Complex32::default(); 512];
        let mut output = vec![zero; self.channels * self.batch];
        let mut reference = vec![zero; self.channels];
        self.run(&history, 0, true, &mut output)?;
        let mut cpu = [Duration::ZERO; 3];
        let mut gpu = cpu;
        for i in 0..3 {
            let head = (i + 1) * self.batch;
            let now = Instant::now();
            self.run(&history, head, false, &mut output)?;
            gpu[i] = now.elapsed();
            let now = Instant::now();
            for (sum, lane) in reference.iter_mut().zip(&history) {
                sum.fill(Default::default());
                amm_runtime::fx::accumulate_spectrum(
                    sum,
                    &lane[self.direct..],
                    lane,
                    (head + self.parts - self.direct) % self.parts,
                );
            }
            cpu[i] = now.elapsed() * self.batch as u32;
            // 첫 블록의 결과도 함께 검사한다. 오차가 크면 이 작업은 CPU에서 처리한다.
            if !reference
                .iter()
                .flatten()
                .zip(output.iter().flatten())
                .all(|(a, b)| (*a - *b).norm_sqr() <= 1e-8 * (1. + a.norm_sqr()))
            {
                return None;
            }
        }
        cpu.sort_unstable();
        gpu.sort_unstable();
        Some((cpu[1], gpu[1]))
    }

    fn run(
        &mut self,
        history: &[&[Spectrum]],
        head: usize,
        reset: bool,
        out: &mut [Spectrum],
    ) -> Option<()> {
        let Context {
            device,
            queue,
            pipeline,
            ..
        } = self.gpu;
        // 처음 연결하거나 체크포인트를 복원했을 때만 전체 이력을 올린다.
        let count = if reset { self.parts } else { self.batch };
        let start = (head + 1 + self.parts - count) % self.parts;
        for (lane, pcm) in history.iter().enumerate() {
            let send = |a: usize, b: usize| {
                let offset = (lane * self.parts + a) * size_of::<Spectrum>();
                queue.write_buffer(&self.ring, offset as u64, bytemuck::cast_slice(&pcm[a..b]));
            };
            send(start, (start + count).min(self.parts));
            if start + count > self.parts {
                send(0, start + count - self.parts);
            }
        }
        let cfg = [self.parts, self.channels, self.inputs, head, self.direct].map(|v| v as u32);
        queue.write_buffer(&self.params, 0, bytemuck::cast_slice(&cfg));
        let mut commands = device.create_command_encoder(&Default::default());
        {
            let mut pass = commands.begin_compute_pass(&Default::default());
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.dispatch_workgroups(4, self.channels as u32, self.batch as u32);
        }
        commands.copy_buffer_to_buffer(&self.result, 0, &self.read, 0, self.result.size());
        let index = queue.submit([commands.finish()]);
        let timeout = Duration::from_millis(if self.batch == 1 && !reset { 4 } else { 100 });
        crate::gpu_device::readback(device, index, &self.read, timeout, |bytes| {
            bytemuck::cast_slice_mut(out).copy_from_slice(bytes);
            Some(())
        })?;
        out.iter()
            .flatten()
            .all(|c| c.re.is_finite() && c.im.is_finite())
            .then_some(())
    }
}
impl ConvolutionTail for Tail {
    fn key(&self) -> &str {
        &self.key
    }
    fn process(
        &mut self,
        history: &[&[Spectrum]],
        head: usize,
        reset: bool,
        out: &mut [Spectrum],
    ) -> bool {
        let start = Instant::now();
        let ok = catch_unwind(AssertUnwindSafe(|| self.run(history, head, reset, out)))
            .ok()
            .flatten()
            .is_some();
        ok && self
            .guard
            .as_mut()
            .is_none_or(|g| g.keep(start.elapsed(), reset))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_by_default_and_diagnostics_are_explicit() {
        for mode in [Mode::Ahead, Mode::Offline(48000)] {
            assert_eq!(policy("", mode), Policy::Auto);
            assert_eq!(policy("auto", mode), Policy::Auto);
            assert_eq!(policy("all", mode), Policy::Force(16));
            assert_eq!(policy("cpu", mode), Policy::Cpu);
            assert_eq!(policy("quantize", mode), Policy::Cpu);
        }
        assert_eq!(policy("realtime", Mode::Ahead), Policy::Force(1));
        assert_eq!(policy("realtime", Mode::Offline(48000)), Policy::Cpu);
    }

    #[test]
    fn adaptive_guard_ignores_upload_and_transient_slowdown() {
        let fast = Duration::from_millis(1);
        let slow = Duration::from_millis(3);
        let mut guard = BatchGuard {
            cpu: Duration::from_millis(2),
            slow: 0,
        };
        for elapsed in [slow, slow, fast, slow, slow] {
            assert!(guard.keep(elapsed, false));
        }
        assert!(guard.keep(slow, true));
        assert!(guard.keep(slow, false));
        assert!(guard.keep(slow, false));
        assert!(!guard.keep(slow, false));
    }

    #[test]
    fn exclude_small_or_marginal_jobs() {
        assert!(!worth_probing(7, 375, 2, false));
        assert!(!worth_probing(40, 375, 2, true));
        assert!(worth_probing(46, 375, 2, true));
        let ms = Duration::from_millis;
        assert!(!profitable(ms(4), ms(5), ms(0), 100));
        assert!(!profitable(ms(10), ms(9), ms(0), 100));
        assert!(!profitable(ms(4), ms(1), ms(100), 40));
        assert!(profitable(ms(4), ms(1), ms(100), 50));
    }
}
