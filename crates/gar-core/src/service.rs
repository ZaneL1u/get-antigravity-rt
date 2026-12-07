//! High-level operations shared by GUI and CLI.

use crate::google::{self, ApiError, TokenResponse, UserInfo};
use crate::store::{now_ms, Account, AccountStatus, QuotaSnapshot, Store};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Mutex;

/// In-memory access token cache: account id -> (token, expires_at_ms).
#[derive(Default)]
pub struct TokenCache(Mutex<HashMap<String, (String, i64)>>);

impl TokenCache {
    pub fn put(&self, id: &str, token: &str, expires_in: i64) {
        let exp = now_ms() + expires_in.max(60) * 1000;
        self.0.lock().unwrap().insert(id.to_string(), (token.to_string(), exp));
    }
    pub fn get(&self, id: &str) -> Option<String> {
        self.0
            .lock()
            .unwrap()
            .get(id)
            .filter(|(_, exp)| *exp > now_ms() + 60_000)
            .map(|(t, _)| t.clone())
    }
    pub fn remove(&self, id: &str) {
        self.0.lock().unwrap().remove(id);
    }
}

/// Insert or update an account by email (case-insensitive).
pub fn upsert(store: &Store, info: &UserInfo, refresh_token: &str) -> Result<(Account, bool), String> {
    let email = info.email.trim().to_string();
    store.update(|accounts| {
        let now = now_ms();
        if let Some(acc) = accounts.iter_mut().find(|a| a.email.eq_ignore_ascii_case(&email)) {
            acc.refresh_token = refresh_token.to_string();
            if info.name.is_some() {
                acc.name = info.name.clone();
            }
            if info.picture.is_some() {
                acc.picture = info.picture.clone();
            }
            acc.status = AccountStatus::Unknown;
            acc.last_error = None;
            acc.authorized_at = now;
            acc.updated_at = now;
            (acc.clone(), false)
        } else {
            let acc = Account {
                id: uuid::Uuid::new_v4().to_string(),
                email: email.clone(),
                name: info.name.clone(),
                picture: info.picture.clone(),
                refresh_token: refresh_token.to_string(),
                created_at: now,
                updated_at: now,
                authorized_at: now,
                ..Default::default()
            };
            accounts.insert(0, acc.clone());
            (acc, true)
        }
    })
}

/// Turn an OAuth token response into a saved account.
pub async fn save_oauth_tokens(store: &Store, cache: &TokenCache, tokens: TokenResponse) -> Result<Account, String> {
    let refresh_token = tokens
        .refresh_token
        .clone()
        .ok_or("Google 没有返回 refresh_token（请在授权页勾选全部权限后重试）")?;
    let info = match google::userinfo(&tokens.access_token).await {
        Ok(i) if !i.email.is_empty() => i,
        _ => UserInfo {
            email: tokens
                .id_token
                .as_deref()
                .and_then(google::email_from_id_token)
                .unwrap_or_default(),
            ..Default::default()
        },
    };
    if info.email.is_empty() {
        return Err("无法识别账号邮箱".into());
    }
    let (acc, _) = upsert(store, &info, &refresh_token)?;
    cache.put(&acc.id, &tokens.access_token, tokens.expires_in);
    Ok(acc)
}

#[derive(Debug, Serialize)]
pub struct ImportFailure {
    pub token: String,
    pub error: String,
}

#[derive(Debug, Serialize, Default)]
pub struct ImportResult {
    pub added: usize,
    pub updated: usize,
    pub failed: Vec<ImportFailure>,
}

/// Validate refresh tokens by exchanging them, then upsert by email.
pub async fn import_refresh_tokens(store: &Store, cache: &TokenCache, tokens: Vec<String>) -> Result<ImportResult, String> {
    let mut res = ImportResult::default();
    let mut seen = std::collections::HashSet::new();
    for rt in tokens.into_iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) {
        if !seen.insert(rt.clone()) {
            continue;
        }
        let preview = mask_token(&rt);
        let tok = match google::refresh_access_token(&rt).await {
            Ok(t) => t,
            Err(e) => {
                res.failed.push(ImportFailure { token: preview, error: e.to_string() });
                continue;
            }
        };
        let info = match google::userinfo(&tok.access_token).await {
            Ok(i) if !i.email.is_empty() => i,
            Ok(_) => {
                res.failed.push(ImportFailure { token: preview, error: "无法获取邮箱".into() });
                continue;
            }
            Err(e) => {
                res.failed.push(ImportFailure { token: preview, error: e.to_string() });
                continue;
            }
        };
        let final_rt = tok.refresh_token.clone().unwrap_or(rt);
        let (acc, added) = upsert(store, &info, &final_rt)?;
        cache.put(&acc.id, &tok.access_token, tok.expires_in);
        if added {
            res.added += 1
        } else {
            res.updated += 1
        }
    }
    Ok(res)
}

/// Fresh access token (cached until ~1 min before expiry).
pub async fn access_token(store: &Store, cache: &TokenCache, id: &str) -> Result<String, String> {
    if let Some(t) = cache.get(id) {
        return Ok(t);
    }
    let rt = store.get(id).map(|a| a.refresh_token).ok_or("账号不存在")?;
    let tok = google::refresh_access_token(&rt).await.map_err(|e| e.to_string())?;
    cache.put(id, &tok.access_token, tok.expires_in);
    Ok(tok.access_token)
}

fn patch(store: &Store, id: &str, f: impl FnOnce(&mut Account)) -> Result<Account, String> {
    store
        .update(|accounts| {
            accounts.iter_mut().find(|a| a.id == id).map(|a| {
                f(a);
                a.clone()
            })
        })?
        .ok_or_else(|| "账号不存在".to_string())
}

/// Validate RT, refresh profile / project / tier / quota (5h + 7d summary + per-model).
pub async fn refresh_account(store: &Store, cache: &TokenCache, id: &str) -> Result<Account, String> {
    let acc = store.get(id).ok_or("账号不存在")?;
    let finish = |status: AccountStatus, err: Option<String>, extra: Box<dyn FnOnce(&mut Account) + Send>| {
        patch(store, id, |a| {
            a.status = status;
            a.last_error = err;
            a.checked_at = Some(now_ms());
            extra(a);
        })
    };

    // 1. access token
    let at = match cache.get(id) {
        Some(t) => t,
        None => match google::refresh_access_token(&acc.refresh_token).await {
            Ok(tok) => {
                cache.put(id, &tok.access_token, tok.expires_in);
                if let Some(new_rt) = tok.refresh_token.clone() {
                    let _ = patch(store, id, |a| a.refresh_token = new_rt);
                }
                tok.access_token
            }
            Err(e @ ApiError::InvalidGrant(_)) => {
                return finish(AccountStatus::Invalid, Some(e.to_string()), Box::new(|_| {}))
            }
            Err(e) => return finish(AccountStatus::Error, Some(e.to_string()), Box::new(|_| {})),
        },
    };

    // 2. profile (best effort)
    let profile = if acc.name.is_none() || acc.picture.is_none() {
        google::userinfo(&at).await.ok()
    } else {
        None
    };

    // 3. project + tier
    let mut project_id = acc.project_id.clone();
    let mut tier = None;
    let mut raw_tier = None;
    match google::load_code_assist(&at).await {
        Ok(p) if p.tier.is_none() && !p.ineligible.is_empty() => {
            // RT is fine; Google just won't give this account a tier → quota calls would 403
            let msg = google::explain_ineligible(&p.ineligible[0]);
            return finish(
                AccountStatus::Ineligible,
                Some(msg),
                Box::new(move |a| {
                    a.tier = None;
                    a.raw_tier = None;
                    if let Some(prof) = profile {
                        a.name = prof.name.or(a.name.take());
                        a.picture = prof.picture.or(a.picture.take());
                    }
                }),
            );
        }
        Ok(p) => {
            if p.project_id.is_some() {
                project_id = p.project_id;
            }
            tier = p.tier;
            raw_tier = p.raw_tier;
        }
        Err(e @ ApiError::Forbidden(_)) => {
            return finish(AccountStatus::Forbidden, Some(e.to_string()), Box::new(|_| {}))
        }
        Err(_) => {}
    }

    // 4. quota
    let (summary, models) = tokio::join!(
        google::quota_summary(&at, project_id.as_deref()),
        google::available_models(&at, project_id.as_deref())
    );
    let forbidden = [summary.as_ref().err(), models.as_ref().err()]
        .into_iter()
        .flatten()
        .find(|e| matches!(e, ApiError::Forbidden(_)))
        .map(|e| e.to_string());
    let (status, err) = if let Some(f) = forbidden {
        (AccountStatus::Forbidden, Some(f))
    } else {
        match (&summary, &models) {
            (Err(a), Err(_)) => (AccountStatus::Error, Some(a.to_string())),
            _ => (AccountStatus::Ok, None),
        }
    };
    let groups = summary.ok();
    let models = models.ok();

    finish(
        status,
        err,
        Box::new(move |a| {
            if let Some(p) = profile {
                a.name = p.name.or(a.name.take());
                a.picture = p.picture.or(a.picture.take());
            }
            if project_id.is_some() {
                a.project_id = project_id;
            }
            if tier.is_some() {
                a.tier = tier;
                a.raw_tier = raw_tier;
            }
            if groups.is_some() || models.is_some() {
                let prev = a.quota.take().unwrap_or_default();
                a.quota = Some(QuotaSnapshot {
                    fetched_at: now_ms(),
                    groups: groups.unwrap_or(prev.groups),
                    models: models.unwrap_or(prev.models),
                });
            }
        }),
    )
}

pub fn set_archived(store: &Store, ids: &[String], archived: bool) -> Result<(), String> {
    store.update(|accounts| {
        let now = now_ms();
        for a in accounts.iter_mut().filter(|a| ids.contains(&a.id)) {
            a.archived = archived;
            a.updated_at = now;
        }
    })
}

pub fn delete_accounts(store: &Store, ids: &[String]) -> Result<(), String> {
    store.update(|accounts| accounts.retain(|a| !ids.contains(&a.id)))
}

pub fn update_note(store: &Store, id: &str, note: String) -> Result<(), String> {
    patch(store, id, |a| {
        a.note = note;
        a.updated_at = now_ms();
    })
    .map(|_| ())
}

pub fn mask_token(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    if c.len() <= 16 {
        return s.to_string();
    }
    format!(
        "{}…{}",
        c[..10].iter().collect::<String>(),
        c[c.len() - 6..].iter().collect::<String>()
    )
}
