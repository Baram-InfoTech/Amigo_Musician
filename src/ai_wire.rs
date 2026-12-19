//! MCP와 편집기가 공유하는 계약. 모델이 보낸 파일 경로나 실행 코드는 받지 않는다.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const MAX_REQUEST: u64 = 64 * 1024;
pub const MAX_REPLY: u64 = 2 * 1024 * 1024;
pub fn endpoint() -> anyhow::Result<PathBuf> {
    #[cfg(windows)]
    let dir = PathBuf::from(
        std::env::var_os("LOCALAPPDATA").ok_or_else(|| anyhow::anyhow!("LOCALAPPDATA missing"))?,
    );
    #[cfg(not(windows))]
    let dir = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .filter(|p| p.is_absolute())
        .ok_or_else(|| anyhow::anyhow!("Missing user data directory"))?;
    Ok(dir.join("amigo-suite/musician-mcp.json"))
}

#[derive(Serialize, Deserialize)]
pub struct Endpoint {
    pub port: u16,
    pub token: String,
}

#[derive(Deserialize, Serialize, JsonSchema, Clone, Debug)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Edit {
    AddNote {
        track: String,
        at: f64,
        len: f64,
        key: u8,
        strength: f32,
    },
    /// Note indices always refer to get_region on the base revision.
    UpdateNote {
        track: String,
        index: usize,
        at: Option<f64>,
        len: Option<f64>,
        key: Option<u8>,
        strength: Option<f32>,
    },
    DeleteNote {
        track: String,
        index: usize,
    },
    /// Whole track gain, 0..200 percent.
    Volume {
        track: String,
        percent: u8,
    },
    /// Whole track ensemble size, 1..16.
    Ensemble {
        track: String,
        players: u8,
    },
    /// Automation points persist until changed. Include anchors and restoration as needed.
    VolumePoint {
        track: String,
        at: f64,
        percent: f32,
        easing: Curve,
    },
    EnsemblePoint {
        track: String,
        at: f64,
        players: u8,
        easing: Curve,
    },
}
#[derive(Deserialize, Serialize, JsonSchema, Clone, Debug)]
pub enum Curve {
    Linear,
    Ease,
    EaseIn,
    EaseOut,
    EaseInOut,
    Spring,
    Elastic,
    Bounce,
    Back,
    Jump,
}

#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Empty {}
#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Region {
    pub revision: String,
    pub track: String,
    pub start: f64,
    pub end: f64,
    /// Offset into matching notes, pages of 256.
    pub offset: Option<usize>,
    /// Offset into all relevant controls including those outside the requested beats.
    pub control_offset: Option<usize>,
}
#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    pub revision: String,
    pub label: String,
    pub edits: Vec<Edit>,
}
#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Render {
    pub revision: String,
    pub preview_id: Option<String>,
    pub start: f64,
    pub end: f64,
}
#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Review {
    pub revision: String,
    pub preview_id: String,
}

/// One request opens the existing composition form. Generation and application require separate clicks.
#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Composition {
    pub revision: String,
    #[schemars(length(min = 1, max = 1000))]
    pub prompt: String,
    pub seed: Option<u32>,
    pub target: CompositionTarget,
}

#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum CompositionTarget {
    /// New instrumental piece, Flash only.
    Song {
        #[schemars(range(min = 30, max = 180))]
        seconds: u32,
        jazz_quartet: bool,
    },
    /// New part using an existing melodic instrument (I1, I2, ...).
    Add {
        engine: Generator,
        instrument: String,
    },
    /// Replace fully contained notes in [start, end), in beats.
    Rewrite {
        engine: Generator,
        track: String,
        start: f64,
        end: f64,
    },
}

#[derive(Deserialize, Serialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum Generator {
    Lego,
    Flash,
}
