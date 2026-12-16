//! CLAP 경로는 사용자가 직접 선택한다. 프로젝트 파일로 실행 코드를 열지 않는다.
//! 오디오 스레드와 플러그인 프로세스 사이에 별도 통신 스레드를 둔다.
mod panel;
mod session;
mod worker;
pub use panel::show;
pub use session::Session;
pub use worker::worker_requested;

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};

const WORK: &str = "AMIGO_CLAP_WORK";
const BLOCK: usize = 256;
type Stereo = [[f32; 2]; BLOCK];
const SILENCE: Stereo = [[0.; 2]; BLOCK];
const AUDIO: u8 = 1;
const RESET: u8 = 2;
const EDITOR: u8 = 3;
const PARAM: u8 = 4;
const QUIT: u8 = 5;
const READY: u8 = 0xAB;

#[derive(Serialize, Deserialize)]
struct Parameter {
    id: u32,
    name: String,
    min: f64,
    max: f64,
    value: f64,
    stepped: bool,
}
#[derive(Serialize, Deserialize)]
struct Info {
    name: String,
    instrument: bool,
    midi: bool,
    latency: usize,
    tail: usize,
    floating: bool,
    params: Vec<Parameter>,
}
#[derive(Default, Clone, Copy)]
struct Event {
    offset: u8,
    key: u8,
    id: u32,
    velocity: f32,
    on: bool,
}
impl Event {
    fn write(self, w: &mut impl Write) -> Result<()> {
        w.write_all(&[self.offset, self.key, self.on as u8])?;
        w.write_all(&self.id.to_le_bytes())?;
        w.write_all(&self.velocity.to_le_bytes())?;
        Ok(())
    }
    fn read(r: &mut impl Read) -> Result<Self> {
        let [offset, key, on] = take(r)?;
        Ok(Self {
            offset,
            key,
            on: on != 0,
            id: u32::from_le_bytes(take(r)?),
            velocity: f32::from_le_bytes(take(r)?),
        })
    }
}
fn take<const N: usize>(r: &mut impl Read) -> Result<[u8; N]> {
    let mut buf = [0; N];
    r.read_exact(&mut buf)?;
    Ok(buf)
}
fn write_pcm(out: &mut impl Write, pcm: &Stereo) -> Result<()> {
    let mut data = [0; BLOCK * 8];
    for (b, x) in data
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(pcm.iter().flatten())
    {
        b.copy_from_slice(&x.to_le_bytes());
    }
    out.write_all(&data)?;
    Ok(())
}
fn read_pcm(input: &mut impl Read) -> Result<Stereo> {
    let data = take::<{ BLOCK * 8 }>(input)?;
    let mut pcm = SILENCE;
    for (b, x) in data.as_chunks::<4>().0.iter().zip(pcm.iter_mut().flatten()) {
        *x = f32::from_le_bytes(*b);
        ensure!(x.is_finite() && x.abs() < 128., "CLAP 신호 범위 오류");
    }
    Ok(pcm)
}
