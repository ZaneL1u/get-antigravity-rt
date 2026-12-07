//! Accounts persisted as JSON in the app data dir.

use crate::google::{ModelQuota, QuotaGroup};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "snake_case")]
pub enum AccountStatus {
    #[default]
    Unknown,
    Ok,
    /// refresh token revoked / expired
    Invalid,
    /// 403 from Cloud Code (banned / needs verification / region)
    Forbidden,
    /// transient error (network etc.)
    Error,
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

pub struct Store {
    path: PathBuf,
    pub accounts: Vec<Account>,
}

impl Store {
    pub fn load(path: PathBuf) -> Self {
        let accounts = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<StoreFile>(&s).ok())
            .map(|f| f.accounts)
            .unwrap_or_default();
        Self { path, accounts }
    }

    pub fn save(&self) -> Result<(), String> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let data = serde_json::to_string_pretty(&StoreFile {
            version: 1,
            accounts: self.accounts.clone(),
        })
        .map_err(|e| e.to_string())?;
        // atomic-ish write
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(&tmp, data).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
        }
        std::fs::rename(&tmp, &self.path).map_err(|e| e.to_string())
    }

    pub fn path(&self) -> &PathBuf {
        &self.path
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut Account> {
        self.accounts.iter_mut().find(|a| a.id == id)
    }

    pub fn get(&self, id: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id == id)
    }
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
