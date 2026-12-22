use chrono::DateTime;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::{
    fs::File,
    io::{self, BufRead, BufReader, Read},
    path::Path,
};

pub type Counts = [u64; 4];
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
pub const MAX: u64 = 1_000_000_000_000;

pub struct Keys(pub Vec<u8>);
impl Keys {
    pub fn id(&self, scope: &str, value: &str) -> String {
        self.bytes(scope, value.as_bytes())
    }
    pub fn bytes(&self, scope: &str, value: &[u8]) -> String {
        if value.is_empty() {
            return String::new();
        }
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.0).unwrap();
        mac.update(scope.as_bytes());
        mac.update(&[0]);
        mac.update(value);
        mac.finalize().into_bytes()[..16]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }
}

pub fn model(name: &str) -> String {
    let name = name.trim();
    if name.len() <= 200
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".:_-/".contains(&c))
        && !name.starts_with("sk-")
    {
        name.to_owned()
    } else {
        String::new()
    }
}
pub fn timestamp(s: &str) -> Option<i64> {
    DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|t| t.timestamp_micros())
        .filter(|t| *t > 0)
}
#[derive(Copy, Clone, Serialize, Deserialize, Debug, PartialEq, Eq, Hash, Default)]
pub enum Channel {
    #[default]
    Codex,
    Desktop,
    Insiders,
    #[serde(rename = "CLI")]
    Cli,
}
impl Channel {
    pub fn source(self) -> &'static str {
        if self == Self::Codex {
            "Codex"
        } else {
            "Antigravity"
        }
    }
}

#[derive(Clone, Serialize, Deserialize, Default, Debug)]
pub struct Batch {
    pub session: String,
    pub parent: String,
    pub parent_thread: String,
    #[serde(default)]
    pub meter: String,
    #[serde(default)]
    pub history_base: String,
    pub channel: Channel,
    pub calls: Vec<Call>,
    pub invalid: usize,
    pub unsupported: bool,
}
#[derive(Clone, Serialize, Deserialize, Default, Debug)]
pub struct Call {
    pub key: String,
    pub turn: String,
    pub checkpoint: String,
    pub interval: String,
    pub legacy: bool,
    pub implicit_turn: bool,
    pub at: i64,
    pub updated: i64,
    pub model: String,
    pub counts: Counts,
    pub reasoning: Option<u64>,
    pub unknown: bool,
    pub basis: String,
    pub pending: bool,
}

impl Call {
    pub fn same_usage(&self, counts: Counts, reasoning: Option<u64>) -> bool {
        self.counts == counts && self.reasoning.zip(reasoning).is_none_or(|(a, b)| a == b)
    }
}

// 不把异常行、源路径或数据库错误带进诊断信息或 IPC。
pub fn lines(path: &Path, mut consume: impl FnMut(&[u8], bool) -> Result<()>) -> Result<()> {
    const LIMIT: u64 = 16 * 1024 * 1024;
    let f = File::open(path)?;
    let stream: Box<dyn Read> = if path.extension().is_some_and(|v| v == "zst") {
        let mut decoder = zstd::Decoder::new(f)?;
        decoder.window_log_max(27)?;
        Box::new(decoder)
    } else {
        Box::new(f)
    };
    let mut reader = BufReader::with_capacity(65536, stream);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        let n = reader
            .by_ref()
            .take(LIMIT + 1)
            .read_until(b'\n', &mut buf)?;
        if n == 0 {
            break;
        }
        if n as u64 > LIMIT {
            return Err(io::Error::from(io::ErrorKind::InvalidData).into());
        }
        let tail = buf.last() != Some(&b'\n');
        if !buf.trim_ascii().is_empty() {
            consume(&buf, tail)?
        }
    }
    Ok(())
}
