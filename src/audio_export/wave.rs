//! 뮤지션과 MCP 미리 듣기가 공유하는 RIFF/WAVE 출력. 렌더가 끝난 뒤 실제 길이를 기록한다.
use super::{Layout, Output};
use anyhow::{Result, ensure};
use std::io::{BufWriter, Seek, Write};

pub(crate) struct Wave<W: Write + Seek> {
    writer: BufWriter<W>,
    output: Output,
}

impl<W: Write + Seek> Wave<W> {
    pub(crate) fn new(file: W, output: Output) -> Result<Self> {
        let mut writer = BufWriter::new(file);
        // WAVE_FORMAT_EXTENSIBLE로 모노 중앙 채널과 후방·측면 채널을 구별한다.
        writer.write_all(&[0; 68])?;
        Ok(Self { writer, output })
    }

    pub(crate) fn floats(&mut self, pcm: &[f32]) -> Result<()> {
        debug_assert_eq!(self.output.bits, 32);
        #[cfg(target_endian = "little")]
        self.writer.write_all(bytemuck::cast_slice(pcm))?;
        #[cfg(target_endian = "big")]
        for &sample in pcm {
            self.writer.write_all(&sample.to_le_bytes())?;
        }
        Ok(())
    }

    pub(super) fn integers(&mut self, pcm: &[i32]) -> Result<()> {
        let bytes = usize::from(self.output.bits / 8);
        for sample in pcm {
            self.writer.write_all(&sample.to_le_bytes()[..bytes])?;
        }
        Ok(())
    }

    pub(crate) fn finish(mut self) -> Result<()> {
        let Output {
            rate, bits, layout, ..
        } = self.output;
        let channels = layout.channels() as u16;
        let stride = channels * (bits / 8);
        let mask: u32 = match layout {
            Layout::Mono => 4,
            Layout::Stereo => 3,
            Layout::Quad => 0x33,
            Layout::Surround51 => 0x3f,
            Layout::Surround71 => 0x63f,
        };
        let w = &mut self.writer;
        let size = u32::try_from(w.stream_position()? - 68)?;
        ensure!(size % u32::from(stride) == 0, "불완전한 WAV 프레임");
        // 홀수 바이트의 모노 24비트 데이터 뒤 패딩은 RIFF 크기에만 포함한다.
        if size % 2 != 0 {
            w.write_all(&[0])?;
        }
        let riff_size = u32::try_from(w.stream_position()? - 8)?;
        w.rewind()?;
        w.write_all(b"RIFF")?;
        w.write_all(&riff_size.to_le_bytes())?;
        w.write_all(b"WAVEfmt ")?;
        w.write_all(&40u32.to_le_bytes())?;
        w.write_all(&0xfffeu16.to_le_bytes())?;
        w.write_all(&channels.to_le_bytes())?;
        w.write_all(&rate.to_le_bytes())?;
        w.write_all(&(rate * u32::from(stride)).to_le_bytes())?;
        w.write_all(&stride.to_le_bytes())?;
        w.write_all(&bits.to_le_bytes())?;
        w.write_all(&22u16.to_le_bytes())?;
        w.write_all(&bits.to_le_bytes())?;
        w.write_all(&mask.to_le_bytes())?;
        // KSDATAFORMAT_SUBTYPE_PCM (1) / IEEE_FLOAT (3)
        let format = if bits == 32 { 3u32 } else { 1u32 };
        w.write_all(&format.to_le_bytes())?;
        w.write_all(&[0, 0, 16, 0, 128, 0, 0, 170, 0, 56, 155, 113])?;
        w.write_all(b"data")?;
        w.write_all(&size.to_le_bytes())?;
        w.flush()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn odd_pcm_has_padding_outside_data_chunk() -> Result<()> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        let mut wav = Wave::new(
            &mut bytes,
            Output {
                layout: Layout::Mono,
                bits: 24,
                rate: 44100,
                ..Default::default()
            },
        )?;
        wav.integers(&[-8388608, 0, 8388607])?;
        wav.finish()?;
        let data = bytes.into_inner();
        assert_eq!(data.len(), 78);
        assert_eq!(&data[4..8], &70u32.to_le_bytes());
        assert_eq!(&data[64..68], &9u32.to_le_bytes());
        let mut reader = hound::WavReader::new(&data[..])?;
        assert_eq!(
            reader.samples::<i32>().collect::<Result<Vec<_>, _>>()?,
            [-8388608, 0, 8388607]
        );
        Ok(())
    }
}
