//! 파형 편집과 컨볼루션의 장치 선택 및 결과 회수 규칙.
//! 작업마다 장치와 큐는 분리해 긴 파형 편집이 선행 렌더링을 기다리게 하지 않는다.
use std::time::Duration;
use wgpu::{
    AdapterInfo, Buffer, Device, DeviceType, Instance, InstanceDescriptor, MapMode, PollType,
    Queue, RequestAdapterOptions, SubmissionIndex,
};

pub fn hardware() -> Option<(Device, Queue, AdapterInfo)> {
    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter =
        pollster::block_on(instance.request_adapter(&RequestAdapterOptions::default())).ok()?;
    let info = adapter.get_info();
    if info.device_type == DeviceType::Cpu {
        return None;
    }
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).ok()?;
    Some((device, queue, info))
}

/// 해당 제출 건만 기다린다. 읽은 뷰의 수명이 끝나야 다음 블록에서 버퍼를 다시 쓸 수 있다.
pub fn readback<T>(
    device: &Device,
    submission: SubmissionIndex,
    read: &Buffer,
    timeout: Duration,
    consume: impl FnOnce(&[u8]) -> Option<T>,
) -> Option<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    read.slice(..).map_async(MapMode::Read, move |result| {
        let _ = tx.send(result);
    });
    device
        .poll(PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(timeout),
        })
        .ok()?;
    rx.try_recv().ok()?.ok()?;
    let result = {
        let view = read.slice(..).get_mapped_range().ok()?;
        consume(&view)
    };
    read.unmap();
    result
}
