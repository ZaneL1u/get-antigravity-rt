//! gar — Get Antigravity RT command line.

mod tui;

use clap::{Parser, Subcommand};
use gar_core::quota;
use gar_core::service::{self, TokenCache};
use gar_core::{export, oauth, Account, AccountStatus, Store};
use std::io::{IsTerminal, Read};
use std::process::ExitCode;

static COLOR_OUT: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none());
static COLOR_ERR: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| std::io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none());

/// ANSI-colour `s` for stdout (only when it is a terminal).
fn paint(code: &str, s: &str) -> String {
    if *COLOR_OUT { format!("\x1b[{code}m{s}\x1b[0m") } else { s.to_string() }
}
/// ANSI-colour `s` for stderr.
fn epaint(code: &str, s: &str) -> String {
    if *COLOR_ERR { format!("\x1b[{code}m{s}\x1b[0m") } else { s.to_string() }
}

#[derive(Parser)]
#[command(
    name = "gar",
    version,
    about = "Get Antigravity RT —— 一键提取 / 管理 Antigravity refresh token（与桌面版数据同步）",
    after_help = "示例:\n  gar login                    浏览器授权，stdout 输出 RT\n  RT=$(gar login)              直接拿到 RT 给别的程序用\n  gar ls                       交互式列表（↑↓ 移动，c 复制 RT）\n  gar ls alice@gmail.com       直接复制该账号的 RT\n  gar refresh                  检测全部账号的 RT 与 5h / 7d 用量"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    /// 用 Google 登录提取 refresh token（stdout 只输出 RT，提示信息在 stderr）
    #[command(visible_alias = "add")]
    Login {
        /// 预填登录邮箱（重新授权某个账号时用）
        #[arg(long)]
        hint: Option<String>,
        /// 不自动打开浏览器，只打印授权链接
        #[arg(long)]
        no_open: bool,
        /// 以 JSON 输出 {email, refresh_token}
        #[arg(long)]
        json: bool,
    },
    /// 账号列表（交互式 TUI）；带邮箱时直接复制该账号的 RT
    #[command(visible_alias = "list")]
    Ls {
        /// 邮箱（或能唯一匹配的一部分）
        email: Option<String>,
        /// 输出 JSON 而不是 TUI
        #[arg(long)]
        json: bool,
        /// 输出纯文本表格而不是 TUI
        #[arg(long)]
        plain: bool,
        /// 包含已归档账号
        #[arg(short, long)]
        all: bool,
    },
    /// 输出某个账号的 refresh token（不带邮箱 = 最近授权的那个）
    Rt { email: Option<String> },
    /// 用 RT 换一个 access token 并输出（约 1 小时有效）
    At { email: Option<String> },
    /// 检测 RT 是否有效并刷新 5h / 7d 用量
    #[command(visible_alias = "check")]
    Refresh {
        email: Option<String>,
        /// 包含已归档账号
        #[arg(short, long)]
        all: bool,
    },
    /// 导入 RT：文件或 stdin，支持纯文本 / antigravity_tokens.json / JSON / CSV
    Import { file: Option<String> },
    /// 导出账号
    Export {
        /// agy (antigravity_tokens.json) / json / txt / csv
        #[arg(short, long, default_value = "agy")]
        format: String,
        /// 输出到文件（默认 stdout）
        #[arg(short, long)]
        output: Option<String>,
        /// 包含已归档账号
        #[arg(short, long)]
        all: bool,
    },
    /// 归档账号
    Archive { email: String },
    /// 取消归档
    Unarchive { email: String },
    /// 删除账号（只删本地，不撤销 Google 授权）
    Rm {
        email: String,
        #[arg(short, long)]
        yes: bool,
    },
    /// 显示数据文件路径
    Path,
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let store = Store::open_default();
    let cache = TokenCache::default();
    let res = match cli.cmd {
        None => ls(&store, None, false, false, false).await,
        Some(Cmd::Login { hint, no_open, json }) => login(&store, &cache, hint, no_open, json).await,
        Some(Cmd::Ls { email, json, plain, all }) => ls(&store, email, json, plain, all).await,
        Some(Cmd::Rt { email }) => pick(&store, email.as_deref()).map(|a| println!("{}", a.refresh_token)),
        Some(Cmd::At { email }) => match pick(&store, email.as_deref()) {
            Ok(a) => service::access_token(&store, &cache, &a.id).await.map(|t| println!("{t}")),
            Err(e) => Err(e),
        },
        Some(Cmd::Refresh { email, all }) => refresh(&store, email, all).await,
        Some(Cmd::Import { file }) => import(&store, &cache, file).await,
        Some(Cmd::Export { format, output, all }) => export_cmd(&store, &format, output, all),
        Some(Cmd::Archive { email }) => archive(&store, &email, true),
        Some(Cmd::Unarchive { email }) => archive(&store, &email, false),
        Some(Cmd::Rm { email, yes }) => rm(&store, &email, yes),
        Some(Cmd::Path) => {
            println!("{}", store.path().display());
            Ok(())
        }
    };
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{} {e}", epaint("31", "✗"));
            ExitCode::FAILURE
        }
    }
}

/// Find an account by exact email, else a unique substring.
pub fn find<'a>(accounts: &'a [Account], q: &str) -> Result<&'a Account, String> {
    let ql = q.trim().to_lowercase();
    if let Some(a) = accounts.iter().find(|a| a.email.to_lowercase() == ql) {
        return Ok(a);
    }
    let hits: Vec<&Account> = accounts.iter().filter(|a| a.email.to_lowercase().contains(&ql)).collect();
    match hits.len() {
        1 => Ok(hits[0]),
        0 => Err(format!("没有找到账号：{q}")),
        _ => Err(format!(
            "「{q}」匹配到多个账号：{}",
            hits.iter().map(|a| a.email.as_str()).collect::<Vec<_>>().join(", ")
        )),
    }
}

/// By email, or the most recently authorized active account.
fn pick(store: &Store, email: Option<&str>) -> Result<Account, String> {
    let all = store.load();
    match email {
        Some(q) => find(&all, q).cloned(),
        None => all
            .iter()
            .filter(|a| !a.archived)
            .max_by_key(|a| a.authorized_at)
            .cloned()
            .ok_or_else(|| "还没有账号，先运行 gar login".to_string()),
    }
}

/// Copy via the OS clipboard tool (pbcopy / clip.exe / wl-copy / xclip) — no GUI deps.
pub fn copy_to_clipboard(text: &str) -> Result<(), String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let candidates: &[(&str, &[&str])] = if cfg!(target_os = "macos") {
        &[("pbcopy", &[])]
    } else if cfg!(windows) {
        &[("clip", &[])]
    } else {
        &[("wl-copy", &[]), ("xclip", &["-selection", "clipboard"]), ("xsel", &["--clipboard", "--input"])]
    };
    for (cmd, args) in candidates {
        let Ok(mut child) = Command::new(cmd).args(*args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else {
            continue;
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }
        if child.wait().map(|s| s.success()).unwrap_or(false) {
            return Ok(());
        }
    }
    Err("复制到剪贴板失败：找不到系统剪贴板工具".into())
}

pub async fn login(store: &Store, cache: &TokenCache, hint: Option<String>, no_open: bool, json: bool) -> Result<(), String> {
    let acc = run_login(store, cache, hint.as_deref(), no_open).await?;
    if json {
        println!(
            "{}",
            serde_json::json!({ "email": acc.email, "refresh_token": acc.refresh_token })
        );
    } else {
        println!("{}", acc.refresh_token);
    }
    if !std::io::stdout().is_terminal() {
        eprintln!(
            "  RT 已输出到 stdout（被变量 / 管道接收了，所以屏幕上看不到），例如 {} 查看",
            epaint("1", "echo \"$RT\"")
        );
    }
    // best effort: check the account right away (stderr only; does not affect the RT above)
    eprintln!("{}", epaint("2", "检测账号额度…"));
    match tokio::time::timeout(std::time::Duration::from_secs(20), service::refresh_account(store, cache, &acc.id)).await {
        Ok(Ok(a)) => {
            eprintln!("  {}", summary_line(&a));
            if a.status != AccountStatus::Ok {
                eprintln!("  {}", epaint("2", "↑ 这是账号本身的额度检测结果，不影响上面已经拿到的 RT"));
            }
        }
        Ok(Err(e)) => eprintln!("  额度检测失败：{e}（不影响已拿到的 RT）"),
        Err(_) => eprintln!("  额度检测超时（不影响已拿到的 RT）"),
    }
    Ok(())
}

/// Interactive OAuth: prints the URL to stderr, opens the browser, waits for the callback.
pub async fn run_login(store: &Store, cache: &TokenCache, hint: Option<&str>, no_open: bool) -> Result<Account, String> {
    let (flow, url, _cancel) = oauth::prepare(hint).await?;
    eprintln!("{}", epaint("1", "用 Google 账号授权 Antigravity"));
    if no_open || open::that_detached(&url).is_err() {
        eprintln!("在浏览器中打开下面的链接完成授权：");
    } else {
        eprintln!("已打开浏览器；没有打开的话，复制下面的链接到任意浏览器：");
    }
    eprintln!("{}", epaint("2", &url));
    eprintln!("等待回调…（10 分钟内有效，Ctrl+C 取消）");
    let tokens = oauth::wait(flow).await?;
    let acc = service::save_oauth_tokens(store, cache, tokens).await?;
    eprintln!(
        "{} 已拿到 {} 的 refresh token（{}），已保存，桌面版会同步显示",
        epaint("32", "✓"),
        acc.email,
        service::mask_token(&acc.refresh_token)
    );
    Ok(acc)
}

fn pct(f: Option<f64>) -> String {
    f.map(|x| format!("{:>3.0}%", x * 100.0)).unwrap_or_else(|| "  — ".into())
}

fn color_pct(f: Option<f64>) -> String {
    let c = match f {
        Some(x) if x <= 0.1 => "31",
        Some(x) if x <= 0.35 => "33",
        Some(_) => "32",
        None => "2",
    };
    paint(c, &pct(f))
}

fn summary_line(a: &Account) -> String {
    let mark = paint(
        match a.status {
            AccountStatus::Ok => "32",
            AccountStatus::Invalid => "31",
            AccountStatus::Forbidden | AccountStatus::Ineligible => "33",
            _ => "2",
        },
        "●",
    );
    let mut s = format!(
        "{mark} {:<32} {:<6} {:<8}",
        a.email,
        a.tier.as_deref().unwrap_or("-"),
        a.status.label()
    );
    let groups = quota::groups(a);
    if groups.is_empty() {
        if let Some(e) = &a.last_error {
            s += &format!(" {}", paint("2", e));
        }
    }
    for g in groups.iter().take(3) {
        s += &format!(
            "  {} 5h {} 7d {}",
            g.name,
            color_pct(g.five.map(|b| b.remaining_fraction)),
            color_pct(g.seven.map(|b| b.remaining_fraction))
        );
    }
    s
}

async fn ls(store: &Store, email: Option<String>, json: bool, plain: bool, all: bool) -> Result<(), String> {
    let accounts = store.load();
    if let Some(q) = email {
        let a = find(&accounts, &q)?;
        let copied = copy_to_clipboard(&a.refresh_token);
        if !std::io::stdout().is_terminal() {
            println!("{}", a.refresh_token);
        }
        match copied {
            Ok(()) => eprintln!("{} 已复制 {} 的 refresh token", epaint("32", "✓"), a.email),
            Err(e) => {
                eprintln!("{e}");
                println!("{}", a.refresh_token);
            }
        }
        return Ok(());
    }
    let list: Vec<&Account> = accounts.iter().filter(|a| all || !a.archived).collect();
    if json {
        println!("{}", serde_json::to_string_pretty(&list).unwrap());
        return Ok(());
    }
    if plain || !std::io::stdout().is_terminal() || !std::io::stdin().is_terminal() {
        if list.is_empty() {
            eprintln!("还没有账号，运行 gar login 授权一个");
        }
        for a in list {
            println!("{}", summary_line(a));
        }
        return Ok(());
    }
    tui::run(store.clone()).await
}

async fn refresh(store: &Store, email: Option<String>, all: bool) -> Result<(), String> {
    let accounts = store.load();
    let targets: Vec<Account> = match email {
        Some(q) => vec![find(&accounts, &q)?.clone()],
        None => accounts.into_iter().filter(|a| all || !a.archived).collect(),
    };
    if targets.is_empty() {
        return Err("没有可检测的账号".into());
    }
    eprintln!("检测 {} 个账号…", targets.len());
    let cache = std::sync::Arc::new(TokenCache::default());
    let mut set = tokio::task::JoinSet::new();
    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(4));
    for a in targets {
        let (store, cache, sem) = (store.clone(), cache.clone(), sem.clone());
        set.spawn(async move {
            let _p = sem.acquire().await;
            service::refresh_account(&store, &cache, &a.id).await.map_err(|e| format!("{}: {e}", a.email))
        });
    }
    let mut bad = 0;
    let mut invalid = 0;
    while let Some(r) = set.join_next().await {
        match r.unwrap() {
            Ok(a) => {
                if a.status != AccountStatus::Ok {
                    bad += 1;
                }
                if a.status == AccountStatus::Invalid {
                    invalid += 1;
                }
                println!("{}", summary_line(&a));
            }
            Err(e) => {
                bad += 1;
                eprintln!("{} {e}", epaint("31", "✗"));
            }
        }
    }
    if bad > 0 {
        let tip = if invalid > 0 { "（RT 失效的用 gar login --hint <邮箱> 重新授权）" } else { "" };
        eprintln!("{}{tip}", epaint("33", &format!("{bad} 个账号需要处理")));
    }
    Ok(())
}

async fn import(store: &Store, cache: &TokenCache, file: Option<String>) -> Result<(), String> {
    let text = match file.as_deref() {
        None | Some("-") => {
            let mut s = String::new();
            std::io::stdin().read_to_string(&mut s).map_err(|e| e.to_string())?;
            s
        }
        Some(p) => std::fs::read_to_string(p).map_err(|e| format!("读取 {p} 失败：{e}"))?,
    };
    let tokens = export::extract_refresh_tokens(&text);
    if tokens.is_empty() {
        return Err("没有识别到 refresh token".into());
    }
    eprintln!("识别到 {} 个 token，逐个验证…", tokens.len());
    let r = service::import_refresh_tokens(store, cache, tokens).await?;
    for f in &r.failed {
        eprintln!("{} {}  {}", epaint("31", "✗"), f.token, f.error);
    }
    eprintln!(
        "{} 新增 {}，更新 {}，失败 {}",
        epaint("32", "✓"),
        r.added,
        r.updated,
        r.failed.len()
    );
    Ok(())
}

fn export_cmd(store: &Store, format: &str, output: Option<String>, all: bool) -> Result<(), String> {
    let fmt: export::Format = format.parse()?;
    let list: Vec<Account> = store.load().into_iter().filter(|a| all || !a.archived).collect();
    let text = export::serialize(&list, fmt);
    match output {
        Some(p) => {
            std::fs::write(&p, text).map_err(|e| format!("写入 {p} 失败：{e}"))?;
            eprintln!("{} 已导出 {} 个账号到 {p}", epaint("32", "✓"), list.len());
        }
        None => print!("{text}"),
    }
    Ok(())
}

fn archive(store: &Store, email: &str, v: bool) -> Result<(), String> {
    let a = find(&store.load(), email)?.clone();
    service::set_archived(store, std::slice::from_ref(&a.id), v)?;
    eprintln!("{} {} {}", epaint("32", "✓"), a.email, if v { "已归档" } else { "已取消归档" });
    Ok(())
}

fn rm(store: &Store, email: &str, yes: bool) -> Result<(), String> {
    let a = find(&store.load(), email)?.clone();
    if !yes {
        eprint!("删除 {}？只删本地记录 [y/N] ", a.email);
        let mut s = String::new();
        std::io::stdin().read_line(&mut s).ok();
        if !s.trim().eq_ignore_ascii_case("y") {
            return Err("已取消".into());
        }
    }
    service::delete_accounts(store, std::slice::from_ref(&a.id))?;
    eprintln!("{} 已删除 {}", epaint("32", "✓"), a.email);
    Ok(())
}
