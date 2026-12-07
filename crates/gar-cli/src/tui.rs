//! `gar ls` interactive list.

use gar_core::google::QuotaBucket;
use gar_core::quota::{self, Window};
use gar_core::service::{self, TokenCache};
use gar_core::store::now_ms;
use gar_core::{Account, AccountStatus, Store};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Cell, Clear, Paragraph, Row, Table, TableState};
use ratatui::{DefaultTerminal, Frame};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use tokio::sync::mpsc;

const BRAND: Color = Color::Rgb(139, 128, 255);
const DIM: Color = Color::Rgb(120, 120, 135);
const GOOD: Color = Color::Rgb(74, 222, 128);
const WARN: Color = Color::Rgb(250, 204, 21);
const BAD: Color = Color::Rgb(248, 113, 113);
const SPIN: [&str; 8] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧"];

enum Msg {
    Refreshed(String, Box<Result<Account, String>>),
    AccessToken(String, Result<String, String>),
}

struct App {
    store: Store,
    cache: Arc<TokenCache>,
    accounts: Vec<Account>,
    mtime: Option<SystemTime>,
    show_archived: bool,
    filter: String,
    filtering: bool,
    table: TableState,
    busy: HashSet<String>,
    toast: Option<(String, Color, Instant)>,
    confirm_delete: Option<Account>,
    tick: usize,
    tx: mpsc::UnboundedSender<Msg>,
    sem: Arc<tokio::sync::Semaphore>,
}

impl App {
    fn reload(&mut self) {
        let selected = self.selected().map(|a| a.id.clone());
        self.accounts = self.store.load();
        self.mtime = self.store.mtime();
        let vis = self.visible();
        let idx = selected
            .and_then(|id| vis.iter().position(|a| a.id == id))
            .unwrap_or(0);
        self.table.select(if vis.is_empty() { None } else { Some(idx.min(vis.len() - 1)) });
    }

    fn visible(&self) -> Vec<&Account> {
        let q = self.filter.to_lowercase();
        self.accounts
            .iter()
            .filter(|a| self.show_archived == a.archived)
            .filter(|a| {
                q.is_empty()
                    || a.email.to_lowercase().contains(&q)
                    || a.note.to_lowercase().contains(&q)
                    || a.tier.as_deref().unwrap_or("").to_lowercase().contains(&q)
            })
            .collect()
    }

    fn selected(&self) -> Option<&Account> {
        let vis = self.visible();
        self.table.selected().and_then(|i| vis.get(i).copied())
    }

    fn toast(&mut self, s: impl Into<String>, c: Color) {
        self.toast = Some((s.into(), c, Instant::now()));
    }

    fn refresh(&mut self, id: String) {
        if !self.busy.insert(id.clone()) {
            return;
        }
        let (store, cache, tx, sem) = (self.store.clone(), self.cache.clone(), self.tx.clone(), self.sem.clone());
        tokio::spawn(async move {
            let _p = sem.acquire().await;
            let r = service::refresh_account(&store, &cache, &id).await;
            let _ = tx.send(Msg::Refreshed(id, Box::new(r)));
        });
    }

    fn move_by(&mut self, d: i64) {
        let n = self.visible().len() as i64;
        if n == 0 {
            return;
        }
        let i = self.table.selected().unwrap_or(0) as i64;
        self.table.select(Some((i + d).clamp(0, n - 1) as usize));
    }
}

pub async fn run(store: Store) -> Result<(), String> {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut app = App {
        store,
        cache: Arc::new(TokenCache::default()),
        accounts: vec![],
        mtime: None,
        show_archived: false,
        filter: String::new(),
        filtering: false,
        table: TableState::default(),
        busy: HashSet::new(),
        toast: None,
        confirm_delete: None,
        tick: 0,
        tx,
        sem: Arc::new(tokio::sync::Semaphore::new(4)),
    };
    app.reload();

    // auto-check accounts not checked in the last 10 minutes
    let stale: Vec<String> = app
        .accounts
        .iter()
        .filter(|a| !a.archived && a.checked_at.is_none_or(|t| now_ms() - t > 10 * 60_000))
        .map(|a| a.id.clone())
        .collect();
    for id in stale {
        app.refresh(id);
    }

    let mut terminal = ratatui::init();
    let res = event_loop(&mut terminal, &mut app, &mut rx).await;
    ratatui::restore();
    res
}

async fn event_loop(
    terminal: &mut DefaultTerminal,
    app: &mut App,
    rx: &mut mpsc::UnboundedReceiver<Msg>,
) -> Result<(), String> {
    loop {
        // sync with GUI / other gar processes
        if app.store.mtime() != app.mtime {
            app.reload();
        }
        while let Ok(m) = rx.try_recv() {
            match m {
                Msg::Refreshed(id, r) => {
                    app.busy.remove(&id);
                    match *r {
                        Ok(a) if a.status != AccountStatus::Ok => {
                            app.toast(format!("{}：{}", a.email, a.status.label()), WARN)
                        }
                        Err(e) => app.toast(e, BAD),
                        _ => {}
                    }
                    app.reload();
                }
                Msg::AccessToken(email, r) => match r.and_then(|t| crate::copy_to_clipboard(&t)) {
                    Ok(()) => app.toast(format!("已复制 {email} 的 access token（约 1 小时有效）"), GOOD),
                    Err(e) => app.toast(e, BAD),
                },
            }
        }
        app.tick = app.tick.wrapping_add(1);
        terminal.draw(|f| draw(f, app)).map_err(|e| e.to_string())?;

        if !event::poll(Duration::from_millis(120)).map_err(|e| e.to_string())? {
            continue;
        }
        let Event::Key(key) = event::read().map_err(|e| e.to_string())? else { continue };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return Ok(());
        }

        if let Some(a) = app.confirm_delete.take() {
            if matches!(key.code, KeyCode::Char('y') | KeyCode::Char('Y')) {
                match service::delete_accounts(&app.store, std::slice::from_ref(&a.id)) {
                    Ok(()) => app.toast(format!("已删除 {}", a.email), GOOD),
                    Err(e) => app.toast(e, BAD),
                }
                app.reload();
            }
            continue;
        }

        if app.filtering {
            match key.code {
                KeyCode::Esc => {
                    app.filtering = false;
                    app.filter.clear();
                }
                KeyCode::Enter => app.filtering = false,
                KeyCode::Backspace => {
                    app.filter.pop();
                }
                KeyCode::Char(ch) => app.filter.push(ch),
                _ => {}
            }
            app.table.select(if app.visible().is_empty() { None } else { Some(0) });
            continue;
        }

        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => {
                if !app.filter.is_empty() {
                    app.filter.clear();
                    app.reload();
                } else {
                    return Ok(());
                }
            }
            KeyCode::Down | KeyCode::Char('j') => app.move_by(1),
            KeyCode::Up | KeyCode::Char('k') => app.move_by(-1),
            KeyCode::PageDown => app.move_by(10),
            KeyCode::PageUp => app.move_by(-10),
            KeyCode::Home | KeyCode::Char('g') => app.table.select(Some(0)),
            KeyCode::End | KeyCode::Char('G') => app.move_by(i64::MAX / 2),
            KeyCode::Char('c') | KeyCode::Enter => {
                if let Some(a) = app.selected().cloned() {
                    match crate::copy_to_clipboard(&a.refresh_token) {
                        Ok(()) => app.toast(format!("已复制 {} 的 refresh token", a.email), GOOD),
                        Err(e) => app.toast(e, BAD),
                    }
                }
            }
            KeyCode::Char('a') => {
                if let Some(a) = app.selected().cloned() {
                    app.toast("正在换取 access token…", DIM);
                    let (store, cache, tx) = (app.store.clone(), app.cache.clone(), app.tx.clone());
                    tokio::spawn(async move {
                        let r = service::access_token(&store, &cache, &a.id).await;
                        let _ = tx.send(Msg::AccessToken(a.email, r));
                    });
                }
            }
            KeyCode::Char('r') => {
                if let Some(id) = app.selected().map(|a| a.id.clone()) {
                    app.refresh(id);
                }
            }
            KeyCode::Char('R') => {
                let ids: Vec<String> = app.visible().iter().map(|a| a.id.clone()).collect();
                app.toast(format!("检测 {} 个账号…", ids.len()), DIM);
                for id in ids {
                    app.refresh(id);
                }
            }
            KeyCode::Char('x') => {
                if let Some(a) = app.selected().cloned() {
                    let v = !a.archived;
                    match service::set_archived(&app.store, std::slice::from_ref(&a.id), v) {
                        Ok(()) => app.toast(format!("{} {}", a.email, if v { "已归档" } else { "已取消归档" }), GOOD),
                        Err(e) => app.toast(e, BAD),
                    }
                    app.reload();
                }
            }
            KeyCode::Char('d') | KeyCode::Delete => app.confirm_delete = app.selected().cloned(),
            KeyCode::Tab => {
                app.show_archived = !app.show_archived;
                app.table.select(Some(0));
                app.reload();
            }
            KeyCode::Char('/') => {
                app.filtering = true;
                app.filter.clear();
            }
            KeyCode::Char('n') | KeyCode::Char('l') => {
                let hint = if key.code == KeyCode::Char('l') {
                    app.selected().map(|a| a.email.clone())
                } else {
                    None
                };
                ratatui::restore();
                println!();
                let r = crate::run_login(&app.store, &app.cache, hint.as_deref(), false).await;
                *terminal = ratatui::init();
                terminal.clear().ok();
                match r {
                    Ok(a) => {
                        app.toast(format!("✓ {} 已保存", a.email), GOOD);
                        app.reload();
                        app.refresh(a.id);
                    }
                    Err(e) => app.toast(e, BAD),
                }
            }
            _ => {}
        }
    }
}

fn tone(f: f64) -> Color {
    if f <= 0.1 {
        BAD
    } else if f <= 0.35 {
        WARN
    } else {
        GOOD
    }
}

fn bar(b: Option<&QuotaBucket>, width: usize) -> Line<'static> {
    let Some(b) = b else {
        return Line::from(Span::styled(format!("{:width$}  —", ""), Style::new().fg(DIM)));
    };
    bar_f(b.remaining_fraction, width)
}

fn bar_f(f: f64, width: usize) -> Line<'static> {
    let filled = ((f * width as f64).round() as usize).min(width);
    Line::from(vec![
        Span::styled("━".repeat(filled), Style::new().fg(tone(f))),
        Span::styled("━".repeat(width - filled), Style::new().fg(Color::Rgb(55, 55, 65))),
        Span::styled(format!(" {:>3.0}%", f * 100.0), Style::new().fg(tone(f))),
    ])
}

fn status_style(s: &AccountStatus) -> (String, Color) {
    match s {
        AccountStatus::Ok => ("● 正常".into(), GOOD),
        AccountStatus::Invalid => ("● RT 失效".into(), BAD),
        AccountStatus::Forbidden => ("● 受限".into(), WARN),
        AccountStatus::Ineligible => ("● 无资格".into(), WARN),
        AccountStatus::Error => ("● 失败".into(), DIM),
        AccountStatus::Unknown => ("○ 未检测".into(), DIM),
    }
}

fn draw(f: &mut Frame, app: &mut App) {
    let area = f.area();
    let sel_groups = app.selected().map(|a| quota::groups(a).len()).unwrap_or(0);
    let detail_h = (sel_groups as u16 + 5).clamp(6, 12);
    let [header, list, detail, footer] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(5),
        Constraint::Length(detail_h),
        Constraint::Length(1),
    ])
    .areas(area);

    // header
    let active = app.accounts.iter().filter(|a| !a.archived).count();
    let ok = app.accounts.iter().filter(|a| !a.archived && a.status == AccountStatus::Ok).count();
    let archived = app.accounts.len() - active;
    let mut h = vec![
        Span::styled(" ▲ gar ", Style::new().fg(Color::White).bg(BRAND).bold()),
        Span::raw("  "),
        Span::styled("Get Antigravity RT", Style::new().bold()),
        Span::styled(format!("   {active} 个在用 · {ok} 个正常 · {archived} 个归档"), Style::new().fg(DIM)),
    ];
    if app.show_archived {
        h.push(Span::styled("   [归档视图]", Style::new().fg(WARN)));
    }
    if app.filtering || !app.filter.is_empty() {
        h.push(Span::styled(format!("   搜索: {}{}", app.filter, if app.filtering { "▏" } else { "" }), Style::new().fg(BRAND)));
    }
    if !app.busy.is_empty() {
        h.push(Span::styled(
            format!("   {} 检测中 {}", SPIN[app.tick / 2 % SPIN.len()], app.busy.len()),
            Style::new().fg(BRAND),
        ));
    }
    f.render_widget(Paragraph::new(Line::from(h)), header);

    // list
    let tick = app.tick;
    let busy = app.busy.clone();
    let vis: Vec<Account> = app.visible().into_iter().cloned().collect();
    let bar_w = 12usize;
    let rows: Vec<Row> = vis
        .iter()
        .map(|a| {
            let (st, sc) = status_style(&a.status);
            let st = if busy.contains(&a.id) {
                (format!("{} 检测中", SPIN[tick / 2 % SPIN.len()]), BRAND)
            } else {
                (st, sc)
            };
            let groups = quota::groups(a);
            let worst = |w: Window| {
                groups
                    .iter()
                    .filter_map(|g| if w == Window::SevenDays { g.seven } else { g.five })
                    .min_by(|x, y| x.remaining_fraction.total_cmp(&y.remaining_fraction))
            };
            Row::new(vec![
                Cell::from(Line::from(vec![
                    Span::raw(a.email.clone()),
                    Span::styled(
                        a.tier.as_deref().map(|t| format!(" {t}")).unwrap_or_default(),
                        Style::new().fg(match a.tier.as_deref() {
                            Some("ULTRA") => Color::Rgb(251, 191, 36),
                            Some("PRO") => BRAND,
                            _ => DIM,
                        }),
                    ),
                ])),
                Cell::from(Span::styled(st.0, Style::new().fg(st.1))),
                Cell::from(bar(worst(Window::FiveHours), bar_w)),
                Cell::from(bar(worst(Window::SevenDays), bar_w)),
                Cell::from(Span::styled(quota::ago(a.checked_at), Style::new().fg(DIM))),
            ])
        })
        .collect();
    let table = Table::new(
        rows,
        [
            Constraint::Min(30),
            Constraint::Length(10),
            Constraint::Length(bar_w as u16 + 5),
            Constraint::Length(bar_w as u16 + 5),
            Constraint::Length(10),
        ],
    )
    .header(
        Row::new(["账号", "状态", "5h 剩余（最低）", "7d 剩余（最低）", "检测于"])
            .style(Style::new().fg(DIM))
            .bottom_margin(0),
    )
    .row_highlight_style(Style::new().bg(Color::Rgb(40, 38, 70)).add_modifier(Modifier::BOLD))
    .highlight_symbol("▌ ")
    .column_spacing(2)
    .block(
        Block::new()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::new().fg(Color::Rgb(60, 60, 75))),
    );
    if vis.is_empty() {
        let msg = if app.accounts.is_empty() {
            "还没有账号，按 n 用 Google 授权一个"
        } else if !app.filter.is_empty() {
            "没有匹配的账号"
        } else if app.show_archived {
            "没有归档的账号（Tab 返回）"
        } else {
            "没有在用账号（Tab 查看归档）"
        };
        f.render_widget(
            Paragraph::new(msg).fg(DIM).centered().block(
                Block::new().borders(Borders::ALL).border_type(BorderType::Rounded).border_style(Style::new().fg(Color::Rgb(60, 60, 75))),
            ),
            list,
        );
    } else {
        f.render_stateful_widget(table, list, &mut app.table);
    }

    // detail
    draw_detail(f, detail, app.selected());

    // footer
    let keys: &[(&str, &str)] = &[
        ("↑↓", "移动"),
        ("c", "复制RT"),
        ("a", "复制AT"),
        ("r/R", "检测/全部"),
        ("n", "新授权"),
        ("l", "重新授权"),
        ("x", "归档"),
        ("d", "删除"),
        ("Tab", "归档视图"),
        ("/", "搜索"),
        ("q", "退出"),
    ];
    let mut spans = vec![];
    for (k, v) in keys {
        spans.push(Span::styled(format!(" {k} "), Style::new().fg(Color::White).bold()));
        spans.push(Span::styled(format!("{v} "), Style::new().fg(DIM)));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), footer);

    // toast
    if let Some((msg, color, at)) = &app.toast {
        if at.elapsed() < Duration::from_secs(3) {
            let w = (msg.chars().count() as u16 * 2 + 4).min(area.width.saturating_sub(4));
            let r = Rect { x: area.width.saturating_sub(w + 2), y: area.height.saturating_sub(4), width: w, height: 3 };
            f.render_widget(Clear, r);
            f.render_widget(
                Paragraph::new(msg.clone())
                    .fg(*color)
                    .block(Block::new().borders(Borders::ALL).border_type(BorderType::Rounded).border_style(Style::new().fg(*color))),
                r,
            );
        }
    }

    // delete confirm
    if let Some(a) = &app.confirm_delete {
        let w = 52.min(area.width.saturating_sub(4));
        let r = Rect { x: (area.width - w) / 2, y: area.height / 2 - 3, width: w, height: 5 };
        f.render_widget(Clear, r);
        f.render_widget(
            Paragraph::new(vec![
                Line::from(format!("删除 {} ？", a.email)).bold(),
                Line::from("只删除本地记录，不会撤销 Google 授权").fg(DIM),
                Line::from(vec![Span::styled(" y ", Style::new().fg(BAD).bold()), Span::raw("确认   任意键取消")]),
            ])
            .block(Block::new().borders(Borders::ALL).border_type(BorderType::Rounded).border_style(Style::new().fg(BAD))),
            r,
        );
    }
}

fn draw_detail(f: &mut Frame, area: Rect, a: Option<&Account>) {
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(Color::Rgb(60, 60, 75)))
        .title(Span::styled(" 详情 ", Style::new().fg(DIM)));
    let Some(a) = a else {
        f.render_widget(block, area);
        return;
    };
    let (st, sc) = status_style(&a.status);
    let mut lines = vec![Line::from(vec![
        Span::styled(a.email.clone(), Style::new().bold()),
        Span::raw("  "),
        Span::styled(st, Style::new().fg(sc)),
        Span::styled(
            format!(
                "   {}   RT {}",
                a.raw_tier.as_deref().or(a.tier.as_deref()).unwrap_or("-"),
                service::mask_token(&a.refresh_token)
            ),
            Style::new().fg(DIM),
        ),
        Span::styled(if a.note.is_empty() { String::new() } else { format!("   备注：{}", a.note) }, Style::new().fg(DIM)),
    ])];
    if let Some(e) = &a.last_error {
        lines.push(Line::from(Span::styled(e.clone(), Style::new().fg(BAD))));
    }
    let groups = quota::groups(a);
    if groups.is_empty() {
        lines.push(Line::from(Span::styled("暂无额度数据，按 r 检测", Style::new().fg(DIM))));
    }
    for g in groups {
        let mut spans = vec![Span::styled(format!("{:<18}", truncate(&g.name, 18)), Style::new().fg(Color::Rgb(200, 200, 215)))];
        for (label, b) in [("5h", g.five), ("7d", g.seven)] {
            spans.push(Span::styled(format!("{label} "), Style::new().fg(DIM)));
            spans.extend(bar(b, 16).spans);
            let reset = b
                .filter(|b| b.remaining_fraction < 1.0)
                .map(|b| quota::until(b.reset_time.as_deref()))
                .filter(|s| !s.is_empty())
                .map(|s| format!(" ↻{s}"))
                .unwrap_or_default();
            spans.push(Span::styled(format!("{reset:<10}"), Style::new().fg(DIM)));
            spans.push(Span::raw("  "));
        }
        lines.push(Line::from(spans));
    }
    f.render_widget(Paragraph::new(lines).block(block), area);
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n - 1).collect::<String>())
    }
}
