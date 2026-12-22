//! libFLAC 콜백은 동기 호출이 끝나기 전까지만 Rust 버퍼를 빌린다.
use crate::project::{PcmFormat, Sample};
use anyhow::{Result, ensure};
use libflac_sys::*;
use std::{
    ffi::c_void,
    fs::File,
    io::{Seek, SeekFrom, Write},
    ptr, slice,
};

pub fn precision(s: &Sample) -> Option<u32> {
    if s.frames() == 0 || s.frames() as u64 >= (1u64 << 36) || s.channels > 8 || s.rate > 1_048_575
    {
        return None;
    }
    if s.format == PcmFormat::I16 {
        return Some(16);
    }
    // 32비트 정수로 정확히 왕복하는지 한 번만 훑는다. 2의 거듭제곱으로
    // 스케일하므로 f32의 유효 자릿수는 변하지 않는다. 음의 0은 정수로 보존할 수 없다.
    let mut used = 0u32;
    for &x in s.pcm.iter() {
        if !(-1.0..1.0).contains(&x) || x.to_bits() == (-0.0f32).to_bits() {
            return None;
        }
        let scaled = x * 2147483648.0;
        let n = scaled as i32;
        if n as f32 != scaled {
            return None;
        }
        used |= n as u32;
    }
    Some(if used & 0xffff == 0 {
        16
    } else if used & 0xff == 0 {
        24
    } else {
        32
    })
}

unsafe extern "C" fn encoded(
    _: *const FLAC__StreamEncoder,
    data: *const u8,
    len: usize,
    _: u32,
    _: u32,
    ctx: *mut c_void,
) -> FLAC__StreamEncoderWriteStatus {
    unsafe {
        (&mut *ctx.cast::<Vec<u8>>()).extend_from_slice(slice::from_raw_parts(data, len));
    }
    FLAC__STREAM_ENCODER_WRITE_STATUS_OK
}

pub fn encode(s: &Sample, bits: u32) -> Result<Vec<u8>> {
    ensure!(s.pcm.iter().all(|x| x.is_finite()), "잘못된 샘플 값");
    let mut out = Vec::new();
    unsafe {
        let e = FLAC__stream_encoder_new();
        ensure!(!e.is_null(), "FLAC encoder allocation failed");
        let result = (|| {
            ensure!(
                FLAC__stream_encoder_set_streamable_subset(e, 0) != 0
                    && FLAC__stream_encoder_set_compression_level(e, 8) != 0
                    && FLAC__stream_encoder_set_channels(e, s.channels.into()) != 0
                    && FLAC__stream_encoder_set_sample_rate(e, s.rate) != 0
                    && FLAC__stream_encoder_set_bits_per_sample(e, bits) != 0
                    && FLAC__stream_encoder_set_total_samples_estimate(e, s.frames() as u64) != 0
                    && FLAC__stream_encoder_init_stream(
                        e,
                        Some(encoded),
                        None,
                        None,
                        None,
                        ptr::from_mut(&mut out).cast()
                    ) == FLAC__STREAM_ENCODER_INIT_STATUS_OK,
                "FLAC encoder initialization failed"
            );
            let ch = usize::from(s.channels);
            // 프레임 묶음마다 같은 버퍼를 덮어 쓴다. 변환 배율은 음원 단위로 고정된다.
            let scale = 2f64.powi(bits as i32 - 1);
            let mut ints = Vec::with_capacity((4096 * ch).min(s.pcm.len()));
            for chunk in s.pcm.chunks(4096 * ch) {
                ints.clear();
                ints.extend(chunk.iter().map(|&x| match s.format {
                    PcmFormat::I16 => (x * 32768.).round() as i16 as i32,
                    PcmFormat::F32 => (f64::from(x) * scale) as i32,
                }));
                ensure!(
                    FLAC__stream_encoder_process_interleaved(
                        e,
                        ints.as_ptr(),
                        (chunk.len() / ch) as u32
                    ) != 0,
                    "FLAC encoding failed"
                );
            }
            ensure!(
                FLAC__stream_encoder_finish(e) != 0,
                "FLAC finalization failed"
            );
            Ok(out)
        })();
        FLAC__stream_encoder_delete(e);
        result
    }
}

struct Decode<'a> {
    input: &'a [u8],
    sample: &'a Sample,
    values: Vec<f32>,
    limit: usize,
    failed: bool,
}
unsafe extern "C" fn read(
    _: *const FLAC__StreamDecoder,
    dst: *mut u8,
    len: *mut usize,
    ctx: *mut c_void,
) -> FLAC__StreamDecoderReadStatus {
    unsafe {
        let state = &mut *ctx.cast::<Decode>();
        let n = (*len).min(state.input.len());
        *len = n;
        if n == 0 {
            return FLAC__STREAM_DECODER_READ_STATUS_END_OF_STREAM;
        }
        ptr::copy_nonoverlapping(state.input.as_ptr(), dst, n);
        state.input = &state.input[n..];
    }
    FLAC__STREAM_DECODER_READ_STATUS_CONTINUE
}
unsafe extern "C" fn frame(
    _: *const FLAC__StreamDecoder,
    frame: *const FLAC__Frame,
    channels: *const *const i32,
    ctx: *mut c_void,
) -> FLAC__StreamDecoderWriteStatus {
    unsafe {
        let state = &mut *ctx.cast::<Decode>();
        let h = &(*frame).header;
        let ch = usize::from(state.sample.channels);
        if h.channels as usize != ch
            || h.sample_rate != state.sample.rate
            || !matches!(h.bits_per_sample, 16 | 24 | 32)
            || (state.sample.format == PcmFormat::I16 && h.bits_per_sample != 16)
            || h.blocksize as usize > (state.limit - state.values.len()) / ch
        {
            return FLAC__STREAM_DECODER_WRITE_STATUS_ABORT;
        }
        let planes = slice::from_raw_parts(channels, ch);
        let scale = 2f64.powi(1 - h.bits_per_sample as i32);
        for i in 0..h.blocksize as usize {
            for &plane in planes {
                state.values.push((f64::from(*plane.add(i)) * scale) as f32);
            }
        }
    }
    FLAC__STREAM_DECODER_WRITE_STATUS_CONTINUE
}
unsafe extern "C" fn error(
    _: *const FLAC__StreamDecoder,
    _: FLAC__StreamDecoderErrorStatus,
    ctx: *mut c_void,
) {
    unsafe {
        (*ctx.cast::<Decode>()).failed = true;
    }
}
pub fn decode(input: &[u8], sample: &Sample, count: usize) -> Result<Vec<f32>> {
    ensure!(
        input.starts_with(b"fLaC") && (1..=8).contains(&sample.channels),
        "Invalid FLAC stream"
    );
    let mut state = Decode {
        input,
        sample,
        values: Vec::new(),
        limit: count,
        failed: false,
    };
    unsafe {
        let d = FLAC__stream_decoder_new();
        ensure!(!d.is_null(), "FLAC decoder allocation failed");
        FLAC__stream_decoder_set_md5_checking(d, 1);
        let init = FLAC__stream_decoder_init_stream(
            d,
            Some(read),
            None,
            None,
            None,
            None,
            Some(frame),
            None,
            Some(error),
            ptr::from_mut(&mut state).cast(),
        );
        let ok = init == FLAC__STREAM_DECODER_INIT_STATUS_OK
            && FLAC__stream_decoder_process_until_end_of_stream(d) != 0;
        let finished = FLAC__stream_decoder_finish(d) != 0;
        FLAC__stream_decoder_delete(d);
        ensure!(
            ok && finished && !state.failed && state.values.len() == count,
            "Invalid FLAC audio"
        );
    }
    Ok(state.values)
}

// 장시간 믹스도 메모리에 쌓지 않는다. libFLAC은 finish에서 처음으로 돌아가
// 실제 프레임 수와 MD5를 써 넣는다. 콜백의 File은 인코더보다 오래 살아 있다.
unsafe extern "C" fn output(
    _: *const FLAC__StreamEncoder,
    data: *const u8,
    len: usize,
    _: u32,
    _: u32,
    ctx: *mut c_void,
) -> FLAC__StreamEncoderWriteStatus {
    let result = unsafe { (&mut *ctx.cast::<File>()).write_all(slice::from_raw_parts(data, len)) };
    if result.is_ok() {
        FLAC__STREAM_ENCODER_WRITE_STATUS_OK
    } else {
        FLAC__STREAM_ENCODER_WRITE_STATUS_FATAL_ERROR
    }
}
unsafe extern "C" fn reposition(
    _: *const FLAC__StreamEncoder,
    offset: u64,
    ctx: *mut c_void,
) -> FLAC__StreamEncoderSeekStatus {
    if unsafe { (&mut *ctx.cast::<File>()).seek(SeekFrom::Start(offset)) }.is_ok() {
        FLAC__STREAM_ENCODER_SEEK_STATUS_OK
    } else {
        FLAC__STREAM_ENCODER_SEEK_STATUS_ERROR
    }
}
unsafe extern "C" fn offset(
    _: *const FLAC__StreamEncoder,
    pos: *mut u64,
    ctx: *mut c_void,
) -> FLAC__StreamEncoderTellStatus {
    let Ok(n) = (unsafe { (&mut *ctx.cast::<File>()).stream_position() }) else {
        return FLAC__STREAM_ENCODER_TELL_STATUS_ERROR;
    };
    unsafe {
        *pos = n;
    }
    FLAC__STREAM_ENCODER_TELL_STATUS_OK
}

pub fn write_flac(
    file: &mut File,
    channels: usize,
    rate: u32,
    bits: u16,
    render: impl FnOnce(&mut dyn FnMut(&[i32]) -> Result<()>) -> Result<()>,
) -> Result<()> {
    ensure!(
        (1..=8).contains(&channels) && matches!(bits, 16 | 24),
        "잘못된 FLAC 설정"
    );
    struct Encoder(*mut FLAC__StreamEncoder);
    impl Drop for Encoder {
        fn drop(&mut self) {
            unsafe { FLAC__stream_encoder_delete(self.0) }
        }
    }
    let e = unsafe { FLAC__stream_encoder_new() };
    ensure!(!e.is_null(), "FLAC 메모리 부족");
    let _guard = Encoder(e);
    ensure!(
        unsafe {
            FLAC__stream_encoder_set_compression_level(e, 6) != 0
                && FLAC__stream_encoder_set_channels(e, channels as u32) != 0
                && FLAC__stream_encoder_set_sample_rate(e, rate) != 0
                && FLAC__stream_encoder_set_bits_per_sample(e, bits.into()) != 0
                && FLAC__stream_encoder_init_stream(
                    e,
                    Some(output),
                    Some(reposition),
                    Some(offset),
                    None,
                    ptr::from_mut(file).cast(),
                ) == FLAC__STREAM_ENCODER_INIT_STATUS_OK
        },
        "FLAC 초기화 실패"
    );
    render(&mut |block| {
        ensure!(block.len() % channels == 0, "FLAC 채널 수 불일치");
        let frames = u32::try_from(block.len() / channels)?;
        ensure!(
            unsafe { FLAC__stream_encoder_process_interleaved(e, block.as_ptr(), frames) } != 0,
            "FLAC 쓰기 실패"
        );
        Ok(())
    })?;
    ensure!(
        unsafe { FLAC__stream_encoder_finish(e) } != 0,
        "FLAC 마무리 실패"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Pcm;
    use std::sync::Arc;

    #[test]
    fn float_grids_and_fallback_preserve_bits() {
        for (values, expected) in [
            (vec![-1.0, 0.0, 32767.0 / 32768.0], Some(16)),
            (vec![-1.0, 1.0 / 8388608.0, 8388607.0 / 8388608.0], Some(24)),
            (vec![-1.0, 1.0 / 2147483648.0, 0.5], Some(32)),
            (vec![-0.0, 0.5], None),
            (vec![f32::from_bits(1), 1.0], None),
        ] {
            let s = Sample {
                rate: 44100,
                channels: 1,
                format: PcmFormat::F32,
                source: String::new(),
                pcm: Arc::new(Pcm::from_values(values)),
            };
            assert_eq!(precision(&s), expected);
            if let Some(bits) = expected {
                let coded = encode(&s, bits).unwrap();
                let decoded = decode(&coded, &s, s.frames()).unwrap();
                assert!(
                    decoded
                        .iter()
                        .map(|x| x.to_bits())
                        .eq(s.pcm.iter().map(|x| x.to_bits()))
                );
            }
        }
    }
}
