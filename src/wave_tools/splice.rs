//! PCM은 불변이므로 복사 시에는 음원과 범위만 보존한다. 붙일 때만 대상 형식으로 변환한다.
use super::{Operation, Pcm, PcmFormat, Sample};
use anyhow::{Result, ensure};
use std::{borrow::Cow, ops::Range, sync::Arc};

#[derive(Clone)]
pub(crate) struct Clip {
    source: Sample,
    range: Range<usize>,
}

impl Clip {
    pub(super) fn new(source: &Sample, range: Range<usize>) -> Self {
        Self {
            source: source.clone(),
            range,
        }
    }
    pub(super) fn duration_ms(&self) -> f64 {
        self.range.len() as f64 * 1000. / self.source.rate as f64
    }
    pub(super) fn description(&self) -> String {
        format!(
            "{:.1} ms · {} Hz · {} ch",
            self.duration_ms(),
            self.source.rate,
            self.source.channels
        )
    }
    fn convert(&self, target: &Sample) -> Result<Cow<'_, [f32]>> {
        let s = &self.source;
        ensure!(
            self.range.end <= s.frames() && !self.range.is_empty(),
            "복사한 구간이 없습니다."
        );
        let from = s.channels as usize;
        let to = target.channels as usize;
        let section = &s.pcm[self.range.start * from..self.range.end * from];
        let mut data = Cow::Borrowed(section);
        let step = s.rate as f64 / target.rate as f64;
        if s.rate != target.rate {
            let n = ((self.range.len() as f64 / step).round() as usize).max(1);
            data = Cow::Owned(crate::stretch::resample(section, from, step, n, n)?);
        }
        if from == to {
            return Ok(data);
        }
        let mut out = Vec::new();
        out.try_reserve_exact(
            (data.len() / from)
                .checked_mul(to)
                .ok_or_else(|| anyhow::anyhow!("구간이 너무 깁니다."))?,
        )?;
        for frame in data.chunks_exact(from) {
            // 모노는 모든 출력에 복제한다. 채널 수가 줄면 같은 계열의 채널끼리 평균한다.
            for c in 0..to {
                if from <= to {
                    out.push(frame[c % from]);
                } else {
                    let group = frame[c..].iter().step_by(to);
                    out.push(group.clone().sum::<f32>() / group.len() as f32);
                }
            }
        }
        Ok(Cow::Owned(out))
    }
    pub(super) fn paste(&self, target: Sample, start: usize, end: usize) -> Result<Sample> {
        let data = self.convert(&target)?;
        splice(target, start, end, &data)
    }
}

pub(super) fn splice(mut s: Sample, start: usize, end: usize, insert: &[f32]) -> Result<Sample> {
    let ch = s.channels as usize;
    ensure!(
        start <= end && end <= s.frames() && insert.len().is_multiple_of(ch),
        "잘못된 편집 구간입니다."
    );
    let count = s.pcm.len() - (end - start) * ch;
    let mut values = Vec::new();
    values.try_reserve_exact(
        count
            .checked_add(insert.len())
            .ok_or_else(|| anyhow::anyhow!("음원이 너무 깁니다."))?,
    )?;
    values.extend_from_slice(&s.pcm[..start * ch]);
    values.extend_from_slice(insert);
    values.extend_from_slice(&s.pcm[end * ch..]);
    if !insert.is_empty() {
        s.format = PcmFormat::F32;
    }
    s.pcm = Arc::new(Pcm::from_values(values));
    Ok(s)
}

// 잘라낸 부분은 한 점으로 모으고, 교체한 구간 내부는 원래의 상대 위치를 유지한다.
// 정확히 경계에 삽입한 소리도 재생되도록 시작점은 왼쪽, 끝점은 오른쪽에 둔다.
pub(super) fn remap(
    x: usize,
    right: bool,
    start: usize,
    end: usize,
    insert: usize,
    op: Operation,
) -> usize {
    if matches!(op, Operation::Trim) {
        return x.saturating_sub(start).min(end - start);
    }
    if x < start || (x == start && !right) {
        return x;
    }
    if x >= end {
        return x - end + start + insert;
    }
    start
        + (((x - start) as u128 * insert as u128 + ((end - start) / 2) as u128)
            / (end - start) as u128) as usize
}
