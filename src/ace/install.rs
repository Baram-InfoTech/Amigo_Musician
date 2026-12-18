//! Install ACE-Step Base in a dedicated, resumable directory. No global Python or pip.
use super::local::{Lego, Progress, command, run};
use anyhow::{Context, Result, bail, ensure};
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::mpsc::Sender,
};
use zip::ZipArchive;

const SOURCE: &str = "2e59c9d00d62c86ddb3d3b779203a20663f001f7";
const SOURCE_SHA: &str = "db384fc2f01dd2a4b25079198217b8075a86036d7113bc1ea15f8000c1dc778d";
const BASE: &str = "acestep-v15-base/resolve/e432212fec32b8965a14ffa57ae653438d6abd14";
const SHARED: &str = "Ace-Step1.5/resolve/19671f406d603126926c1b7e2adc169acbcade22";
const MODEL_FILES: &str = include_str!("lego-models.sha256");
const OWNER: &str = ".amigo-lego-v1";
const READY: &str = ".amigo-lego-ready";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Device {
    Cpu,
    Nvidia,
    Amd,
    Apple,
}

impl Device {
    pub fn supported(self) -> bool {
        match self {
            Self::Cpu => true,
            Self::Nvidia => cfg!(any(target_os = "linux", windows)),
            Self::Amd => cfg!(all(target_os = "linux", target_arch = "x86_64")),
            Self::Apple => cfg!(all(target_os = "macos", target_arch = "aarch64")),
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Cpu => "CPU",
            Self::Nvidia => "NVIDIA · CUDA",
            Self::Amd => "AMD · ROCm",
            Self::Apple => "Apple Silicon · MPS",
        }
    }
    fn backend(self) -> &'static str {
        match self {
            Self::Cpu => "cpu",
            Self::Nvidia if cfg!(target_arch = "aarch64") => "cu130",
            Self::Nvidia => "cu128",
            Self::Amd => "rocm7.1",
            Self::Apple => "mps",
        }
    }
}
impl Default for Device {
    fn default() -> Self {
        if Self::Apple.supported() {
            return Self::Apple;
        }
        if Path::new("/proc/driver/nvidia/version").exists()
            || (cfg!(windows)
                && env::var_os("SystemRoot")
                    .is_some_and(|root| PathBuf::from(root).join("System32/nvcuda.dll").is_file()))
        {
            return Self::Nvidia;
        }
        if Self::Amd.supported() && Path::new("/dev/kfd").exists() {
            return Self::Amd;
        }
        Self::Cpu
    }
}

pub(super) fn default_root() -> PathBuf {
    let home = env::home_dir().unwrap_or_default();
    let data = if cfg!(windows) {
        env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("AppData/Local"))
    } else if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else {
        env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/share"))
    };
    data.join("amigo-musician/ace-step-1.5")
}

pub(super) fn saved_root() -> Option<PathBuf> {
    fs::read_to_string(super::super::settings().join("lego-path"))
        .ok()
        .map(PathBuf::from)
}

pub(super) fn remember(root: &Path) -> Result<()> {
    let dir = super::super::settings();
    fs::create_dir_all(&dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
    tmp.write_all(
        root.to_str()
            .context("설치 경로의 문자 인코딩을 확인하세요.")?
            .as_bytes(),
    )?;
    tmp.persist(dir.join("lego-path"))?;
    Ok(())
}

fn models_present(root: &Path) -> bool {
    let checkpoints = root.join("checkpoints");
    MODEL_FILES.lines().all(|line| {
        line.split_once("  ")
            .is_some_and(|(_, name)| checkpoints.join(name).is_file())
    })
}

pub(super) fn complete(root: &Path) -> bool {
    !root.join(OWNER).exists() || root.join(READY).is_file()
}

pub(super) fn usable(root: &Path) -> bool {
    !root.join(OWNER).exists() || (root.join(READY).is_file() && models_present(root))
}

fn claim(root: &Path, device: Device) -> Result<File> {
    ensure!(root.is_absolute(), "절대 경로를 지정하세요.");
    fs::create_dir_all(root)?;
    ensure!(
        !root.is_symlink(),
        "설치 폴더에 심볼릭 링크를 사용할 수 없습니다."
    );
    let owner = root.join(OWNER);
    if !owner.exists() {
        ensure!(
            fs::read_dir(root)?.next().is_none(),
            "다른 파일이 없는 설치 폴더를 선택하세요."
        );
        File::create_new(&owner)?.write_all(device.backend().as_bytes())?;
    }
    ensure!(!owner.is_symlink(), "설치 기록을 확인하세요.");
    let lock = File::options().read(true).write(true).open(&owner)?;
    lock.try_lock().context("다른 설치 작업이 진행 중입니다.")?;
    ensure!(
        !complete(root),
        "이미 설치되어 있습니다. Lego 폴더 지정으로 연결하세요."
    );
    ensure!(
        io::read_to_string(&lock)? == device.backend(),
        "이전 설치와 같은 장치를 선택하거나 다른 폴더를 지정하세요."
    );
    Ok(lock)
}

fn check(path: &Path, sha: &str) -> Result<()> {
    let mut hash = Sha256::new();
    io::copy(
        &mut io::BufReader::with_capacity(1024 * 1024, File::open(path)?),
        &mut hash,
    )?;
    ensure!(
        format!("{:x}", hash.finalize()) == sha,
        "파일 검증 실패 · {}",
        path.display()
    );
    Ok(())
}

fn download(url: &str, path: &Path, sha: &str, progress: &impl Fn(&str)) -> Result<()> {
    if path.exists() {
        return check(path, sha);
    }
    let parent = path.parent().context("설치 경로 오류")?;
    fs::create_dir_all(parent)?;
    let tmp = tempfile::NamedTempFile::new_in(parent)?;
    let curl = if cfg!(windows) {
        PathBuf::from(env::var_os("SystemRoot").context("Windows 경로 확인 실패")?)
            .join("System32/curl.exe")
    } else {
        PathBuf::from("curl")
    };
    let mut cmd = command(&curl);
    cmd.args([
        "-q",
        "-fsSL",
        "--proto",
        "=https",
        "--retry",
        "3",
        "--connect-timeout",
        "25",
        "--speed-limit",
        "1024",
        "--speed-time",
        "120",
        "-o",
    ])
    .arg(tmp.path())
    .arg(url);
    if path.extension().is_some_and(|ext| ext == "safetensors") {
        let mut child = cmd
            .stderr(std::process::Stdio::piped())
            .spawn()
            .context("curl 실행 실패")?;
        let label = path
            .parent()
            .and_then(Path::file_name)
            .unwrap_or_default()
            .to_string_lossy();
        while child.try_wait()?.is_none() {
            let mib = tmp.as_file().metadata()?.len() / 1_048_576;
            progress(&format!("{label} 다운로드 중 · {mib} MiB"));
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        let output = child.wait_with_output()?;
        ensure!(
            output.status.success(),
            "다운로드 실패 · {}",
            String::from_utf8_lossy(&output.stderr)
        );
        progress(&format!("{label} 파일 무결성 확인 중"));
    } else {
        run(&mut cmd).context("HTTPS 다운로드 실패 · curl과 네트워크를 확인하세요.")?;
    }
    check(tmp.path(), sha)?;
    tmp.persist_noclobber(path)?;
    Ok(())
}

pub(super) fn wheel() -> Result<(&'static str, &'static str)> {
    let platform = format!("{}-{}", env::consts::OS, env::consts::ARCH);
    for line in include_str!("uv-wheels.txt").lines() {
        let mut cols = line.split_whitespace();
        if cols.next() == Some(platform.as_str()) {
            return Ok((cols.next().unwrap(), cols.next().unwrap()));
        }
    }
    bail!("이 플랫폼에서는 공식 설치 후 Lego 폴더를 지정하세요.")
}

fn python(root: &Path, stage: &Path, device: Device, step: &impl Fn(&str)) -> Result<PathBuf> {
    let (sha, url) = wheel()?;
    let wheel = stage.join("uv.whl");
    download(url, &wheel, sha, step)?;
    let mut zip = ZipArchive::new(File::open(wheel)?)?;
    let name = if cfg!(windows) { "uv.exe" } else { "uv" };
    let exe = stage.join(name);
    io::copy(
        &mut zip.by_name(&format!("uv-0.9.30.data/scripts/{name}"))?,
        &mut File::create_new(&exe)?,
    )?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o700))?;
    }
    let uv = || {
        let mut cmd = command(&exe);
        for (key, _) in env::vars_os() {
            if key.to_string_lossy().starts_with("UV_") {
                cmd.env_remove(key);
            }
        }
        cmd.current_dir(root)
            .env_remove("VIRTUAL_ENV")
            .env_remove("PYTHONPATH")
            .env_remove("PYTHONHOME")
            .env("UV_PYTHON_INSTALL_DIR", root.join("python"))
            .env("UV_CACHE_DIR", stage.join("cache"))
            // The cache lives in this install directory, on the same filesystem.
            // Hard links keep large GPU wheels usable after temporary cache cleanup.
            .env("UV_LINK_MODE", "hardlink")
            .args(["--no-config", "--no-progress"]);
        cmd
    };
    run(uv().args([
        "venv",
        "--managed-python",
        "--python",
        "3.12",
        "--allow-existing",
        ".venv",
    ]))?;
    let py = root.join(if cfg!(windows) {
        ".venv/Scripts/python.exe"
    } else {
        ".venv/bin/python"
    });
    step("PyTorch와 오디오 라이브러리 설치 중");
    let mut pip = uv();
    pip.args(["pip", "install", "--python"]).arg(&py);
    if device == Device::Amd {
        // This index also hosts triton-rocm, which uv's torch filter skips.
        pip.args(["--index", "https://download.pytorch.org/whl/rocm7.1"]);
    } else if device != Device::Apple {
        pip.args(["--torch-backend", device.backend()]);
    }
    run(pip.args(["torch==2.10.0", "torchaudio==2.10.0", "torchvision==0.25.0"]))?;
    step("Lego 추론 및 채보 패키지 설치 중");
    run(uv().args(["pip", "install", "--python"]).arg(&py).args([
        "transformers==4.57.6",
        "diffusers==0.37.1",
        "huggingface-hub==0.36.2",
        "peft==0.18.1",
        "vector-quantize-pytorch==1.27.15",
        "numpy<3",
        "scipy",
        "soundfile",
        "loguru",
        "einops",
        "accelerate",
        "diskcache",
        "toml",
        "pywavelets",
        "numba",
        "librosa",
        "matplotlib",
        "setuptools<72",
    ]))?;
    Ok(py)
}

fn source(root: &Path, stage: &Path) -> Result<()> {
    let archive = stage.join("source.zip");
    download(
        &format!("https://codeload.github.com/ACE-Music/ACE-Step-1.5/zip/{SOURCE}"),
        &archive,
        SOURCE_SHA,
        &|_| {},
    )?;
    let mut zip = ZipArchive::new(File::open(archive)?)?;
    let prefix = format!("ACE-Step-1.5-{SOURCE}");
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let path = entry.enclosed_name().context("ZIP 경로 오류")?;
        let name = path.strip_prefix(&prefix)?;
        if !name.starts_with("acestep") && name != Path::new("LICENSE") {
            continue;
        }
        let dest = root.join(name);
        fs::create_dir_all(dest.parent().unwrap())?;
        let mut tmp = tempfile::NamedTempFile::new_in(dest.parent().unwrap())?;
        io::copy(&mut entry, &mut tmp)?;
        tmp.persist(&dest)?;
    }
    // Upstream synchronizes the checkpoint code from the installed source revision.
    let base = root.join("checkpoints/acestep-v15-base");
    fs::create_dir_all(&base)?;
    for name in [
        "apg_guidance.py",
        "configuration_acestep_v15.py",
        "modeling_acestep_v15_base.py",
    ] {
        fs::copy(root.join("acestep/models/base").join(name), base.join(name))?;
    }
    Ok(())
}

pub(super) fn install(root: PathBuf, device: Device, tx: Sender<Progress>) -> Result<Lego> {
    ensure!(
        device.supported(),
        "이 운영체제에서는 선택한 장치를 지원하지 않습니다."
    );
    wheel()?;
    let _lock = claim(&root, device)?;
    let stage = tempfile::tempdir_in(&root)?;
    let step = |s: &str| {
        let _ = tx.send(Progress::Step(s.into()));
    };
    step("전용 Python 3.12 설치 중");
    let py = python(&root, stage.path(), device, &step)?;
    step("ACE-Step 1.5 코드 설치 중");
    source(&root, stage.path())?;
    step("Python 환경과 장치 확인 중");
    let lego = Lego {
        root: root.clone(),
        python: py.clone(),
    };
    run(lego
        .command()?
        .env("HF_HUB_OFFLINE", "1")
        .args([
            "-I",
            "-c",
            r#"
import sys, torch, soundfile, numpy, diffusers, transformers
sys.path.insert(0, sys.argv[1])
from acestep.handler import AceStepHandler
from acestep.models.base.modeling_acestep_v15_base import AceStepConditionGenerationModel
backend = sys.argv[2]
if backend == "mps" and not torch.backends.mps.is_available():
    raise RuntimeError("Apple MPS unavailable")
if backend.startswith(("cu", "rocm")):
    if not torch.cuda.is_available():
        raise RuntimeError("GPU unavailable. Check drivers and device permissions.")
    torch.ones(1, device="cuda").cpu()
"#,
        ])
        .arg(&root)
        .arg(device.backend()))?;
    for line in MODEL_FILES.lines() {
        let (sha, name) = line.split_once("  ").context("모델 목록 오류")?;
        let (repo, file) = match name.strip_prefix("acestep-v15-base/") {
            Some(file) => (BASE, file),
            None => (SHARED, name),
        };
        step(&format!("모델 다운로드 및 검증 · {name}"));
        download(
            &format!("https://huggingface.co/ACE-Music/{repo}/{file}"),
            &root.join("checkpoints").join(name),
            sha,
            &step,
        )?;
    }
    ensure!(
        py.is_file() && root.join("acestep/handler.py").is_file() && models_present(&root),
        "설치 파일 확인 실패"
    );
    File::create_new(root.join(READY))?;
    Lego::at(root).context("Lego 설치를 확인하세요.")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn install_is_exclusive_and_never_adopts_an_existing_folder() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let foreign = root.join("existing");
        fs::create_dir(&foreign)?;
        fs::write(foreign.join("user.amm"), b"untouched")?;
        assert!(claim(&foreign, Device::Cpu).is_err());
        assert_eq!(fs::read(foreign.join("user.amm"))?, b"untouched");
        let dir = root.join("new");
        let lock = claim(&dir, Device::Cpu)?;
        assert!(!complete(&dir));
        assert!(claim(&dir, Device::Cpu).is_err());
        drop(lock);
        assert!(claim(&dir, Device::Amd).is_err());
        drop(claim(&dir, Device::Cpu)?);
        File::create_new(dir.join(READY))?;
        assert!(complete(&dir));
        assert!(claim(&dir, Device::Cpu).is_err());
        Ok(())
    }
    #[test]
    fn managed_install_connects_only_after_validation() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path();
        let _lock = claim(path, Device::Cpu)?;
        for line in MODEL_FILES.lines() {
            let (sha, name) = line.split_once("  ").unwrap();
            assert_eq!(sha.len(), 64);
            let file = path.join("checkpoints").join(name);
            fs::create_dir_all(file.parent().unwrap())?;
            File::create_new(file)?;
        }
        for file in ["acestep/handler.py", ".venv/bin/python"] {
            let file = path.join(file);
            fs::create_dir_all(file.parent().unwrap())?;
            File::create_new(file)?;
        }
        assert!(Lego::at(path.into()).is_none());
        File::create_new(path.join(READY))?;
        assert!(Lego::at(path.into()).is_some());
        Ok(())
    }

    #[test]
    fn wrong_digest_blocks_reuse_without_touching_file() -> Result<()> {
        let tmp = tempfile::NamedTempFile::new()?;
        assert!(download("", tmp.path(), "bad", &|_| {}).is_err());
        assert_eq!(tmp.path().metadata()?.len(), 0);
        Ok(())
    }
    #[test]
    #[ignore = "Downloads ROCm PyTorch in a temporary directory and checks the GPU"]
    fn online_amd_runtime() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let stage = tempfile::tempdir_in(dir.path())?;
        let py = python(dir.path(), stage.path(), Device::Amd, &|s| eprintln!("{s}"))?;
        let lego = Lego {
            root: dir.path().to_owned(),
            python: py,
        };
        run(lego.command()?.args(["-I","-c","import torch, torchaudio, torchvision; assert torch.version.hip; torch.ones(1,device='cuda').cpu()"]))?;
        Ok(())
    }
    #[test]
    #[ignore = "Downloads a CPU environment and model files into a temporary directory"]
    fn online_cpu_install() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (tx, rx) = std::sync::mpsc::channel();
        let log = std::thread::spawn(move || {
            for msg in rx {
                if let Progress::Step(s) = msg {
                    eprintln!("{s}");
                }
            }
        });
        let result = install(dir.path().join("test lego"), Device::Cpu, tx);
        log.join().unwrap();
        assert!(result?.python.is_file());
        Ok(())
    }
}
