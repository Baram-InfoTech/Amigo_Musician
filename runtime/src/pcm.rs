//! Immutable sample storage. Long samples unpack in blocks to a private backing file.
use crate::project::PcmFormat;
use anyhow::{Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    fmt,
    io::{Read, Write},
    ops::Deref,
};

const PAGE_THRESHOLD: usize = 4 << 20;
// 매핑 직전 이미 디코딩한 블록에서 해시를 얻어 탐색 준비 중 전체 파일을 다시 읽지 않는다.
pub struct MappedPcm {
    data: memmap2::Mmap,
    pub(crate) digest: [u8; 32],
}

pub enum Pcm {
    Memory(Vec<f32>),
    Mapped(MappedPcm),
}

impl Default for Pcm {
    fn default() -> Self {
        Self::Memory(Vec::new())
    }
}
impl fmt::Debug for Pcm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Pcm").field("values", &self.len()).finish()
    }
}
impl PartialEq for Pcm {
    fn eq(&self, other: &Self) -> bool {
        **self == **other
    }
}
impl Deref for Pcm {
    type Target = [f32];
    fn deref(&self) -> &[f32] {
        match self {
            Self::Memory(v) => v,
            Self::Mapped(map) => bytemuck::cast_slice(map.data.as_ref()),
        }
    }
}

impl Pcm {
    pub fn as_slice(&self) -> &[f32] {
        self
    }
    pub fn from_values(values: Vec<f32>) -> Self {
        if !cfg!(target_family = "wasm")
            && values.len() >= PAGE_THRESHOLD / 4
            && let Ok(mut file) = tempfile::tempfile()
            && file.write_all(bytemuck::cast_slice(&values)).is_ok()
            && let Ok(storage) =
                Self::map(file, Sha256::digest(bytemuck::cast_slice(&values)).into())
        {
            return storage;
        }
        Self::Memory(values)
    }
    fn map(file: std::fs::File, digest: [u8; 32]) -> Result<Self> {
        // The private, unnamed file has no other writer and the sole handle is dropped here.
        let mapped = unsafe { memmap2::Mmap::map(&file)? };
        #[cfg(unix)]
        let _ = mapped.advise_range(memmap2::Advice::WillNeed, 0, mapped.len().min(256 << 10));
        Ok(Self::Mapped(MappedPcm {
            data: mapped,
            digest,
        }))
    }
    pub fn read(mut source: impl Read, format: PcmFormat, bytes: usize) -> Result<Self> {
        let stride = if format == PcmFormat::F32 { 4 } else { 2 };
        let count = bytes / stride;
        // A game (e.g. in an Android sandbox) may have no writable system temp
        // directory. Web builds also keep PCM in linear memory.
        let mut file = if !cfg!(target_family = "wasm") && count >= PAGE_THRESHOLD / 4 {
            tempfile::tempfile().ok()
        } else {
            None
        };
        let mut memory = Vec::new();
        if file.is_none() {
            memory.try_reserve_exact(count)?;
        }
        let mut block = vec![0; 64 << 10];
        let mut values = Vec::with_capacity(block.len() / stride);
        let mut digest = Sha256::new();
        let mut remaining = bytes;
        while remaining > 0 {
            let n = remaining.min(block.len());
            source.read_exact(&mut block[..n])?;
            values.clear();
            match format {
                PcmFormat::I16 => values.extend(
                    block[..n]
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.),
                ),
                PcmFormat::F32 => values.extend(
                    block[..n]
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|b| f32::from_le_bytes(*b)),
                ),
            }
            ensure!(values.iter().all(|v| v.is_finite()), "잘못된 샘플 값");
            if let Some(f) = &mut file {
                digest.update(bytemuck::cast_slice(&values));
                f.write_all(bytemuck::cast_slice(&values))?
            } else {
                memory.extend_from_slice(&values);
            }
            remaining -= n;
        }
        ensure!(source.read(&mut block[..1])? == 0, "샘플 길이 불일치");
        match file {
            Some(f) => Self::map(f, digest.finalize().into()),
            None => Ok(Self::Memory(memory)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_large_audio_in_blocks_without_changing_pcm() {
        let values = vec![0.234567f32; PAGE_THRESHOLD / 4];
        let data = values
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<_>>();
        let pcm = Pcm::read(&data[..], PcmFormat::F32, data.len()).unwrap();
        if cfg!(target_family = "wasm") {
            assert!(matches!(pcm, Pcm::Memory(_)));
        } else if tempfile::tempfile().is_ok() {
            assert!(matches!(pcm, Pcm::Mapped(_)));
        }
        assert_eq!(&*pcm, &values);
    }
}
