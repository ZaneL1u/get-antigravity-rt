//! Export formats (kept in sync with the GUI's src/lib/transfer.ts).

use crate::store::Account;
use serde_json::json;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// antigravity_tokens.json
    Agy,
    Full,
    Txt,
    Csv,
}

impl std::str::FromStr for Format {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s {
            "agy" | "tokens" => Ok(Format::Agy),
            "json" | "full" => Ok(Format::Full),
            "txt" | "text" => Ok(Format::Txt),
            "csv" => Ok(Format::Csv),
            _ => Err(format!("未知格式 {s}，可选 agy / json / txt / csv")),
        }
    }
}

fn iso(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|d| d.format("%Y-%m-%dT%H:%M:%SZ").to_string())
        .unwrap_or_default()
}

pub fn serialize(accounts: &[Account], fmt: Format) -> String {
    match fmt {
        Format::Agy => {
            let v = json!({
                "accounts": accounts.iter().map(|a| json!({
                    "email": a.email,
                    "refresh_token": a.refresh_token,
                    "extracted_at": iso(a.authorized_at),
                })).collect::<Vec<_>>(),
                "active": accounts.first().map(|a| a.email.as_str()).unwrap_or(""),
            });
            serde_json::to_string_pretty(&v).unwrap() + "\n"
        }
        Format::Full => {
            let v = json!({
                "exported_at": chrono::Utc::now().to_rfc3339(),
                "accounts": accounts.iter().map(|a| json!({
                    "email": a.email,
                    "name": a.name,
                    "refresh_token": a.refresh_token,
                    "tier": a.tier,
                    "project_id": a.project_id,
                    "status": a.status,
                    "archived": a.archived,
                    "note": a.note,
                    "authorized_at": iso(a.authorized_at),
                    "quota": a.quota,
                })).collect::<Vec<_>>(),
            });
            serde_json::to_string_pretty(&v).unwrap() + "\n"
        }
        Format::Txt => accounts.iter().map(|a| a.refresh_token.as_str()).collect::<Vec<_>>().join("\n") + "\n",
        Format::Csv => {
            let esc = |s: &str| {
                if s.contains([',', '"', '\n']) {
                    format!("\"{}\"", s.replace('"', "\"\""))
                } else {
                    s.to_string()
                }
            };
            let mut out = String::from("email,refresh_token,tier,status,archived\n");
            for a in accounts {
                let status = serde_json::to_value(&a.status).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
                out += &[
                    esc(&a.email),
                    esc(&a.refresh_token),
                    esc(a.tier.as_deref().unwrap_or("")),
                    status,
                    if a.archived { "archived".into() } else { String::new() },
                ]
                .join(",");
                out.push('\n');
            }
            out
        }
    }
}

/// Pull refresh tokens out of arbitrary text: JSON `refresh_token` fields, `1//…` strings, or lines.
pub fn extract_refresh_tokens(text: &str) -> Vec<String> {
    fn add(out: &mut Vec<String>, s: &str) {
        let s = s.trim().to_string();
        if !s.is_empty() && !out.contains(&s) {
            out.push(s);
        }
    }
    let mut out: Vec<String> = vec![];
    let t = text.trim();
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(t) {
        fn walk(v: &serde_json::Value, push: &mut dyn FnMut(&str)) {
            match v {
                serde_json::Value::Array(a) => a.iter().for_each(|x| walk(x, push)),
                serde_json::Value::Object(o) => {
                    for (k, val) in o {
                        let kl = k.to_lowercase();
                        if kl == "refresh_token" || kl == "refreshtoken" {
                            if let Some(s) = val.as_str() {
                                push(s);
                            }
                        } else {
                            walk(val, push);
                        }
                    }
                }
                _ => {}
            }
        }
        walk(&v, &mut |s| add(&mut out, s));
        if !out.is_empty() {
            return out;
        }
    }
    // 1//xxxx tokens
    let bytes = t.as_bytes();
    let mut i = 0;
    let mut found = vec![];
    while let Some(pos) = t[i..].find("1//") {
        let start = i + pos;
        let mut end = start + 3;
        while end < bytes.len() && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_' || bytes[end] == b'-') {
            end += 1;
        }
        if end - start > 20 {
            found.push(t[start..end].to_string());
        }
        i = end;
    }
    if !found.is_empty() {
        found.iter().for_each(|s| add(&mut out, s));
        return out;
    }
    for line in t.lines() {
        if let Some(tok) = line.split(|c: char| c.is_whitespace() || c == ',' || c == ';').find(|x| x.len() > 30) {
            add(&mut out, tok);
        }
    }
    out
}
