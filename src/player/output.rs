use super::{
    Song,
    analyzer::{N, Signal},
    buffer::{Renderer, Shared},
};
use amm_runtime::spatial::Layout;
use anyhow::Result;
use cpal::{
    FromSample, SizedSample,
    traits::{DeviceTrait, StreamTrait},
};
use std::sync::{Arc, Mutex, atomic::AtomicBool, mpsc};

pub type Monitor = Arc<Mutex<[f32; N]>>;
pub struct Output {
    _stream: cpal::Stream,
    pub renderer: Renderer,
    pub rate: u32,
    pub layout: Layout,
    pub format: cpal::SampleFormat,
    pub errors: mpsc::Receiver<String>,
}
impl Output {
    pub fn connect(
        song: Song,
        monitor: Monitor,
        repeat: Arc<AtomicBool>,
        request: Option<crate::device_output::Settings>,
    ) -> Result<Self> {
        let crate::device_output::DeviceOutput {
            device,
            config: cfg,
            layout,
        } = crate::device_output::select(request)?;
        let rate = cfg.sample_rate().0;
        let (tx, errors) = mpsc::channel();
        let renderer = Renderer::start(song, layout, rate, repeat)?;
        macro_rules! open {
            ($t:ty) => {
                stream::<$t>(
                    &device,
                    &cfg.config(),
                    renderer.shared.clone(),
                    monitor,
                    layout,
                    tx,
                )?
            };
        }
        let stream = crate::device_output::with_sample_type!(cfg.sample_format(), open, "출력");
        stream.play()?;
        Ok(Self {
            _stream: stream,
            renderer,
            rate,
            layout,
            format: cfg.sample_format(),
            errors,
        })
    }
}
fn stream<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    cfg: &cpal::StreamConfig,
    shared: Arc<Shared>,
    monitor: Monitor,
    layout: Layout,
    tx: mpsc::Sender<String>,
) -> Result<cpal::Stream> {
    let ch = layout.channels();
    let order = layout.device_order();
    let mut signal = Signal::default();
    let mut scratch = [0.; 8 * N];
    Ok(device.build_output_stream(
        cfg,
        move |out: &mut [T], _| {
            let frames = out.len() / ch;
            for block in out.chunks_mut(N * ch) {
                let samples = &mut scratch[..block.len()];
                shared.read(samples, ch, frames);
                for (dest, src) in block.chunks_exact_mut(ch).zip(samples.chunks_exact(ch)) {
                    for i in 0..ch {
                        dest[i] = T::from_sample(src[order[i]]);
                    }
                    signal.push(src.iter().sum::<f32>() / ch as f32);
                }
            }
            shared.notify();
            signal.publish(&monitor);
        },
        move |e| {
            let _ = tx.send(e.to_string());
        },
        None,
    )?)
}
