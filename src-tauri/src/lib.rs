mod cli_install;

use gar_core::service::{self, ImportResult, TokenCache};
use gar_core::{oauth, Account, Store};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{Emitter, Manager, State};
use tokio::sync::oneshot;

struct AppState {
    store: Store,
    cache: TokenCache,
    pending: tokio::sync::Mutex<Option<oauth::PendingFlow>>,
    cancel: Mutex<Option<oneshot::Sender<()>>>,
    cli: Mutex<cli_install::CliStatus>,
}

type CmdResult<T> = Result<T, String>;

// ---------------- OAuth ----------------

#[tauri::command]
async fn oauth_start(state: State<'_, AppState>, login_hint: Option<String>) -> CmdResult<String> {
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
    let flow = state.pending.lock().await.take().ok_or("没有进行中的授权")?;
    let tokens = oauth::wait(flow).await?;
    state.cancel.lock().unwrap().take();
    service::save_oauth_tokens(&state.store, &state.cache, tokens).await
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
    state.store.load()
}

#[tauri::command]
fn data_path(state: State<'_, AppState>) -> String {
    state.store.path().display().to_string()
}

#[tauri::command]
fn set_archived(state: State<'_, AppState>, ids: Vec<String>, archived: bool) -> CmdResult<()> {
    service::set_archived(&state.store, &ids, archived)
}

#[tauri::command]
fn delete_accounts(state: State<'_, AppState>, ids: Vec<String>) -> CmdResult<()> {
    for id in &ids {
        state.cache.remove(id);
    }
    service::delete_accounts(&state.store, &ids)
}

#[tauri::command]
fn update_note(state: State<'_, AppState>, id: String, note: String) -> CmdResult<()> {
    service::update_note(&state.store, &id, note)
}

#[tauri::command]
async fn import_refresh_tokens(state: State<'_, AppState>, tokens: Vec<String>) -> CmdResult<ImportResult> {
    service::import_refresh_tokens(&state.store, &state.cache, tokens).await
}

#[tauri::command]
async fn refresh_account(state: State<'_, AppState>, id: String) -> CmdResult<Account> {
    service::refresh_account(&state.store, &state.cache, &id).await
}

#[tauri::command]
async fn get_access_token(state: State<'_, AppState>, id: String) -> CmdResult<String> {
    service::access_token(&state.store, &state.cache, &id).await
}

#[tauri::command]
fn write_text_file(path: String, contents: String) -> CmdResult<()> {
    std::fs::write(&path, contents).map_err(|e| format!("写入失败：{e}"))
}

#[tauri::command]
fn read_text_file(path: String) -> CmdResult<String> {
    std::fs::read_to_string(&path).map_err(|e| format!("读取失败：{e}"))
}

#[tauri::command]
fn cli_status(state: State<'_, AppState>) -> cli_install::CliStatus {
    state.cli.lock().unwrap().clone()
}

#[tauri::command]
fn install_cli(state: State<'_, AppState>) -> cli_install::CliStatus {
    let s = cli_install::install();
    *state.cli.lock().unwrap() = s.clone();
    s
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let store = Store::open_default();
            let watch = store.clone();
            app.manage(AppState {
                store,
                cache: TokenCache::default(),
                pending: tokio::sync::Mutex::new(None),
                cancel: Mutex::new(None),
                cli: Mutex::new(cli_install::install()),
            });

            // Sync with the `gar` CLI: notify the UI whenever accounts.json changes.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let mut last = watch.mtime();
                loop {
                    std::thread::sleep(Duration::from_millis(800));
                    let now = watch.mtime();
                    if now != last {
                        last = now;
                        let _ = handle.emit("store-changed", ());
                    }
                }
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
            cli_status,
            install_cli,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
