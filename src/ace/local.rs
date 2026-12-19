use super::{part::choice::Manual, selection::Selection};
use crate::{bank::BankCatalog, project::Sample};
use anyhow::{Context, Result, ensure};
#[cfg(feature = "ace-flash")]
use serde_json::Value;
#[cfg(feature = "ace-flash")]
use std::{collections::BTreeMap, sync::mpsc::Sender};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

#[cfg(feature = "ace-flash")]
const HOST: &str = "http://127.0.0.1:23765";
#[cfg(feature = "ace-flash")]
const SCRIPTS: [(&str, &str); 3] = [
    ("ace_arrange.py", include_str!("../../tools/ace_arrange.py")),
    ("ami_match.py", include_str!("../../tools/ami_match.py")),
    ("ace_hybrid.py", include_str!("../../tools/ace_hybrid.py")),
];
pub const FILES: [&str; 4] = [
    "original.flac",
    "stage3/arranged.flac",
    "stage5/arranged.flac",
    "ami/arranged.flac",
];
#[cfg(feature = "ace-flash")]
pub const FOLK: [&str; 5] = ["wind", "pluck", "arp", "bass", "tap"];
#[cfg(feature = "ace-flash")]
pub const JAZZ: [&str; 5] = ["piano", "keys", "comp", "jazz_bass", "tap"];

pub fn output_dir() -> PathBuf {
    env::var_os("AMIGO_ACE_OUTPUT")
        .map(PathBuf::from)
        .unwrap_or_else(|| env::home_dir().unwrap_or_default().join("Music/Amigo"))
}

#[cfg(feature = "ace-flash")]
fn search(name: &str) -> Option<PathBuf> {
    let mut paths: Vec<_> = env::split_paths(&env::var_os("PATH").unwrap_or_default()).collect();
    if let Some(home) = env::home_dir() {
        paths.push(home.join(".local/bin"));
        paths.push(home.join(".cargo/bin"));
    }
    if cfg!(target_os = "macos") {
        paths.extend(["/opt/homebrew/bin".into(), "/usr/local/bin".into()]);
    }
    let exe = format!("{name}{}", env::consts::EXE_SUFFIX);
    paths
        .into_iter()
        .filter(|p| p.is_absolute())
        .map(|p| p.join(&exe))
        .find(|p| p.is_file())
}

fn default_bank() -> Option<PathBuf> {
    let exe = env::current_exe().ok()?;
    exe.ancestors()
        .skip(1)
        .take(3)
        .flat_map(|dir| {
            [
                dir.join("samples/instruments/FluidR3_GM.ami"),
                dir.join("instruments/FluidR3_GM.ami"),
            ]
        })
        .find(|p| p.is_file())
}

pub(super) fn command(bin: &Path) -> Command {
    let command = Command::new(bin);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut command = command;
        command.creation_flags(0x08000000);
        command
    }
    #[cfg(not(windows))]
    {
        command
    }
}

pub(super) fn run(cmd: &mut Command) -> Result<Vec<u8>> {
    let out = cmd
        .output()
        .with_context(|| format!("실행 실패 · {:?}", cmd.get_program()))?;
    if !out.status.success() {
        let detail = if out.stderr.is_empty() {
            &out.stdout
        } else {
            &out.stderr
        };
        anyhow::bail!(
            "{} · {}",
            out.status,
            String::from_utf8_lossy(&detail[detail.len().saturating_sub(1200)..]).trim()
        );
    }
    Ok(out.stdout)
}

// ACE's --json output and the worker protocol use strict JSON.
#[cfg(feature = "ace-flash")]
fn json(cmd: &mut Command) -> Result<Value> {
    Ok(serde_json::from_slice(&run(cmd.arg("--json"))?)?)
}

#[derive(Clone)]
pub struct Lego {
    pub root: PathBuf,
    pub python: PathBuf,
}

impl Lego {
    pub(super) fn command(&self) -> Result<Command> {
        let mut cmd = command(&self.python);
        cmd.current_dir(&self.root)
            .env_remove("PYTHONHOME")
            .env_remove("PYTHONPATH")
            .env_remove("VIRTUAL_ENV")
            .env("PYTHONNOUSERSITE", "1")
            .env("HF_HOME", self.root.join("hf"));
        // Some Linux ROCm wheels dlopen libcaffe2_nvrtc.so by basename.
        // Only change the child process search path, never the editor's.
        #[cfg(target_os = "linux")]
        if self.python.ends_with("bin/python") {
            let lib = self
                .python
                .parent()
                .and_then(Path::parent)
                .context("Python 경로 확인 실패")?
                .join("lib/python3.12/site-packages/torch/lib");
            if lib.join("libcaffe2_nvrtc.so").is_file() {
                let mut paths = vec![lib];
                if let Some(old) = env::var_os("LD_LIBRARY_PATH") {
                    paths.extend(env::split_paths(&old));
                }
                cmd.env("LD_LIBRARY_PATH", env::join_paths(paths)?);
            }
        }
        Ok(cmd)
    }

    pub(super) fn detect() -> Option<Self> {
        if let Some(root) = env::var_os("AMIGO_LEGO_HOME") {
            return Self::at(root.into());
        }
        if let Some(lego) = super::install::saved_root()
            .and_then(Self::at)
            .or_else(|| Self::at(super::install::default_root()))
        {
            return Some(lego);
        }
        // For developer builds also check beside the executable and in its Cargo checkout.
        // Never search the working directory or the song's parent for Python.
        let exe = env::current_exe().ok()?;
        let dir = exe.parent()?;
        Self::at(dir.join(".private/ace-step-1.5")).or_else(|| {
            let target = dir.parent()?;
            if !target.ends_with("target") {
                return None;
            }
            Self::at(target.parent()?.join(".private/ace-step-1.5"))
        })
    }

    pub(super) fn at(root: PathBuf) -> Option<Self> {
        if !root.is_absolute()
            || !super::install::usable(&root)
            || ![
                "acestep/handler.py",
                "checkpoints/acestep-v15-base/model.safetensors",
                "checkpoints/acestep-v15-base/silence_latent.pt",
                "checkpoints/vae/diffusion_pytorch_model.safetensors",
                "checkpoints/Qwen3-Embedding-0.6B/model.safetensors",
            ]
            .iter()
            .all(|file| root.join(file).is_file())
        {
            return None;
        }
        let python = [".venv/bin/python", ".venv/Scripts/python.exe", "bin/python"]
            .into_iter()
            .map(|p| root.join(p))
            .find(|p| p.is_file())?;
        Some(Self { root, python })
    }
}

#[derive(Default, Clone)]
pub struct Environment {
    pub lego: Option<Lego>,
    pub cli: Option<PathBuf>,
    #[cfg(feature = "ace-flash")]
    pub python: Option<PathBuf>,
    pub bank: Option<PathBuf>,
    pub names: Vec<String>,
    #[cfg(feature = "ace-flash")]
    pub version: String,
    #[cfg(feature = "ace-flash")]
    pub hardware: String,
    pub running: bool,
    #[cfg(feature = "ace-flash")]
    pub supported: bool,
    #[cfg(feature = "ace-flash")]
    pub radeon: Option<PathBuf>,
    #[cfg(feature = "ace-flash")]
    pub missing: Vec<String>,
    #[cfg(feature = "ace-flash")]
    pub model_info: String,
}

impl Environment {
    pub fn detect(cli: Option<PathBuf>, bank: Option<PathBuf>) -> Result<Self> {
        let mut env = Self {
            lego: Lego::detect(),
            cli,
            bank: bank.or_else(default_bank),
            ..Self::default()
        };
        if let Some(path) = &env.bank {
            env.names = BankCatalog::open(path)?
                .instruments()
                .map(|p| p.name.clone())
                .collect();
        }
        #[cfg(feature = "ace-flash")]
        env.detect_tools()?;
        Ok(env)
    }
}

#[cfg(feature = "ace-flash")]
impl Environment {
    fn detect_tools(&mut self) -> Result<()> {
        self.cli = self.cli.take().or_else(|| search("acemusic"));
        self.python = ["python3.14", "python3", "python"]
            .into_iter()
            .filter_map(search)
            .find(|bin| {
                run(command(bin).args([
                    "-I",
                    "-c",
                    "import numpy; from zipfile import ZIP_ZSTANDARD",
                ]))
                .is_ok()
            });
        if self.python.is_none() {
            self.missing.push("Python 3.14+ 및 NumPy".into());
        }
        for name in ["abc2midi", "ffmpeg"] {
            if search(name).is_none() {
                self.missing.push(name.into());
            }
        }
        if let Some(cli) = &self.cli
            && let Err(err) = self.detect_flash(cli.clone())
        {
            if self.lego.is_none() {
                return Err(err);
            }
            self.cli = None;
            self.missing.push(format!("Flash 확인 실패 · {err}"));
        }
        Ok(())
    }

    fn detect_flash(&mut self, cli: PathBuf) -> Result<()> {
        self.version = String::from_utf8_lossy(&run(command(&cli).arg("--version"))?)
            .trim()
            .into();
        let hw = json(command(&cli).arg("hardware"))?;
        let gpu = &hw["hardware"]["gpus"][0];
        let plan = &hw["recommended"];
        self.supported = plan["supported"].as_bool().unwrap_or_default()
            && !(cfg!(windows) && gpu["vendor"] == "amd");
        self.hardware = format!(
            "{} · {:.1} GiB · {} / {}",
            gpu["name"].as_str().unwrap_or("GPU 미확인"),
            gpu["total_bytes"].as_u64().unwrap_or(0) as f64 / 1073741824.,
            plan["runtime"].as_str().unwrap_or("?"),
            plan["precision"].as_str().unwrap_or("?")
        );
        if cfg!(target_os = "linux") && gpu["vendor"] == "amd" {
            self.radeon = Some(cli.with_file_name("acemusic-radeon")).filter(|p| p.is_file());
        }
        self.running = self.connected()?;
        Ok(())
    }

    fn cli(&self) -> Result<Command> {
        let mut cmd = command(
            self.cli
                .as_deref()
                .context("공식 CLI 실행 파일을 선택하세요")?,
        );
        cmd.env("ACEMUSIC_HOST", HOST);
        Ok(cmd)
    }

    pub fn script(&self, script: &Path) -> Result<Command> {
        let python = self
            .python
            .as_deref()
            .context("Python 3.14+ 및 NumPy 필요")?;
        let mut paths = Vec::new();
        for tool in ["abc2midi", "ffmpeg"].into_iter().filter_map(search) {
            if let Some(parent) = tool.parent() {
                paths.push(parent.into());
            }
        }
        paths.extend(env::split_paths(&env::var_os("PATH").unwrap_or_default()));
        let path = env::join_paths(paths)?;
        let exe = env::current_exe()?;
        let mut cmd = command(python);
        cmd.env("ACEMUSIC_HOST", HOST)
            .env("AMIGO_ACE_WORKER", exe)
            .env("PATH", path)
            .env_remove("PYTHONPATH")
            .args(["-E", "-s", "-X", "utf8"])
            .arg(script);
        Ok(cmd)
    }

    pub fn connected(&self) -> Result<bool> {
        let status = json(self.cli()?.arg("ps"))?;
        Ok(status["running"] == true && status["readiness"].as_str().is_none_or(|r| r == "ready"))
    }

    pub fn connect(&self) -> Result<()> {
        let status = json(self.cli()?.arg("ps"))?;
        if status["running"] == true {
            ensure!(
                status["readiness"].as_str().is_none_or(|r| r == "ready"),
                "로컬 서비스가 준비 중입니다. 잠시 후 다시 시도하세요."
            );
            return Ok(());
        }
        let mut start = if let Some(path) = &self.radeon {
            command(path)
        } else {
            let mut cmd = self.cli()?;
            cmd.args(["service", "start"]);
            cmd
        };
        let result = json(&mut start)?;
        ensure!(result["running"] == true, "서비스 연결 실패 · {result}");
        Ok(())
    }

    // This manifest query contacts the model registry. Only run it on an explicit click.
    pub fn inspect_models(&mut self) -> Result<()> {
        let info = json(
            self.cli()?
                .args(["download", "--dry-run", "--model", "flash"]),
        )?;
        let remaining = info["remaining_bytes"]
            .as_u64()
            .context("모델 용량 확인 실패")?;
        self.model_info = if remaining == 0 {
            "Flash 모델 파일 준비됨".to_owned()
        } else {
            format!(
                "Flash 모델 · {:.2} GiB 다운로드 필요",
                remaining as f64 / 1073741824.
            )
        };
        Ok(())
    }

    pub fn setup(&self) -> Result<()> {
        run(self.cli()?.args(["setup", "--model", "flash", "--json"]))?;
        run(self.cli()?.args(["download", "--model", "flash", "--json"]))?;
        Ok(())
    }
}

#[cfg(feature = "ace-flash")]
pub type Assignments = BTreeMap<String, (String, usize, String)>;

#[derive(Clone)]
pub struct Song {
    #[cfg(feature = "ace-flash")]
    pub prompt: String,
    #[cfg(feature = "ace-flash")]
    pub duration: u32,
    pub seed: u32,
    #[cfg(feature = "ace-flash")]
    pub quartet: bool,
    #[cfg(feature = "ace-flash")]
    pub assignments: Assignments,
    pub output: PathBuf,
}

impl Default for Song {
    fn default() -> Self {
        Self {
            #[cfg(feature = "ace-flash")]
            prompt: String::new(),
            #[cfg(feature = "ace-flash")]
            duration: 60,
            seed: 2026,
            #[cfg(feature = "ace-flash")]
            quartet: false,
            #[cfg(feature = "ace-flash")]
            assignments: Default::default(),
            output: output_dir(),
        }
    }
}

#[cfg(feature = "ace-flash")]
impl Song {
    fn description(&self) -> String {
        let instruments = if self.quartet {
            "piano, clean electric guitar, jazz bass and soft drums"
        } else {
            "woodwind, fingerpicked acoustic guitar, acoustic bass and light percussion"
        };
        let mut text = format!(
            "Instrumental only, no vocals. {}. Small ensemble with {instruments}. Steady 4/4, clear single-note melody with chord symbols, repeated eight-bar theme, complete final cadence.",
            self.prompt.trim()
        );
        for (part, (_, _, name)) in &self.assignments {
            text.push_str(&format!(" {part}: {name}."));
        }
        text
    }

    pub fn make(
        &self,
        env: &Environment,
        progress: Sender<Progress>,
        existing: Option<PathBuf>,
    ) -> Result<Album> {
        let update = |msg: &str| {
            let _ = progress.send(Progress::Step(msg.into()));
        };
        let dir = if let Some(dir) = existing {
            dir
        } else {
            update("로컬 모델 연결 중");
            env.connect()?;
            let _ = progress.send(Progress::Connected);
            fs::create_dir_all(&self.output)?;
            let dir = self.output.join(
                chrono::Local::now()
                    .format("ACE-%Y%m%d-%H%M%S-%3f")
                    .to_string(),
            );
            fs::create_dir(&dir)?;
            let dir = std::path::absolute(dir)?;
            let _ = progress.send(Progress::Directory(dir.clone()));
            update("원곡과 ABC 악보 생성 중");
            let data = run(env
                .cli()?
                .arg("run")
                .arg(self.description())
                .args([
                    "--duration",
                    &self.duration.to_string(),
                    "--seed",
                    &self.seed.to_string(),
                    "--abc",
                    "--json",
                    "-o",
                ])
                .arg(dir.join(FILES[0])))?;
            // Trust the current CLI response only, never a reopened manifest.
            let response: Value = serde_json::from_slice(&data)?;
            if let Some(id) = response["id"].as_str() {
                let _ = progress.send(Progress::Library(id.to_owned()));
            }
            fs::write(dir.join("generation.json"), data)?;
            dir
        };
        let mix = dir.join(FILES[0]);
        let score = dir.join("original.abc");
        ensure!(
            mix.is_file() && score.is_file(),
            "원곡과 ABC 악보 파일을 확인하세요."
        );
        let scripts = tempfile::tempdir()?;
        for (name, body) in SCRIPTS {
            fs::write(scripts.path().join(name), body)?;
        }
        let script = |index: usize| env.script(&scripts.path().join(SCRIPTS[index].0));
        let stage3 = dir.join("stage3");
        let ami = dir.join("ami");
        let stage5 = dir.join("stage5");
        if !stage3.exists() {
            update("3단계 · 원곡에서 음색을 추정하고 AMM에 내장하는 중");
            let mut cmd = script(0)?;
            cmd.arg(score).arg(&mix).arg(&stage3).arg("--title=AI 편곡");
            if self.quartet {
                cmd.arg("--piano-quartet");
            }
            run(&mut cmd)?;
        }
        let first = stage3.join("arranged.amm");
        if !ami.exists() {
            update("AMI 악기를 파트별로 비교하고 내장하는 중");
            let assignments = scripts.path().join("assignments.json");
            fs::write(&assignments, serde_json::to_vec(&self.assignments)?)?;
            run(script(1)?
                .arg(&first)
                .arg(&mix)
                .arg(&ami)
                .arg(env.bank.as_ref().context("AMI 파일을 선택하세요")?)
                .arg("--assignments")
                .arg(assignments))?;
        }
        if !stage5.exists() {
            update("5단계 · 32개 조합에서 음색과 강약이 가까운 편곡을 찾는 중");
            run(script(2)?
                .arg(first)
                .arg(ami.join("arranged.amm"))
                .arg(&mix)
                .arg(stage5))?;
        }
        update("비교 음원 준비 중");
        Album::read(dir)
    }
}

pub enum Progress {
    #[cfg(feature = "ace-flash")]
    Library(String),
    #[cfg(feature = "ace-flash")]
    Connected,
    Step(String),
    Directory(PathBuf),
}

pub const PART_FILES: [&str; 3] = ["before.flac", "added.flac", "part.flac"];

pub enum Comparison {
    Song,
    Part(Option<Box<super::part::Draft>>),
}

pub const MANUAL: usize = 5;

pub struct Album {
    pub dir: PathBuf,
    pub tracks: Vec<Sample>,
    pub comparison: Comparison,
    pub mode: super::part::Mode,
    pub cue: f32,
    pub decisions: Vec<super::part::choice::Decision>,
    pub manual: Option<Manual>,
    pub saved: Vec<(PathBuf, Selection)>,
}
impl Album {
    pub fn automatic(&self) -> Selection {
        Selection::from(
            self.decisions
                .iter()
                .map(|d| d.selected)
                .collect::<Vec<_>>(),
        )
    }

    pub fn common_length(&self) -> f32 {
        self.tracks
            .iter()
            .map(|s| s.frames() as f32 / s.rate as f32)
            .reduce(f32::min)
            .unwrap_or_default()
    }

    pub fn part_files(dir: &Path) -> bool {
        dir.join("added.amm").is_file() && PART_FILES.iter().all(|f| dir.join(f).is_file())
    }

    pub fn latest(root: &Path) -> Result<Self> {
        let dir = fs::read_dir(root)?
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_type().is_ok_and(|ty| ty.is_dir()))
            .map(|entry| entry.path())
            .filter_map(|dir| {
                let name = dir.file_name()?.to_str()?;
                let stamp = if let Some(stamp) = name.strip_prefix("ACE-") {
                    FILES
                        .iter()
                        .all(|f| dir.join(f).is_file())
                        .then_some(stamp)?
                } else {
                    let stamp = name.strip_prefix("Part-")?;
                    Self::part_files(&dir).then_some(stamp)?
                };
                Some((stamp.to_owned(), dir))
            })
            .max()
            .context("이 저장 위치에 완료된 비교 결과가 없습니다.")?
            .1;
        Self::read(dir)
    }

    pub fn read(dir: PathBuf) -> Result<Self> {
        let requested = dir.join("selection.json").is_file().then_some(dir.clone());
        let dir = if requested.is_some() {
            dir.parent()
                .context("자동 선택 원본 폴더를 찾을 수 없습니다.")?
                .to_owned()
        } else {
            dir
        };
        // Reopened results have no live editor revision. They can be auditioned
        // and must pass a fresh backing-score check before making a draft.
        let (files, comparison): (&[&str], _) = if Self::part_files(&dir) {
            (&PART_FILES, Comparison::Part(None))
        } else {
            (&FILES, Comparison::Song)
        };
        let mut tracks = files
            .iter()
            .map(|file| crate::sample_import::read(&dir.join(file)))
            .collect::<Result<Vec<_>>>()?;
        if matches!(comparison, Comparison::Part(_)) && dir.join("lego.flac").is_file() {
            tracks.push(crate::sample_import::read(&dir.join("lego.flac"))?);
        }
        let mut mode = super::part::Mode::Add;
        let mut cue = 0.;
        let mut decisions = Vec::new();
        if matches!(comparison, Comparison::Part(_))
            && let Ok(file) = fs::File::open(dir.join("request.json"))
        {
            #[derive(serde::Deserialize, Default)]
            #[serde(default)]
            struct Request {
                mode: super::part::Mode,
                seconds: Option<[f32; 2]>,
                decisions: Vec<super::part::choice::Decision>,
            }
            let request: Request = serde_json::from_reader(file).unwrap_or_default();
            mode = request.mode;
            decisions = request.decisions;
            if !decisions.is_empty() {
                ensure!(tracks.len() == 3, "자동 선택 비교 파일 구성을 확인하세요.");
                for file in ["flash-mix.flac", "lego-mix.flac"] {
                    tracks.push(crate::sample_import::read(&dir.join(file))?);
                }
            }
            if let Some([start, _]) = request.seconds {
                cue = (start - 1.)
                    .max(0.)
                    .min(tracks[0].frames() as f32 / tracks[0].rate as f32);
            }
        }
        let mut saved = Vec::new();
        if !decisions.is_empty() {
            for entry in fs::read_dir(&dir)?.flatten() {
                if entry.file_name().to_string_lossy().starts_with("Mix-")
                    && entry.file_type().is_ok_and(|kind| kind.is_dir())
                    && let Ok(picks) = Manual::choices(&entry.path(), decisions.len())
                {
                    saved.push((entry.path(), picks));
                }
            }
            saved.sort_by(|a, b| a.0.cmp(&b.0));
        }
        let manual = if let Some(path) = requested {
            let (mix, sample) = Manual::read(path, decisions.len())?;
            tracks.push(sample);
            Some(mix)
        } else {
            None
        };
        Ok(Self {
            saved,
            manual,
            mode,
            decisions,
            cue,
            dir,
            tracks,
            comparison,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(all(unix, feature = "ace-flash"))]
    #[test]
    fn flash_setup_calls_the_selected_cli_only_for_flash() -> Result<()> {
        use std::os::unix::fs::PermissionsExt;
        // 모의 CLI만 실행해 실제 모델 요청 없이 환경 확인과 다운로드를 구분한다.
        let dir = tempfile::tempdir()?;
        let cli = dir.path().join("ace cli");
        fs::write(
            &cli,
            r#"#!/bin/sh
echo "$*" >> "$0.log"
echo '{"running":false,"remaining_bytes":1}'
"#,
        )?;
        fs::set_permissions(&cli, fs::Permissions::from_mode(0o700))?;
        let mut env = Environment {
            cli: Some(cli.clone()),
            ..Default::default()
        };
        env.detect_flash(cli)?;
        let log = dir.path().join("ace cli.log");
        assert_eq!(
            fs::read_to_string(&log)?.lines().collect::<Vec<_>>(),
            ["--version", "hardware --json", "ps --json"]
        );
        env.setup()?;
        assert!(
            fs::read_to_string(log)?
                .ends_with("setup --model flash --json\ndownload --model flash --json\n")
        );
        Ok(())
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn lego_uses_private_rocm_libraries_for_the_child_only() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().to_owned();
        let lib = root.join(".venv/lib/python3.12/site-packages/torch/lib");
        fs::create_dir_all(&lib)?;
        fs::write(lib.join("libcaffe2_nvrtc.so"), [])?;
        let lego = Lego {
            python: root.join(".venv/bin/python"),
            root,
        };
        let command = lego.command()?;
        let path = command
            .get_envs()
            .find(|(k, _)| *k == "LD_LIBRARY_PATH")
            .and_then(|(_, v)| v)
            .unwrap();
        assert_eq!(env::split_paths(path).next(), Some(lib));
        assert!(
            command
                .get_envs()
                .any(|(k, v)| k == "PYTHONPATH" && v.is_none())
        );
        Ok(())
    }

    #[test]
    fn lego_requires_its_own_runtime_and_base_weights() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().to_path_buf();
        for name in [
            "bin/python",
            "acestep/handler.py",
            "checkpoints/acestep-v15-base/silence_latent.pt",
            "checkpoints/vae/diffusion_pytorch_model.safetensors",
            "checkpoints/Qwen3-Embedding-0.6B/model.safetensors",
        ] {
            let file = root.join(name);
            fs::create_dir_all(file.parent().unwrap())?;
            fs::write(file, [])?;
        }
        assert!(Lego::at(root.clone()).is_none());
        fs::write(
            root.join("checkpoints/acestep-v15-base/model.safetensors"),
            [],
        )?;
        assert_eq!(
            Lego::at(root.clone()).unwrap().python,
            root.join("bin/python")
        );
        Ok(())
    }

    #[test]
    #[cfg(feature = "ace-flash")]
    fn prompt_includes_pinned_names_without_interpreting_arguments() {
        let mut song = Song {
            prompt: "--cover file.mp3".into(),
            ..Song::default()
        };
        song.assignments
            .insert("wind".into(), ("test.ami".into(), 1, "나무 피리".into()));
        let prompt = song.description();
        assert!(!prompt.starts_with('-'));
        assert!(prompt.contains("4/4") && prompt.contains("wind: 나무 피리"));
        song.quartet = true;
        assert!(song.description().contains("jazz bass"));
    }

    #[test]
    #[cfg(feature = "ace-flash")]
    fn retry_does_not_modify_incomplete_output_or_start_the_model() {
        let dir = tempfile::tempdir().unwrap();
        let mix = dir.path().join(FILES[0]);
        fs::write(&mix, b"original").unwrap();
        let (tx, _rx) = std::sync::mpsc::channel();
        let result = Song::default().make(&Environment::default(), tx, Some(dir.path().into()));
        assert!(result.err().unwrap().to_string().contains("ABC"));
        assert_eq!(fs::read(mix).unwrap(), b"original");
    }
}
