use amm_runtime::{Player, bank::Bank, linked, project::Project, spatial::Layout};
use rustfft::{FftPlanner, num_complex::Complex};
use std::{
    f32::consts::TAU,
    fs::{self, File},
    io::Write,
    path::Path,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

/// 세 엔진의 공통 분석 자료를 만든다. 저장한 AMM과 상대 경로 AMI를 다시 열어 실제 출력으로 분석한다.
pub fn export(
    dir: &Path,
    stem: &str,
    song: Project,
    events: Vec<u8>,
    bars: usize,
    notice: (&str, &[u8]),
) -> anyhow::Result<()> {
    fs::create_dir_all(dir)?;
    anyhow::ensure!(song.bpm == 120.0 && events.len().is_multiple_of(3));
    // 곡과 독립된 악기 모음을 만들어 다른 AMM에서도 같은 파일을 참조한다.
    let bank = dir.join("ArcadeBand.ami");
    let tmp = tempfile::tempdir()?;
    let raw = tmp.path().join("original.ami");
    Bank::collect(&song, &(0..song.patches.len()).collect::<Vec<_>>())?.save(&raw)?;
    // 범용 저장기가 덧붙이는 공장 음원 고지는 이 합성 전용 뱅크에는 적용되지 않는다.
    let mut z = ZipArchive::new(File::open(raw)?)?;
    let mut out = ZipWriter::new(File::create(&bank)?);
    for i in 0..z.len() {
        let f = z.by_index(i)?;
        if !f.name()?.starts_with("licenses/") {
            out.raw_copy_file(f)?;
        }
    }
    out.start_file(
        format!("licenses/{}", notice.0),
        SimpleFileOptions::default(),
    )?;
    out.write_all(notice.1)?;
    out.finish()?;
    let path = dir.join(format!("{stem}.amm"));
    linked::save(&song, &path, &[bank])?;
    let restored = linked::open_path(&path, |_, _| Ok(None))?;
    let mut player = Player::from_project(restored, 48000, Layout::Stereo)?;
    player.play();
    // 한 프레임은 1/24초의 모노 피크 96개와 실제 PCM의 로그 주파수 대역 32개다.
    // 표시 줄과 시작 스텝을 앞 두 바이트에, 16분음표 단위의 길이를 셋째 바이트에 넣는다.
    let mut preview = std::env::var_os("AMIGO_PREVIEW_F32")
        .map(File::create)
        .transpose()?;
    let fft = FftPlanner::<f32>::new().plan_fft_forward(2048);
    let mut visual = Vec::with_capacity(bars * 48 * 128 + events.len());
    let mut mono = [0f32; 2000];
    let mut freq = vec![Complex::default(); 2048];
    let mut scratch = vec![Complex::default(); fft.get_inplace_scratch_len()];
    let window: [f32; 2000] = std::array::from_fn(|i| 0.5 - 0.5 * (TAU * i as f32 / 2000.).cos());
    let mut peak = 0f32;
    for _ in 0..bars * 48 {
        let mut pcm = [0.; 4000];
        player.render(&mut pcm);
        if let Some(file) = preview.as_mut() {
            file.write_all(bytemuck::cast_slice(&pcm))?;
        }
        // 변환 후 배열을 재사용하므로 패딩과 허수부도 매 프레임 초기화한다.
        freq.fill(Complex::default());
        for (i, &[left, right]) in pcm.as_chunks::<2>().0.iter().enumerate() {
            mono[i] = (left + right) * 0.5;
            freq[i].re = mono[i] * window[i];
            peak = peak.max(left.abs()).max(right.abs());
        }
        fft.process_with_scratch(&mut freq, &mut scratch);
        for n in 0..96 {
            let a = mono[n * 2000 / 96..(n + 1) * 2000 / 96]
                .iter()
                .map(|x| x.abs())
                .fold(0., f32::max);
            visual.push((a.sqrt() * 380.) as u8);
        }
        let mut low = 1;
        for n in 1..=32 {
            let high = (800f32.powf(n as f32 / 32.) as usize).max(low + 1);
            let power = freq[low..high].iter().map(|v| v.norm_sqr()).sum::<f32>();
            visual.push(((power + 0.00001).log10() * 38. + 102.) as u8);
            low = high;
        }
    }
    println!(
        "{stem}: {} beats, {} blocks, peak {peak}",
        player.end(),
        events.len() / 3
    );
    visual.extend(events);
    fs::write(dir.join(format!("{stem}.bytes")), visual)?;
    Ok(())
}
