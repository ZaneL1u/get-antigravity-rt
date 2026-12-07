//! Accounts persisted as JSON, shared by the GUI and the `gar` CLI.
//!
//! Every write is a locked read-modify-write (`accounts.lock` + atomic rename),
//! so both programs can run at the same time without clobbering each other.

use crate::google::{ModelQuota, QuotaGroup};
use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Same as the Tauri bundle identifier → GUI and CLI share one data dir.
pub const APP_IDENTIFIER: &str = "io.github.get-antigravity-rt";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum AccountStatus {
    #[default]
    Unknown,
    Ok,
    /// refresh token revoked / expired
    Invalid,
    /// 403 from Cloud Code (banned / needs verification / region)
    Forbidden,
    /// RT works, but Google won't grant this account an Antigravity tier (region etc.)
    Ineligible,
    /// transient error (network etc.)
    Error,
}

impl AccountStatus {
    pub fn label(&self) -> &'static str {
        match self {
            AccountStatus::Ok => "正常",
            AccountStatus::Invalid => "RT 失效",
            AccountStatus::Forbidden => "受限",
            AccountStatus::Ineligible => "无资格",
            AccountStatus::Error => "检测失败",
            AccountStatus::Unknown => "未检测",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct QuotaSnapshot {
    pub fetched_at: i64,
    pub groups: Vec<QuotaGroup>,
    pub models: Vec<ModelQuota>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Account {
    pub id: String,
    pub email: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub picture: Option<String>,
    pub refresh_token: String,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub tier: Option<String>,
    #[serde(default)]
    pub raw_tier: Option<String>,
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub status: AccountStatus,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub quota: Option<QuotaSnapshot>,
    pub created_at: i64,
    pub updated_at: i64,
    /// last time the RT was obtained via OAuth (or imported)
    pub authorized_at: i64,
    #[serde(default)]
    pub checked_at: Option<i64>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct StoreFile {
    version: u32,
    accounts: Vec<Account>,
}

#[derive(Debug, Clone)]
pub struct Store {
    path: PathBuf,
}

/// `<data dir>/io.github.get-antigravity-rt/accounts.json`
/// (macOS: ~/Library/Application Support, Windows: %APPDATA%, Linux: ~/.local/share).
/// `GAR_HOME` overrides the directory.
pub fn default_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("GAR_HOME").filter(|p| !p.is_empty()) {
        return PathBuf::from(p);
    }
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP_IDENTIFIER)
}

impl Store {
    pub fn open_default() -> Self {
        Self::new(default_dir().join("accounts.json"))
    }

    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn mtime(&self) -> Option<SystemTime> {
        std::fs::metadata(&self.path).and_then(|m| m.modified()).ok()
    }

    /// Snapshot of all accounts (no lock needed: writes are atomic renames).
    pub fn load(&self) -> Vec<Account> {
        std::fs::read_to_string(&self.path)
            .ok()
            .and_then(|s| serde_json::from_str::<StoreFile>(&s).ok())
            .map(|f| f.accounts)
            .unwrap_or_default()
    }

    pub fn get(&self, id: &str) -> Option<Account> {
        self.load().into_iter().find(|a| a.id == id)
    }

    /// Locked read-modify-write.
    pub fn update<R>(&self, f: impl FnOnce(&mut Vec<Account>) -> R) -> Result<R, String> {
        let dir = self.path.parent().map(Path::to_path_buf).unwrap_or_default();
        std::fs::create_dir_all(&dir).map_err(|e| format!("无法创建数据目录：{e}"))?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(self.path.with_extension("lock"))
            .map_err(|e| format!("无法打开锁文件：{e}"))?;
        lock.lock().map_err(|e| format!("加锁失败：{e}"))?;
        let mut accounts = self.load();
        let out = f(&mut accounts);
        let res = self.write(&accounts);
        let _ = File::unlock(&lock);
        res.map(|_| out)
    }

    fn write(&self, accounts: &[Account]) -> Result<(), String> {
        let data = serde_json::to_string_pretty(&StoreFile {
            version: 1,
            accounts: accounts.to_vec(),
        })
        .map_err(|e| e.to_string())?;
        let tmp = self.path.with_extension(format!("json.{}.tmp", std::process::id()));
        std::fs::write(&tmp, data).map_err(|e| format!("写入失败：{e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
        }
        std::fs::rename(&tmp, &self.path).map_err(|e| format!("写入失败：{e}"))
    }
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
