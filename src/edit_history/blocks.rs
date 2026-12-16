//! 열린 AMR과 임시 파일의 압축 프레임을 같은 주소 체계로 읽는다.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, VecDeque},
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    sync::{Arc, Mutex, OnceLock, mpsc},
};

pub(super) const BLOCK_BYTES: usize = 1024 * 1024;
pub(super) const BLOCK_EDITS: usize = 256;
pub(super) const CACHE_BYTES: usize = 32 * BLOCK_BYTES;
pub(super) type SharedFile = Arc<Mutex<File>>;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct Span {
    pub block: usize,
    pub start: usize,
    pub len: usize,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct Extent {
    pub digest: [u8; 32],
    pub offset: u64,
    pub compressed: u64,
    pub raw: usize,
}

#[derive(Clone)]
pub(super) struct OnDisk {
    pub file: SharedFile,
    pub extent: Extent,
}
impl OnDisk {
    fn decode(&self) -> Result<Arc<[u8]>> {
        let mut file = self
            .file
            .lock()
            .map_err(|_| anyhow::anyhow!("AMR 파일 잠금 오류"))?;
        file.seek(SeekFrom::Start(self.extent.offset))?;
        let limited = (&mut *file).take(self.extent.compressed);
        let mut reader = zstd::stream::read::Decoder::new(limited)?
            .take((self.extent.raw as u64).saturating_add(1));
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes)?;
        ensure!(bytes.len() == self.extent.raw, "잘못된 AMR 블록 길이");
        ensure!(
            <[u8; 32]>::from(Sha256::digest(&bytes)) == self.extent.digest,
            "AMR 블록 검증 실패"
        );
        Ok(bytes.into())
    }
    pub fn copy_to(&self, out: &mut File) -> Result<Extent> {
        let mut file = self
            .file
            .lock()
            .map_err(|_| anyhow::anyhow!("AMR 파일 잠금 오류"))?;
        file.seek(SeekFrom::Start(self.extent.offset))?;
        let offset = out.stream_position()?;
        let written = std::io::copy(&mut (&mut *file).take(self.extent.compressed), out)?;
        ensure!(
            written == self.extent.compressed,
            "AMR 블록을 끝까지 읽을 수 없습니다"
        );
        Ok(Extent {
            offset,
            ..self.extent
        })
    }
}
fn encode(raw: &[u8], out: &mut File) -> Result<Extent> {
    let offset = out.stream_position()?;
    let mut enc = zstd::stream::write::Encoder::new(&mut *out, 3)?;
    enc.include_checksum(true)?;
    enc.write_all(raw)?;
    enc.finish()?;
    Ok(Extent {
        offset,
        compressed: out.stream_position()? - offset,
        raw: raw.len(),
        digest: Sha256::digest(raw).into(),
    })
}

type Receipt = Arc<OnceLock<Result<OnDisk, String>>>;
type Job = (Arc<[u8]>, Receipt);
struct Writer {
    tx: mpsc::SyncSender<Job>,
}
impl Writer {
    fn start() -> Result<Self> {
        let (tx, rx) = mpsc::sync_channel::<Job>(2);
        let spool = Arc::new(Mutex::new(tempfile::tempfile()?));
        std::thread::Builder::new()
            .name("amr-spool".into())
            .spawn(move || {
                for (raw, receipt) in rx {
                    let result = (|| -> Result<OnDisk> {
                        let mut f = spool
                            .lock()
                            .map_err(|_| anyhow::anyhow!("임시 파일 잠금 오류"))?;
                        f.seek(SeekFrom::End(0))?;
                        let extent = encode(&raw, &mut f)?;
                        Ok(OnDisk {
                            file: spool.clone(),
                            extent,
                        })
                    })();
                    receipt.set(result.map_err(|e| e.to_string())).ok();
                }
            })?;
        Ok(Self { tx })
    }
}

// 기록 성공이 확인된 후에만 원본 바이트를 캐시에서 제거한다.
#[derive(Clone)]
pub(super) enum Frame {
    Disk(OnDisk),
    Writing { raw: Arc<[u8]>, receipt: Receipt },
}
impl Frame {
    pub fn digest(&self) -> [u8; 32] {
        match self {
            Self::Disk(b) => b.extent.digest,
            Self::Writing { raw, receipt } => receipt
                .wait()
                .as_ref()
                .map(|b| b.extent.digest)
                .unwrap_or_else(|_| Sha256::digest(raw).into()),
        }
    }
    pub fn persist(&self, out: &mut File) -> Result<Extent> {
        match self {
            Self::Disk(b) => b.copy_to(out),
            Self::Writing { raw, receipt } => match receipt.get() {
                Some(Ok(b)) => b.copy_to(out),
                _ => encode(raw, out),
            },
        }
    }
    pub fn size(&self) -> usize {
        match self {
            Self::Disk(b) => b.extent.raw,
            Self::Writing { raw, .. } => raw.len(),
        }
    }
}

pub(super) struct Blocks {
    frames: Vec<Frame>,
    // 활성 블록과 가장 최근 읽은 프레임. 색인이나 현재 악보의 메모리와 별도로 계산한다.
    active: Vec<u8>,
    edits: usize,
    cache: HashMap<usize, Arc<[u8]>>,
    order: VecDeque<usize>,
    pub cached: usize,
    pending: VecDeque<usize>,
    writer: Option<Writer>,
    pub warning: Option<String>,
    budget: usize,
    #[cfg(test)]
    pub reads: usize,
}
impl Default for Blocks {
    fn default() -> Self {
        Self::from_disk(Vec::new())
    }
}
impl Blocks {
    pub fn from_disk(frames: Vec<Frame>) -> Self {
        let pending = frames
            .iter()
            .enumerate()
            .filter_map(|(i, f)| matches!(f, Frame::Writing { .. }).then_some(i))
            .collect();
        Self {
            frames,
            active: Vec::new(),
            edits: 0,
            cache: HashMap::new(),
            order: VecDeque::new(),
            cached: 0,
            pending,
            writer: None,
            warning: None,
            budget: CACHE_BYTES,
            #[cfg(test)]
            reads: 0,
        }
    }
    fn cache(&mut self, id: usize, raw: Arc<[u8]>) {
        if let Some(old) = self.cache.remove(&id) {
            self.cached -= old.len();
            self.order.retain(|&i| i != id);
        }
        self.cached += raw.len();
        self.cache.insert(id, raw);
        self.order.push_back(id);
        self.trim();
    }
    fn trim(&mut self) {
        while self.cached.saturating_add(self.active.capacity()) > self.budget {
            let Some(id) = self.order.pop_front() else {
                break;
            };
            if let Some(old) = self.cache.remove(&id) {
                self.cached -= old.len();
            }
        }
    }
    pub fn poll(&mut self) {
        while let Some(&id) = self.pending.front() {
            let Frame::Writing { receipt, .. } = &self.frames[id] else {
                unreachable!()
            };
            match receipt.get() {
                None => break,
                Some(Ok(blob)) => self.frames[id] = Frame::Disk(blob.clone()),
                Some(Err(e)) => self.warning = Some(e.clone()),
            }
            self.pending.pop_front();
        }
    }
    fn submit(&mut self, bytes: Vec<u8>) -> usize {
        self.poll();
        let raw: Arc<[u8]> = bytes.into();
        let id = self.frames.len();
        let receipt = Receipt::default();
        let write = (|| -> Result<()> {
            if self.writer.is_none() {
                self.writer = Some(Writer::start()?);
            }
            self.writer
                .as_ref()
                .unwrap()
                .tx
                .send((raw.clone(), receipt.clone()))
                .context("임시 기록 작업 중단")?;
            Ok(())
        })();
        if let Err(error) = write {
            receipt.set(Err(error.to_string())).ok();
        }
        self.frames.push(Frame::Writing {
            raw: raw.clone(),
            receipt,
        });
        self.pending.push_back(id);
        self.cache(id, raw);
        id
    }
    pub fn seal(&mut self) {
        if self.active.is_empty() {
            return;
        }
        let bytes = std::mem::take(&mut self.active);
        self.submit(bytes);
        self.edits = 0;
    }
    pub fn push(&mut self, bytes: &[u8]) -> Span {
        if self.active.len().saturating_add(bytes.len()) > BLOCK_BYTES {
            self.seal();
        }
        let span = Span {
            block: self.frames.len(),
            start: self.active.len(),
            len: bytes.len(),
        };
        self.active.extend_from_slice(bytes);
        self.edits += 1;
        self.trim();
        if self.edits >= BLOCK_EDITS || self.active.len() >= BLOCK_BYTES {
            self.seal();
        }
        span
    }
    pub fn checkpoint(&mut self, score: &super::Score) -> usize {
        self.seal();
        self.submit(serde_json::to_vec(score).expect("유효한 악보 체크포인트"))
    }
    pub fn snapshot(&mut self) -> Vec<Frame> {
        self.seal();
        self.poll();
        self.frames.clone()
    }
    pub fn read<T: serde::de::DeserializeOwned>(&mut self, span: Span) -> Result<T> {
        self.poll();
        let end = span.start.checked_add(span.len).context("블록 위치 초과")?;
        if span.block == self.frames.len() {
            return Ok(serde_json::from_slice(
                self.active
                    .get(span.start..end)
                    .context("활성 블록 범위 오류")?,
            )?);
        }
        let raw = if let Some(raw) = self.cache.get(&span.block) {
            self.order.retain(|&i| i != span.block);
            self.order.push_back(span.block);
            raw.clone()
        } else {
            let frame = self.frames.get(span.block).context("AMR 블록 없음")?;
            let raw = match frame {
                Frame::Writing { raw, .. } => raw.clone(),
                Frame::Disk(b) => {
                    #[cfg(test)]
                    {
                        self.reads += 1;
                    }
                    b.decode()?
                }
            };
            self.cache(span.block, raw.clone());
            raw
        };
        Ok(serde_json::from_slice(
            raw.get(span.start..end).context("AMR 블록 범위 오류")?,
        )?)
    }
    pub fn score(&mut self, block: usize) -> Result<super::Score> {
        let len = self.frames.get(block).context("체크포인트 없음")?.size();
        self.read(Span {
            block,
            start: 0,
            len,
        })
    }
    #[cfg(test)]
    pub fn limit(&mut self, bytes: usize) {
        self.budget = bytes;
        self.trim();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_worker_retains_dirty_bytes_after_eviction_and_can_still_export() -> Result<()> {
        let mut blocks = Blocks::default();
        let (tx, rx) = mpsc::sync_channel(1);
        drop(rx);
        blocks.writer = Some(Writer { tx });
        blocks.limit(0);
        let span = blocks.push(b"123");
        let frames = blocks.snapshot();
        assert!(blocks.warning.is_some());
        assert_eq!(blocks.cached, 0);
        assert_eq!(blocks.read::<usize>(span)?, 123);
        let mut file = tempfile::tempfile()?;
        let extent = frames[0].persist(&mut file)?;
        let disk = OnDisk {
            extent,
            file: Arc::new(Mutex::new(file)),
        };
        assert_eq!(&*disk.decode()?, b"123");
        Ok(())
    }
}
