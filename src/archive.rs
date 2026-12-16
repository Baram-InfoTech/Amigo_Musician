//! AMM과 AMI의 공통 ZIP 컨테이너. 매니페스트와 음원별 압축 방식을 함께 관리한다.
#[path = "bank/flac.rs"]
mod flac;
use crate::project::{PcmFormat, Sample};
use anyhow::{Context, Result, ensure};
pub use flac::write_flac;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    io::{BufReader, BufWriter, Read, Seek, Write},
    path::Path,
    sync::Arc,
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

/// 제품 버전과 독립적으로 관리하는 AMM·AMI 공개 규격 번호.
pub const FORMAT_VERSION: u32 = 1;

pub fn read_version<'de, D: serde::Deserializer<'de>>(reader: D) -> Result<u32, D::Error> {
    match u32::deserialize(reader)? {
        FORMAT_VERSION => Ok(FORMAT_VERSION),
        version => Err(serde::de::Error::custom(format!(
            "지원하지 않는 파일 버전 {version}"
        ))),
    }
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Codec {
    Flac,
    Zstd,
}

#[derive(Deserialize)]
pub(crate) struct StorageFields {
    codec: Codec,
    frames: u64,
}

impl StorageFields {
    pub(crate) fn descriptor(&self, sample: &Sample) -> Result<(Codec, u64)> {
        ensure!(
            sample.rate > 0 && (1..=32).contains(&sample.channels),
            "잘못된 샘플"
        );
        let size = self
            .frames
            .checked_mul(u64::from(sample.channels) * sample.bytes_per_value() as u64)
            .context("샘플 크기 초과")?;
        Ok((self.codec, size))
    }
}

pub(crate) fn save_with_codecs<T: Serialize>(
    path: &Path,
    name: &str,
    data: &T,
    samples: &[Sample],
) -> Result<()> {
    let mut manifest = serde_json::to_value(data)?;
    manifest["version"] = FORMAT_VERSION.into();
    let precision: Vec<_> = samples.iter().map(flac::precision).collect();
    for (index, sample) in samples.iter().enumerate() {
        let entry = &mut manifest["samples"][index];
        entry["frames"] = sample.frames().into();
        entry["codec"] = if precision[index].is_some() {
            "flac"
        } else {
            "zstd"
        }
        .into();
    }
    save_encoded(path, name, &manifest, samples, |i, s| {
        precision[i].map(|bits| flac::encode(s, bits)).transpose()
    })
}

pub fn save<T: Serialize>(path: &Path, manifest: &str, data: &T, samples: &[Sample]) -> Result<()> {
    if manifest == "song.json" {
        return save_with_codecs(path, manifest, data, samples);
    }
    save_encoded(path, manifest, data, samples, |_, _| Ok(None))
}

pub fn save_encoded<T: Serialize>(
    path: &Path,
    manifest: &str,
    data: &T,
    samples: &[Sample],
    mut encode: impl FnMut(usize, &Sample) -> Result<Option<Vec<u8>>>,
) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    {
        let mut zip = ZipWriter::new(tmp.as_file_mut());
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Zstd);
        zip.start_file(manifest, options.large_file(true))?;
        {
            let mut writer = BufWriter::new(&mut zip);
            serde_json::to_writer(&mut writer, data)?;
            writer.flush()?;
        }
        let mut bytes = Vec::with_capacity(32768 * 4);
        for (i, sample) in crate::progress::items(samples.iter().enumerate()) {
            if let Some(flac) = encode(i, sample)? {
                zip.start_file(
                    format!("samples/{i}.flac"),
                    SimpleFileOptions::default()
                        .compression_method(CompressionMethod::Stored)
                        .large_file(flac.len() as u64 >= u32::MAX as u64),
                )?;
                zip.write_all(&flac)?;
                continue;
            }
            zip.start_file(format!("samples/{i}.pcm"), options.large_file(true))?;
            for chunk in sample.pcm.chunks(32768) {
                ensure!(chunk.iter().all(|v| v.is_finite()), "잘못된 샘플 값");
                bytes.clear();
                match sample.format {
                    PcmFormat::I16 => bytes.extend(
                        chunk
                            .iter()
                            .flat_map(|x| ((x * 32768.).round() as i16).to_le_bytes()),
                    ),
                    // 규격의 바이트 순서와 CPU가 같으면 원본 버퍼를 그대로 압축한다.
                    #[cfg(target_endian = "little")]
                    PcmFormat::F32 => {
                        zip.write_all(bytemuck::cast_slice(chunk))?;
                        continue;
                    }
                    #[cfg(target_endian = "big")]
                    PcmFormat::F32 => bytes.extend(chunk.iter().flat_map(|x| x.to_le_bytes())),
                };
                zip.write_all(&bytes)?;
            }
        }
        if !samples.is_empty() {
            zip.start_file("licenses/FluidR3.txt", options)?;
            zip.write_all(include_bytes!("../assets/FluidR3-LICENSE.txt"))?;
        }
        zip.finish()?;
    }
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}

#[derive(Deserialize)]
pub(crate) struct DiskSample {
    #[serde(flatten)]
    pub(crate) sample: Sample,
    #[serde(flatten)]
    pub(crate) storage: StorageFields,
}

/// AMI와 같은 방식으로 샘플 메타데이터를 읽는다. 음표가 많은 곡에서 코덱 목록을
/// 얻기 위해 악보 전체를 다시 압축 해제하거나 JSON 트리를 복제하지 않는다.
pub(crate) fn read_project(
    zip: &mut ZipArchive<impl Read + Seek>,
) -> Result<crate::project::Project> {
    use crate::project::{Project, ProjectData};
    let ProjectData {
        version,
        title,
        song_info,
        bpm,
        tracker_end,
        mute_all_channels,
        samples,
        patches,
        tracks,
        controls,
        details,
        linked_banks,
    } = read_manifest::<ProjectData<DiskSample>>(zip, "song.json")?;
    let mut decoded = Vec::with_capacity(samples.len());
    for (
        i,
        DiskSample {
            mut sample,
            storage,
        },
    ) in crate::progress::items(samples.into_iter().enumerate())
    {
        let descriptor = storage.descriptor(&sample)?;
        read_stored_sample(zip, i, &mut sample, descriptor)?;
        decoded.push(sample);
    }
    let samples = decoded;
    let project = Project {
        version,
        title,
        song_info,
        bpm,
        tracker_end,
        mute_all_channels,
        samples,
        patches,
        tracks,
        controls,
        details,
        linked_banks,
    };
    project.validate()?;
    Ok(project)
}

pub fn read_manifest<T: DeserializeOwned>(
    zip: &mut ZipArchive<impl Read + Seek>,
    manifest: &str,
) -> Result<T> {
    let entry = zip.by_name(manifest)?;
    ensure!(
        entry.compression() == CompressionMethod::Zstd,
        "목록 압축은 Zstandard여야 합니다"
    );
    // 작은 목록은 연속 메모리에서 파싱하고, 큰 목록은 스트리밍해 임시 메모리를 제한한다.
    const BUFFER_LIMIT: u64 = 32 * 1024 * 1024;
    let size = entry.size();
    if size > BUFFER_LIMIT {
        return Ok(serde_json::from_reader(BufReader::new(entry))?);
    }
    let mut bytes = Vec::with_capacity(size as usize);
    entry.take(size + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 == size, "목록 크기 불일치");
    Ok(serde_json::from_slice(&bytes)?)
}

pub(crate) fn read_stored_sample(
    zip: &mut ZipArchive<impl Read + Seek>,
    index: usize,
    sample: &mut Sample,
    storage: (Codec, u64),
) -> Result<()> {
    ensure!(
        sample.rate > 0 && (1..=32).contains(&sample.channels),
        "잘못된 샘플"
    );
    match storage {
        (Codec::Flac, size) => {
            let mut entry = zip.by_name(&format!("samples/{index}.flac"))?;
            ensure!(
                entry.compression() == zip::CompressionMethod::Stored,
                "잘못된 FLAC 멤버"
            );
            let mut input = Vec::new();
            entry.read_to_end(&mut input)?;
            let values = flac::decode(
                &input,
                sample,
                usize::try_from(size / sample.bytes_per_value() as u64)?,
            )?;
            sample.pcm = Arc::new(crate::project::Pcm::from_values(values));
            Ok(())
        }
        (Codec::Zstd, size) => {
            let entry = zip.by_name(&format!("samples/{index}.pcm"))?;
            ensure!(
                entry.compression() == CompressionMethod::Zstd && entry.size() == size,
                "잘못된 PCM 압축 또는 길이"
            );
            sample.pcm = Arc::new(crate::pcm::Pcm::read(
                entry,
                sample.format,
                size.try_into()?,
            )?);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{Pcm, Project};

    #[test]
    fn precision_uses_the_smallest_lossless_grid() {
        let mut sample = Sample::from_i16(44100, vec![0]);
        sample.format = PcmFormat::F32;
        for (value, expected) in [
            (-1.0, Some(16)),
            (0.0, Some(16)),
            (1.0 / 32768., Some(16)),
            (-1.0 / 8388608., Some(24)),
            (1.0 / 2147483648., Some(32)),
            (1.0 / 4294967296., None),
            (-0.0, None),
            (1.0, None),
            (f32::NAN, None),
            (f32::INFINITY, None),
        ] {
            sample.pcm = Arc::new(Pcm::from_values(vec![0., value, 0.5]));
            assert_eq!(flac::precision(&sample), expected, "{value}");
        }
    }

    #[test]
    fn embedded_song_selects_codec_per_sample_and_restores_float_bits() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mixed.amm");
        let mut project = Project::studio();
        let mut exact = Sample::from_i16(44100, vec![0, 1, -1]);
        exact.format = PcmFormat::F32;
        exact.pcm = Arc::new(Pcm::from_values(vec![0., 1. / 8388608., -0.5]));
        let mut raw = exact.clone();
        raw.pcm = Arc::new(Pcm::from_values(vec![-0., f32::from_bits(1), 1.]));
        let i = project.samples.len();
        project.samples.extend([exact, raw]);
        project.save(&path).unwrap();
        let mut zip = ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let manifest: serde_json::Value = read_manifest(&mut zip, "song.json").unwrap();
        assert_eq!(manifest["version"], 1);
        for (index, codec) in [(i, "flac"), (i + 1, "zstd")] {
            assert_eq!(manifest["samples"][index]["codec"], codec);
            assert_eq!(manifest["samples"][index]["frames"], 3);
        }
        let decoded = Project::open(&path).unwrap();
        for (a, b) in project.samples[i..].iter().zip(&decoded.samples[i..]) {
            assert_eq!(a.pcm.len(), b.pcm.len());
            assert!(
                a.pcm
                    .iter()
                    .zip(b.pcm.iter())
                    .all(|(x, y)| x.to_bits() == y.to_bits())
            );
        }
    }
}
