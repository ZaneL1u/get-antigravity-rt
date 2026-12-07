mod google;
mod oauth;
mod store;

use google::{ApiError, UserInfo};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Mutex;
use store::{now_ms, Account, AccountStatus, QuotaSnapshot, Store};
use tauri::{Manager, State};
use tokio::sync::oneshot;

struct AppState {
    store: Mutex<Store>,
    /// account id -> (access_token, expires_at_ms); memory only
    tokens: Mutex<HashMap<String, (String, i64)>>,
    pending: tokio::sync::Mutex<Option<oauth::PendingFlow>>,
    cancel: Mutex<Option<oneshot::Sender<()>>>,
}

type CmdResult<T> = Result<T, String>;

fn upsert(state: &AppState, info: &UserInfo, refresh_token: &str) -> CmdResult<Account> {
    let mut store = state.store.lock().unwrap();
    let now = now_ms();
    let email = info.email.trim().to_string();
    let acc = if let Some(acc) = store
        .accounts
        .iter_mut()
        .find(|a| a.email.eq_ignore_ascii_case(&email))
    {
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
        acc.clone()
    } else {
        let acc = Account {
            id: uuid::Uuid::new_v4().to_string(),
            email,
            name: info.name.clone(),
            picture: info.picture.clone(),
            refresh_token: refresh_token.to_string(),
            created_at: now,
            updated_at: now,
            authorized_at: now,
            ..Default::default()
        };
        store.accounts.insert(0, acc.clone());
        acc
    };
    store.save()?;
    Ok(acc)
}

fn cache_token(state: &AppState, id: &str, at: &str, expires_in: i64) {
    let exp = now_ms() + expires_in.max(60) * 1000;
    state
        .tokens
        .lock()
        .unwrap()
        .insert(id.to_string(), (at.to_string(), exp));
}

// ---------------- OAuth ----------------

#[tauri::command]
async fn oauth_start(state: State<'_, AppState>, login_hint: Option<String>) -> CmdResult<String> {
    // cancel any previous flow
    if let Some(tx) = state.cancel.lock().unwrap().take() {
        let _ = tx.send(());
    }
    let (flow, url, tx) = oauth::prepare(login_hint.as_deref()).await?;
    *state.pending.lock().await = Some(flow);
    *state.cancel.lock().unwrap() = Some(tx);
    Ok(url)
}

#[tauri::command]
async fn oauth_wait(state: State<'_, AppState>) -> CmdResult<Account> {
    let flow = state
        .pending
        .lock()
        .await
        .take()
        .ok_or("没有进行中的授权")?;
    let tokens = oauth::wait(flow).await?;
    state.cancel.lock().unwrap().take();

    let refresh_token = tokens
        .refresh_token
        .clone()
        .ok_or("Google 没有返回 refresh_token（请在授权页重新勾选所有权限）")?;
    let info = match google::userinfo(&tokens.access_token).await {
        Ok(i) => i,
        Err(_) => UserInfo {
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
    let acc = upsert(&state, &info, &refresh_token)?;
    cache_token(&state, &acc.id, &tokens.access_token, tokens.expires_in);
    Ok(acc)
}

#[tauri::command]
fn oauth_cancel(state: State<'_, AppState>) {
    if let Some(tx) = state.cancel.lock().unwrap().take() {
        let _ = tx.send(());
    }
}

// ---------------- Accounts ----------------

#[tauri::command]
fn list_accounts(state: State<'_, AppState>) -> Vec<Account> {
    state.store.lock().unwrap().accounts.clone()
}

#[tauri::command]
fn data_path(state: State<'_, AppState>) -> String {
    state.store.lock().unwrap().path().display().to_string()
}

#[tauri::command]
fn set_archived(state: State<'_, AppState>, ids: Vec<String>, archived: bool) -> CmdResult<()> {
    let mut store = state.store.lock().unwrap();
    let now = now_ms();
    for a in store.accounts.iter_mut().filter(|a| ids.contains(&a.id)) {
        a.archived = archived;
        a.updated_at = now;
    }
    store.save()
}

#[tauri::command]
fn delete_accounts(state: State<'_, AppState>, ids: Vec<String>) -> CmdResult<()> {
    let mut store = state.store.lock().unwrap();
    store.accounts.retain(|a| !ids.contains(&a.id));
    let mut t = state.tokens.lock().unwrap();
    for id in &ids {
        t.remove(id);
    }
    store.save()
}

#[tauri::command]
fn update_note(state: State<'_, AppState>, id: String, note: String) -> CmdResult<()> {
    let mut store = state.store.lock().unwrap();
    let a = store.get_mut(&id).ok_or("账号不存在")?;
    a.note = note;
    a.updated_at = now_ms();
    store.save()
}

#[derive(Serialize)]
struct ImportFailure {
    token: String,
    error: String,
}

#[derive(Serialize)]
struct ImportResult {
    added: usize,
    updated: usize,
    failed: Vec<ImportFailure>,
}

/// Validate refresh tokens by exchanging them, then upsert by email.
#[tauri::command]
async fn import_refresh_tokens(state: State<'_, AppState>, tokens: Vec<String>) -> CmdResult<ImportResult> {
    let mut res = ImportResult { added: 0, updated: 0, failed: vec![] };
    let mut seen = std::collections::HashSet::new();
    for rt in tokens.into_iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) {
        if !seen.insert(rt.clone()) {
            continue;
        }
        let preview = mask(&rt);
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
        let existed = state
            .store
            .lock()
            .unwrap()
            .accounts
            .iter()
            .any(|a| a.email.eq_ignore_ascii_case(&info.email));
        let final_rt = tok.refresh_token.clone().unwrap_or(rt);
        let acc = upsert(&state, &info, &final_rt)?;
        cache_token(&state, &acc.id, &tok.access_token, tok.expires_in);
        if existed {
            res.updated += 1
        } else {
            res.added += 1
        }
    }
    Ok(res)
}

fn mask(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    if c.len() <= 14 {
        return s.to_string();
    }
    format!("{}…{}", c[..8].iter().collect::<String>(), c[c.len() - 4..].iter().collect::<String>())
}

/// Validate RT, refresh profile / project / tier / quota (5h + 7d summary + per-model).
#[tauri::command]
async fn refresh_account(state: State<'_, AppState>, id: String) -> CmdResult<Account> {
    let (rt, mut project_id, need_profile) = {
        let store = state.store.lock().unwrap();
        let a = store.get(&id).ok_or("账号不存在")?;
        (a.refresh_token.clone(), a.project_id.clone(), a.name.is_none() || a.picture.is_none())
    };

    let finish = |status: AccountStatus, err: Option<String>, patch: &dyn Fn(&mut Account)| -> CmdResult<Account> {
        let mut store = state.store.lock().unwrap();
        let a = store.get_mut(&id).ok_or("账号不存在")?;
        a.status = status;
        a.last_error = err;
        a.checked_at = Some(now_ms());
        patch(a);
        let out = a.clone();
        store.save()?;
        Ok(out)
    };

    // 1. access token
    let cached = state
        .tokens
        .lock()
        .unwrap()
        .get(&id)
        .filter(|(_, exp)| *exp > now_ms() + 60_000)
        .map(|(t, _)| t.clone());
    let at = match cached {
        Some(t) => t,
        None => match google::refresh_access_token(&rt).await {
            Ok(tok) => {
                cache_token(&state, &id, &tok.access_token, tok.expires_in);
                if let Some(new_rt) = tok.refresh_token.clone() {
                    let mut store = state.store.lock().unwrap();
                    if let Some(a) = store.get_mut(&id) {
                        a.refresh_token = new_rt;
                    }
                    let _ = store.save();
                }
                tok.access_token
            }
            Err(e @ ApiError::InvalidGrant(_)) => {
                return finish(AccountStatus::Invalid, Some(e.to_string()), &|_| {})
            }
            Err(e) => return finish(AccountStatus::Error, Some(e.to_string()), &|_| {}),
        },
    };

    // 2. profile (best effort)
    let profile = if need_profile { google::userinfo(&at).await.ok() } else { None };

    // 3. project + tier
    let mut tier = None;
    let mut raw_tier = None;
    match google::load_code_assist(&at).await {
        Ok(p) => {
            if p.project_id.is_some() {
                project_id = p.project_id;
            }
            tier = p.tier;
            raw_tier = p.raw_tier;
        }
        Err(e @ ApiError::Forbidden(_)) => {
            return finish(AccountStatus::Forbidden, Some(e.to_string()), &|_| {})
        }
        Err(_) => {}
    }

    // 4. quota
    let pid = project_id.clone();
    let (summary, models) = tokio::join!(
        google::quota_summary(&at, pid.as_deref()),
        google::available_models(&at, pid.as_deref())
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
    finish(status, err, &|a| {
        if let Some(p) = &profile {
            a.name = p.name.clone().or(a.name.clone());
            a.picture = p.picture.clone().or(a.picture.clone());
        }
        if project_id.is_some() {
            a.project_id = project_id.clone();
        }
        if tier.is_some() {
            a.tier = tier.clone();
            a.raw_tier = raw_tier.clone();
        }
        if groups.is_some() || models.is_some() {
            let prev = a.quota.take().unwrap_or_default();
            a.quota = Some(QuotaSnapshot {
                fetched_at: now_ms(),
                groups: groups.clone().unwrap_or(prev.groups),
                models: models.clone().unwrap_or(prev.models),
            });
        }
    })
}

/// Fresh access token for an account (for copying into other tools).
#[tauri::command]
async fn get_access_token(state: State<'_, AppState>, id: String) -> CmdResult<String> {
    if let Some((t, exp)) = state.tokens.lock().unwrap().get(&id) {
        if *exp > now_ms() + 60_000 {
            return Ok(t.clone());
        }
    }
    let rt = state
        .store
        .lock()
        .unwrap()
        .get(&id)
        .map(|a| a.refresh_token.clone())
        .ok_or("账号不存在")?;
    let tok = google::refresh_access_token(&rt).await.map_err(|e| e.to_string())?;
    cache_token(&state, &id, &tok.access_token, tok.expires_in);
    Ok(tok.access_token)
}

#[tauri::command]
fn write_text_file(path: String, contents: String) -> CmdResult<()> {
    std::fs::write(&path, contents).map_err(|e| format!("写入失败：{e}"))
}

#[tauri::command]
fn read_text_file(path: String) -> CmdResult<String> {
    std::fs::read_to_string(&path).map_err(|e| format!("读取失败：{e}"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            let store = Store::load(dir.join("accounts.json"));
            app.manage(AppState {
                store: Mutex::new(store),
                tokens: Mutex::new(HashMap::new()),
                pending: tokio::sync::Mutex::new(None),
                cancel: Mutex::new(None),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            oauth_start,
            oauth_wait,
            oauth_cancel,
            list_accounts,
            data_path,
            set_archived,
            delete_accounts,
            update_note,
            import_refresh_tokens,
            refresh_account,
            get_access_token,
            write_text_file,
            read_text_file,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
