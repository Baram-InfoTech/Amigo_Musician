//! AMM과 AMI의 공통 ZIP 컨테이너. 매니페스트와 음원별 압축 방식을 함께 관리한다.
#[path = "bank/flac.rs"]
mod flac;
use crate::project::{PcmFormat, Sample};
use anyhow::{Context, Result, ensure};
pub use flac::write_flac;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::HashMap,
    io::{BufReader, BufWriter, Read, Seek, Write},
    path::Path,
    sync::Arc,
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

/// 제품 버전과 독립적으로 관리하는 AMM·AMI 공개 규격 번호.
pub const FORMAT_VERSION: u32 = 1;

pub const UPDATE_MESSAGE: &str = "새 버전의 파일입니다. 앱을 업데이트해 주세요.";

/// 상위 규격은 잘못된 파일이나 누락된 외부 AMI와 구분하여 UI까지 전달한다.
#[derive(Debug, Clone, Copy)]
pub struct NewerFormat {
    pub format: &'static str,
    pub version: u64,
    pub supported: u32,
}

impl NewerFormat {
    pub fn check(format: &'static str, version: u64, supported: u32) -> Result<()> {
        if version > u64::from(supported) {
            return Err(Self {
                format,
                version,
                supported,
            }
            .into());
        }
        Ok(())
    }
}

impl std::fmt::Display for NewerFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{UPDATE_MESSAGE} · {} v{} > v{}",
            self.format, self.version, self.supported
        )
    }
}

impl std::error::Error for NewerFormat {}

pub fn read_version<'de, D: serde::Deserializer<'de>>(reader: D) -> Result<u32, D::Error> {
    match u32::deserialize(reader)? {
        FORMAT_VERSION => Ok(FORMAT_VERSION),
        version => Err(serde::de::Error::custom(format!(
            "지원하지 않는 파일 버전 {version}"
        ))),
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Codec {
    Flac,
    Zstd,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct StorageFields {
    codec: Codec,
    frames: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pcm_ref: Option<usize>,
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

#[derive(Clone, Copy)]
pub(crate) struct Location {
    pub owner: usize,
    descriptor: (Codec, u64),
}

impl Location {
    pub fn read(self, zip: &mut ZipArchive<impl Read + Seek>, sample: &mut Sample) -> Result<()> {
        read_stored_sample(zip, self.owner, sample, self.descriptor)
    }
}

// 참조는 앞쪽의 실제 멤버로 한 번만 연결한다. AMI의 일부 악기만 가져올 때도
// 선택되지 않은 원본의 위치를 바로 찾을 수 있고 순환·다단 참조가 생기지 않는다.
pub(crate) fn sample_table(entries: Vec<DiskSample>) -> Result<(Vec<Sample>, Vec<Location>)> {
    let mut samples: Vec<Sample> = Vec::with_capacity(entries.len());
    let mut locations: Vec<Location> = Vec::with_capacity(entries.len());
    for DiskSample { sample, storage } in entries {
        let descriptor = storage.descriptor(&sample)?;
        let owner = storage.pcm_ref.unwrap_or(samples.len());
        if storage.pcm_ref.is_some() {
            let original = samples.get(owner).context("잘못된 PCM 참조")?;
            ensure!(
                locations[owner].owner == owner
                    && locations[owner].descriptor == descriptor
                    && original.format == sample.format
                    && original.rate == sample.rate
                    && original.channels == sample.channels,
                "PCM 참조와 원본의 형식이 다릅니다"
            );
        }
        locations.push(Location { owner, descriptor });
        samples.push(sample);
    }
    Ok((samples, locations))
}

// 코덱과 참조 번호만 따로 계산한다. 음표와 패치는 원래 구조체에서 바로 ZIP으로
// 직렬화해 악보 전체 크기에 비례하는 중간 JSON 트리를 만들지 않는다.
pub(crate) fn save_with_codecs<'a, T: Serialize>(
    path: &Path,
    name: &str,
    samples: &'a [Sample],
    manifest: impl FnOnce(Vec<DiskSample<&'a Sample>>) -> Result<T>,
) -> Result<()> {
    let mut entries = Vec::with_capacity(samples.len());
    // PCM 본문만 공유한다. 출처, 패치 참조, 편집 기록의 논리 인덱스는 건드리지 않는다.
    // 길이가 유일하면 본문 해시를 아예 생략하고 후보는 빌린 바이트 전체로 비교한다.
    // 따라서 해시가 충돌하거나 +0과 -0이 섞여도 다른 PCM을 합치지 않는다.
    let shape = |s: &Sample| (s.rate, s.channels, s.bytes_per_value(), s.pcm.len());
    let mut counts = HashMap::new();
    for s in samples {
        *counts.entry(shape(s)).or_insert(0usize) += 1;
    }
    let mut owners = HashMap::new();
    let mut unique = Vec::new();
    let mut precision = Vec::with_capacity(samples.len());
    for (index, sample) in samples.iter().enumerate() {
        let key = shape(sample);
        let owner = if counts[&key] > 1 {
            let bytes = bytemuck::cast_slice::<f32, u8>(&sample.pcm);
            *owners.entry((key, bytes)).or_insert(index)
        } else {
            index
        };
        if owner == index {
            unique.push(index);
            precision.push(flac::precision(sample));
        } else {
            precision.push(precision[owner]);
        }
        entries.push(DiskSample {
            sample,
            storage: StorageFields {
                frames: sample.frames() as u64,
                codec: if precision[index].is_some() {
                    Codec::Flac
                } else {
                    Codec::Zstd
                },
                pcm_ref: (owner != index).then_some(owner),
            },
        });
    }
    let manifest = manifest(entries)?;
    write_archive(
        path,
        name,
        &manifest,
        unique.into_iter().map(|i| (i, &samples[i])),
        |i, s| precision[i].map(|bits| flac::encode(s, bits)).transpose(),
    )
}

pub fn save<T: Serialize>(path: &Path, manifest: &str, data: &T, samples: &[Sample]) -> Result<()> {
    if manifest == "song.json" {
        // 외부 호출자가 임의의 매니페스트를 넘기는 공개 API도 유지한다.
        return save_with_codecs(path, manifest, samples, |entries| {
            let mut value = serde_json::to_value(data)?;
            value["version"] = FORMAT_VERSION.into();
            for (i, entry) in entries.iter().enumerate() {
                let item = &mut value["samples"][i];
                item["frames"] = entry.storage.frames.into();
                item["codec"] = serde_json::to_value(entry.storage.codec)?;
                if let Some(owner) = entry.storage.pcm_ref {
                    item["pcm_ref"] = owner.into();
                }
            }
            Ok(value)
        });
    }
    save_encoded(path, manifest, data, samples, |_, _| Ok(None))
}

pub fn save_encoded<T: Serialize>(
    path: &Path,
    manifest: &str,
    data: &T,
    samples: &[Sample],
    encode: impl FnMut(usize, &Sample) -> Result<Option<Vec<u8>>>,
) -> Result<()> {
    write_archive(path, manifest, data, samples.iter().enumerate(), encode)
}

fn write_archive<'a, T: Serialize>(
    path: &Path,
    manifest: &str,
    data: &T,
    samples: impl ExactSizeIterator<Item = (usize, &'a Sample)>,
    mut encode: impl FnMut(usize, &Sample) -> Result<Option<Vec<u8>>>,
) -> Result<()> {
    let has_samples = samples.len() > 0;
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
        for (i, sample) in crate::progress::items(samples) {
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
        if has_samples {
            zip.start_file("licenses/FluidR3.txt", options)?;
            zip.write_all(include_bytes!("../assets/FluidR3-LICENSE.txt"))?;
        }
        zip.finish()?;
    }
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}

#[derive(Serialize, Deserialize)]
pub(crate) struct DiskSample<S = Sample> {
    #[serde(flatten)]
    pub(crate) sample: S,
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
    let (mut samples, locations) = sample_table(samples)?;
    for (i, location) in crate::progress::items(locations.into_iter().enumerate()) {
        if i == location.owner {
            location.read(zip, &mut samples[i])?;
        } else {
            samples[i].pcm = samples[location.owner].pcm.clone();
        }
    }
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
    let result = read_body(zip, manifest);
    // 새 규격에서 본문 구조가 바뀌면 version을 만나기 전에 역직렬화가 실패할 수 있다.
    // 정상 경로의 이중 파싱을 피하고 오류가 났을 때만 루트 번호를 독립적으로 읽는다.
    if result.as_ref().is_err_and(|e| {
        e.downcast_ref::<serde_json::Error>()
            .is_some_and(serde_json::Error::is_data)
    }) && let Ok(header) = read_body::<VersionHeader>(zip, manifest)
    {
        let kind = if manifest == "instruments.json" {
            "AMI"
        } else {
            "AMM"
        };
        NewerFormat::check(kind, header.version, FORMAT_VERSION)?;
    }
    result
}

// 구조체의 기본 역직렬화는 [2] 같은 배열도 허용한다. 루트 객체에 명시된
// 번호만 인정하고 나머지 본문은 큰 메모리 할당 없이 건너뛴다.
struct VersionHeader {
    version: u64,
}
impl<'de> Deserialize<'de> for VersionHeader {
    fn deserialize<D: serde::Deserializer<'de>>(reader: D) -> Result<Self, D::Error> {
        struct Root;
        impl<'de> serde::de::Visitor<'de> for Root {
            type Value = VersionHeader;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("manifest object")
            }
            fn visit_map<M: serde::de::MapAccess<'de>>(
                self,
                map: M,
            ) -> Result<Self::Value, M::Error> {
                #[derive(Deserialize)]
                struct Header {
                    version: u64,
                }
                let header =
                    Header::deserialize(serde::de::value::MapAccessDeserializer::new(map))?;
                Ok(VersionHeader {
                    version: header.version,
                })
            }
        }
        reader.deserialize_map(Root)
    }
}

fn read_body<T: DeserializeOwned>(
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
    fn streamed_song_preserves_manifest_and_sample_fields() -> Result<()> {
        use crate::project::{Action, Control, Note};
        let dir = tempfile::tempdir()?;
        let mut p = Project::studio();
        p.tracker_end = Some(12.);
        p.controls.push(Control {
            beat: 1.,
            action: Action::Tempo(93.),
        });
        p.song_info.initial_controls.push(Action::Tempo(112.));
        p.tracks[0].notes.push(Note {
            at: 0.2,
            len: 0.75,
            strength: 0.7,
            key: 66,
            patch: None,
            articulation: None,
            pitch_curve: None,
        });
        p.details = serde_json::json!({"source": "왕복 검사"});
        p.samples.push(p.samples[0].clone());
        p.samples.last_mut().unwrap().source = "다른 출처".into();
        let path = dir.path().join("streamed.amm");
        p.save(&path)?;
        let restored = Project::open(&path)?;
        assert_eq!(serde_json::to_value(&p)?, serde_json::to_value(restored)?);
        let mut zip = ZipArchive::new(std::fs::File::open(&path)?)?;
        let mut disk: serde_json::Value = read_manifest(&mut zip, "song.json")?;
        for sample in disk["samples"].as_array_mut().unwrap() {
            for key in ["frames", "codec", "pcm_ref"] {
                sample.as_object_mut().unwrap().remove(key);
            }
        }
        assert_eq!(
            disk,
            serde_json::from_slice::<serde_json::Value>(&serde_json::to_vec(&p)?)?
        );
        Ok(())
    }

    #[test]
    fn rejects_forward_chained_and_mismatched_pcm_refs() {
        use serde_json::json;
        let sample = json!({"rate":48000,"channels":1,"format":"F32","frames":8,"codec":"flac"});
        let parse = |values| sample_table(serde_json::from_value(values).unwrap());
        for change in [
            json!({"pcm_ref":1}),
            json!({"pcm_ref":2}),
            json!({"rate":24000}),
            json!({"format":"I16"}),
            json!({"channels":2,"frames":4}),
            json!({"frames":7}),
            json!({"codec":"zstd"}),
        ] {
            let mut alias = sample.clone();
            alias["pcm_ref"] = 0.into();
            alias
                .as_object_mut()
                .unwrap()
                .extend(change.as_object().unwrap().clone());
            assert!(parse(json!([sample, alias])).is_err());
        }
        let mut alias = sample.clone();
        alias["pcm_ref"] = 0.into();
        let mut chain = sample.clone();
        chain["pcm_ref"] = 1.into();
        assert!(parse(json!([sample, alias, chain])).is_err());
    }

    #[test]
    fn lossless_aliases_preserve_float_bits_and_sample_identity() -> Result<()> {
        let mut p = Project::empty();
        for (rate, channels, v) in [
            (44100, 1, -0.),
            (44100, 1, -0.),
            (44100, 1, 0.),
            (48000, 1, -0.),
            (44100, 2, -0.),
        ] {
            p.samples.push(Sample {
                rate,
                channels,
                format: PcmFormat::F32,
                source: format!("wave {}", p.samples.len()),
                pcm: Arc::new(Pcm::from_values(vec![v, 1., 0., 0.])),
            });
        }
        let dir = tempfile::tempdir()?;
        let patch = p.add_sample_patch("float", 0, 60, crate::project::Family::Keys);
        p.track("test", patch);
        let path = dir.path().join("float.amm");
        p.save(&path)?;
        let mut zip = ZipArchive::new(std::fs::File::open(&path)?)?;
        let manifest: serde_json::Value = read_manifest(&mut zip, "song.json")?;
        assert_eq!(manifest["samples"][1]["pcm_ref"], 0);
        assert!(zip.by_name("samples/1.pcm").is_err());
        for i in [0, 2, 3, 4] {
            zip.by_name(&format!("samples/{i}.pcm"))?;
        }
        let restored = Project::open(&path)?;
        assert!(Arc::ptr_eq(
            &restored.samples[0].pcm,
            &restored.samples[1].pcm
        ));
        for (a, b) in p.samples.iter().zip(&restored.samples) {
            assert_eq!(a.source, b.source);
            assert_eq!(
                bytemuck::cast_slice::<f32, u8>(&a.pcm),
                bytemuck::cast_slice::<f32, u8>(&b.pcm)
            );
        }
        Ok(())
    }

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
