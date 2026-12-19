use super::{
    Song,
    analyzer::{N, Signal},
    buffer::Renderer,
};
use amm_runtime::spatial::Layout;
use anyhow::Result;
use std::sync::{Arc, Mutex, atomic::AtomicBool};

pub type Monitor = Arc<Mutex<[f32; N]>>;
pub struct Output {
    pub streams: crate::device_output::Streams,
    pub renderer: Renderer,
    pub rate: u32,
    pub layout: Layout,
    pub format: cpal::SampleFormat,
}
impl Output {
    pub fn connect(
        song: Song,
        monitor: Monitor,
        repeat: Arc<AtomicBool>,
        request: Option<&crate::device_output::Request>,
    ) -> Result<Self> {
        let settings = crate::device_output::Request::resolve(request)?;
        let crate::device_output::Settings {
            layout,
            rate,
            format,
        } = settings;
        let renderer = Renderer::start(song, layout, rate, repeat)?;
        let shared = renderer.shared.clone();
        let ch = layout.channels();
        let mut signal = Signal::default();
        let streams = crate::device_output::Streams::new(
            settings,
            request.map_or(&[][..], |r| &r.devices),
            move |samples| {
                shared.read(samples, ch, samples.len() / ch);
                for frame in samples.chunks_exact(ch) {
                    signal.push(frame.iter().sum::<f32>() / ch as f32);
                }
                shared.notify();
                signal.publish(&monitor);
            },
        )?;
        Ok(Self {
            streams,
            renderer,
            rate,
            layout,
            format,
        })
    }
}
