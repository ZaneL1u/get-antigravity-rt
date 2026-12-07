//! Helpers to read 5h / 7d windows out of a quota snapshot.

use crate::google::QuotaBucket;
use crate::store::Account;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Window {
    FiveHours,
    SevenDays,
    Other,
}

pub fn window_of(b: &QuotaBucket) -> Window {
    let s = format!("{} {}", b.window, b.bucket_id).to_lowercase();
    if s.contains("week") || s.contains("7d") || s.contains("604800") {
        Window::SevenDays
    } else if s.contains("5h") || s.contains("hour") || s.contains("18000") {
        Window::FiveHours
    } else {
        Window::Other
    }
}

pub struct GroupSummary<'a> {
    pub name: String,
    pub five: Option<&'a QuotaBucket>,
    pub seven: Option<&'a QuotaBucket>,
}

pub fn pretty_group(name: &str) -> String {
    let n = name.trim();
    let n = n.strip_suffix(" quota").or_else(|| n.strip_suffix(" Quota")).unwrap_or(n);
    if n.is_empty() { "默认".into() } else { n.to_string() }
}

pub fn groups(acc: &Account) -> Vec<GroupSummary<'_>> {
    let Some(q) = &acc.quota else { return vec![] };
    q.groups
        .iter()
        .filter(|g| !g.buckets.is_empty())
        .map(|g| {
            let pick = |w: Window| {
                g.buckets
                    .iter()
                    .filter(|b| window_of(b) == w)
                    .min_by(|a, b| a.remaining_fraction.total_cmp(&b.remaining_fraction))
            };
            GroupSummary {
                name: pretty_group(&g.display_name),
                five: pick(Window::FiveHours).or_else(|| pick(Window::Other)),
                seven: pick(Window::SevenDays),
            }
        })
        .collect()
}

/// Lowest remaining fraction across groups for a window.
pub fn min_window(acc: &Account, w: Window) -> Option<f64> {
    groups(acc)
        .iter()
        .filter_map(|g| match w {
            Window::SevenDays => g.seven,
            _ => g.five,
        })
        .map(|b| b.remaining_fraction)
        .min_by(f64::total_cmp)
}

/// "2h13m" style countdown until an RFC3339 timestamp.
pub fn until(iso: Option<&str>) -> String {
    let Some(t) = iso.and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok()) else {
        return String::new();
    };
    let secs = (t.timestamp() - chrono::Utc::now().timestamp()).max(0);
    let (d, h, m) = (secs / 86400, secs % 86400 / 3600, secs % 3600 / 60);
    if d > 0 {
        format!("{d}d{h}h")
    } else if h > 0 {
        format!("{h}h{m:02}m")
    } else {
        format!("{}m", m.max(1))
    }
}

pub fn ago(ms: Option<i64>) -> String {
    let Some(ms) = ms else { return "从未".into() };
    let s = ((crate::store::now_ms() - ms) / 1000).max(0);
    match s {
        0..=59 => "刚刚".into(),
        60..=3599 => format!("{} 分钟前", s / 60),
        3600..=86399 => format!("{} 小时前", s / 3600),
        _ => format!("{} 天前", s / 86400),
    }
}
