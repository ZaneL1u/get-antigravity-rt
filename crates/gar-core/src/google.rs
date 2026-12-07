//! Google OAuth + Antigravity (Cloud Code) API calls.

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

/// Public OAuth client of the Antigravity desktop app (installed-app client, not a secret in practice).
pub const CLIENT_ID: &str =
    "1071006060591-tmhssin2h21lcre235vtolojh4g403ep.apps.googleusercontent.com";
pub const CLIENT_SECRET: &str = concat!("GOCSPX", "-", "K58FWR486LdLJ1mLB8sXC4z6qDAf");

pub const AUTH_ENDPOINT: &str = "https://accounts.google.com/o/oauth2/v2/auth";
pub const TOKEN_ENDPOINT: &str = "https://oauth2.googleapis.com/token";
pub const USERINFO_ENDPOINT: &str = "https://www.googleapis.com/oauth2/v2/userinfo";

pub const SCOPES: [&str; 5] = [
    "https://www.googleapis.com/auth/cloud-platform",
    "https://www.googleapis.com/auth/userinfo.email",
    "https://www.googleapis.com/auth/userinfo.profile",
    "https://www.googleapis.com/auth/cclog",
    "https://www.googleapis.com/auth/experimentsandconfigs",
];

/// Cloud Code endpoints, Daily first (matches the official client), then Sandbox, then Prod.
const LOAD_CODE_ASSIST: [&str; 3] = [
    "https://daily-cloudcode-pa.googleapis.com/v1internal:loadCodeAssist",
    "https://daily-cloudcode-pa.sandbox.googleapis.com/v1internal:loadCodeAssist",
    "https://cloudcode-pa.googleapis.com/v1internal:loadCodeAssist",
];
const QUOTA_SUMMARY: [&str; 2] = [
    "https://daily-cloudcode-pa.googleapis.com/v1internal:retrieveUserQuotaSummary",
    "https://daily-cloudcode-pa.sandbox.googleapis.com/v1internal:retrieveUserQuotaSummary",
];
const AVAILABLE_MODELS: [&str; 2] = [
    "https://daily-cloudcode-pa.googleapis.com/v1internal:fetchAvailableModels",
    "https://daily-cloudcode-pa.sandbox.googleapis.com/v1internal:fetchAvailableModels",
];

/// Upstream requires a client identity containing "antigravity".
const HUB_USER_AGENT: &str =
    "antigravity/hub/2.34.0 (aidev_client; os_type=windows; arch=amd64; cl=1026637980)";

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    /// refresh token revoked / expired → needs re-authorization
    #[error("refresh token 已失效：{0}")]
    InvalidGrant(String),
    /// account blocked / needs verification / region unsupported
    #[error("账号受限 (403)：{0}")]
    Forbidden(String),
    #[error("{0}")]
    Other(String),
}

impl From<reqwest::Error> for ApiError {
    fn from(e: reqwest::Error) -> Self {
        ApiError::Other(format!("网络错误：{e}"))
    }
}

pub fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .expect("http client")
}

pub fn build_auth_url(redirect_uri: &str, login_hint: Option<&str>) -> String {
    let mut u = url::Url::parse(AUTH_ENDPOINT).unwrap();
    {
        let mut q = u.query_pairs_mut();
        q.append_pair("access_type", "offline")
            .append_pair("scope", &SCOPES.join(" "))
            .append_pair("prompt", "consent select_account")
            .append_pair("response_type", "code")
            .append_pair("client_id", CLIENT_ID)
            .append_pair("redirect_uri", redirect_uri);
        if let Some(h) = login_hint.filter(|h| !h.is_empty()) {
            q.append_pair("login_hint", h);
        }
    }
    u.to_string()
}

#[derive(Debug, Deserialize)]
pub struct TokenResponse {
    pub access_token: String,
    #[serde(default)]
    pub expires_in: i64,
    pub refresh_token: Option<String>,
    pub id_token: Option<String>,
}

async fn token_request(form: &[(&str, &str)]) -> Result<TokenResponse, ApiError> {
    let res = client().post(TOKEN_ENDPOINT).form(form).send().await?;
    let status = res.status();
    let body = res.text().await.unwrap_or_default();
    if !status.is_success() {
        let msg = serde_json::from_str::<Value>(&body)
            .ok()
            .map(|v| {
                let e = v.get("error").and_then(|x| x.as_str()).unwrap_or("");
                let d = v.get("error_description").and_then(|x| x.as_str()).unwrap_or("");
                if d.is_empty() { e.to_string() } else { format!("{e}: {d}") }
            })
            .filter(|m| !m.is_empty())
            .unwrap_or_else(|| short(&body));
        if body.contains("invalid_grant") || body.contains("unauthorized_client") {
            return Err(ApiError::InvalidGrant(msg));
        }
        return Err(ApiError::Other(format!("HTTP {status}: {msg}")));
    }
    serde_json::from_str(&body).map_err(|e| ApiError::Other(format!("解析 token 响应失败：{e}")))
}

pub async fn exchange_code(code: &str, redirect_uri: &str) -> Result<TokenResponse, ApiError> {
    token_request(&[
        ("code", code),
        ("client_id", CLIENT_ID),
        ("client_secret", CLIENT_SECRET),
        ("redirect_uri", redirect_uri),
        ("grant_type", "authorization_code"),
    ])
    .await
}

pub async fn refresh_access_token(refresh_token: &str) -> Result<TokenResponse, ApiError> {
    token_request(&[
        ("refresh_token", refresh_token),
        ("client_id", CLIENT_ID),
        ("client_secret", CLIENT_SECRET),
        ("grant_type", "refresh_token"),
    ])
    .await
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct UserInfo {
    pub email: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub picture: Option<String>,
}

pub fn email_from_id_token(id_token: &str) -> Option<String> {
    let payload = id_token.split('.').nth(1)?;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload.trim_end_matches('='))
        .ok()?;
    let v: Value = serde_json::from_slice(&bytes).ok()?;
    v.get("email")?.as_str().map(String::from)
}

pub async fn userinfo(access_token: &str) -> Result<UserInfo, ApiError> {
    let res = client()
        .get(USERINFO_ENDPOINT)
        .bearer_auth(access_token)
        .send()
        .await?;
    let status = res.status();
    if !status.is_success() {
        let body = res.text().await.unwrap_or_default();
        return Err(ApiError::Other(format!("userinfo HTTP {status}: {}", short(&body))));
    }
    res.json::<UserInfo>()
        .await
        .map_err(|e| ApiError::Other(format!("解析 userinfo 失败：{e}")))
}

/// POST JSON to a list of fallback endpoints. 403 is returned immediately (account-level).
async fn post_with_fallback(
    endpoints: &[&str],
    access_token: &str,
    payload: &Value,
) -> Result<Value, ApiError> {
    let mut last = String::from("无可用端点");
    for ep in endpoints {
        let res = client()
            .post(*ep)
            .bearer_auth(access_token)
            .header(reqwest::header::USER_AGENT, HUB_USER_AGENT)
            .json(payload)
            .send()
            .await;
        match res {
            Ok(r) => {
                let status = r.status();
                let body = r.text().await.unwrap_or_default();
                if status.is_success() {
                    return serde_json::from_str(&body)
                        .map_err(|e| ApiError::Other(format!("解析响应失败：{e}")));
                }
                if status == reqwest::StatusCode::FORBIDDEN {
                    return Err(ApiError::Forbidden(forbidden_message(&body)));
                }
                if status == reqwest::StatusCode::UNAUTHORIZED {
                    return Err(ApiError::Other(format!("401：{}", extract_message(&body))));
                }
                last = format!("HTTP {status}: {}", extract_message(&body));
            }
            Err(e) => last = format!("网络错误：{e}"),
        }
    }
    Err(ApiError::Other(last))
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct ProjectInfo {
    pub project_id: Option<String>,
    /// normalized: FREE / PRO / ULTRA / raw id
    pub tier: Option<String>,
    pub raw_tier: Option<String>,
    /// `ineligibleTiers[].reasonCode` (e.g. UNSUPPORTED_LOCATION) when no tier is granted
    pub ineligible: Vec<String>,
}

pub async fn load_code_assist(access_token: &str) -> Result<ProjectInfo, ApiError> {
    let v = post_with_fallback(
        &LOAD_CODE_ASSIST,
        access_token,
        &json!({"metadata": {"ideType": "ANTIGRAVITY"}}),
    )
    .await?;
    let project_id = match v.get("cloudaicompanionProject") {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Object(o)) => o.get("id").and_then(|x| x.as_str()).map(String::from),
        _ => None,
    };
    let tier_id = |key: &str| -> Option<String> {
        let t = v.get(key)?;
        t.get("id")
            .or_else(|| t.get("name"))
            .and_then(|x| x.as_str())
            .map(String::from)
    };
    let raw_tier = tier_id("paidTier").or_else(|| tier_id("currentTier"));
    let ineligible: Vec<String> = v
        .get("ineligibleTiers")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|t| {
                    t.get("reasonCode")
                        .or_else(|| t.get("reasonMessage"))
                        .and_then(|x| x.as_str())
                        .map(String::from)
                })
                .collect()
        })
        .unwrap_or_default();
    let tier = match (&raw_tier, ineligible.is_empty()) {
        (Some(r), _) => Some(normalize_tier(r)),
        (None, true) => Some("FREE".to_string()),
        (None, false) => None,
    };
    Ok(ProjectInfo { project_id, tier, raw_tier, ineligible })
}

fn normalize_tier(raw: &str) -> String {
    let l = raw.to_lowercase();
    // g1-ultra-tier / g1-pro-tier / g1-plus-tier / free-tier / standard-tier(→FREE)
    if l.contains("ultra") {
        "ULTRA".into()
    } else if l.contains("pro") {
        "PRO".into()
    } else if l.contains("plus") {
        "PLUS".into()
    } else {
        "FREE".into()
    }
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct QuotaBucket {
    pub bucket_id: String,
    pub window: String,
    pub display_name: Option<String>,
    pub remaining_fraction: f64,
    pub reset_time: Option<String>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct QuotaGroup {
    pub display_name: String,
    pub description: Option<String>,
    pub buckets: Vec<QuotaBucket>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct ModelQuota {
    pub id: String,
    pub display_name: String,
    pub remaining_fraction: Option<f64>,
    pub reset_time: Option<String>,
}

pub async fn quota_summary(
    access_token: &str,
    project_id: Option<&str>,
) -> Result<Vec<QuotaGroup>, ApiError> {
    let payload = match project_id {
        Some(p) => json!({ "project": p }),
        None => json!({}),
    };
    let v = post_with_fallback(&QUOTA_SUMMARY, access_token, &payload).await?;
    let groups = v
        .get("groups")
        .and_then(|g| g.as_array())
        .cloned()
        .unwrap_or_default();
    Ok(groups
        .iter()
        .map(|g| QuotaGroup {
            display_name: str_of(g, "displayName").unwrap_or_default(),
            description: str_of(g, "description"),
            buckets: g
                .get("buckets")
                .and_then(|b| b.as_array())
                .map(|arr| arr.iter().filter_map(parse_bucket).collect())
                .unwrap_or_default(),
        })
        .collect())
}

fn parse_bucket(b: &Value) -> Option<QuotaBucket> {
    let bucket_id = str_of(b, "bucketId").unwrap_or_default();
    let window = str_of(b, "window").unwrap_or_default();
    let reset_time = str_of(b, "resetTime").filter(|s| !s.trim().is_empty());
    // proto3 omits 0.0 → an omitted fraction with a reset time means exhausted
    let remaining_fraction = match b.get("remainingFraction").and_then(|x| x.as_f64()) {
        Some(f) => f.clamp(0.0, 1.0),
        None if reset_time.is_some() || (!bucket_id.is_empty() && !window.is_empty()) => 0.0,
        None => return None,
    };
    Some(QuotaBucket {
        bucket_id,
        window,
        display_name: str_of(b, "displayName"),
        remaining_fraction,
        reset_time,
    })
}

pub async fn available_models(
    access_token: &str,
    project_id: Option<&str>,
) -> Result<Vec<ModelQuota>, ApiError> {
    let payload = match project_id {
        Some(p) => json!({ "project": p }),
        None => json!({}),
    };
    let v = post_with_fallback(&AVAILABLE_MODELS, access_token, &payload).await?;
    let mut out: Vec<ModelQuota> = v
        .get("models")
        .and_then(|m| m.as_object())
        .map(|m| {
            m.iter()
                .map(|(id, info)| {
                    let qi = info.get("quotaInfo");
                    let reset_time = qi
                        .and_then(|q| str_of(q, "resetTime"))
                        .filter(|s| !s.is_empty());
                    let remaining_fraction = qi.and_then(|q| {
                        q.get("remainingFraction")
                            .and_then(|x| x.as_f64())
                            .or(reset_time.as_ref().map(|_| 0.0))
                    });
                    ModelQuota {
                        id: id.clone(),
                        display_name: str_of(info, "displayName").unwrap_or_else(|| id.clone()),
                        remaining_fraction,
                        reset_time,
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| a.display_name.cmp(&b.display_name));
    Ok(out)
}

fn str_of(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(|x| x.as_str()).map(String::from)
}

fn extract_message(body: &str) -> String {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| {
            v.pointer("/error/message")
                .and_then(|m| m.as_str())
                .map(String::from)
        })
        .unwrap_or_else(|| short(body))
}

/// 403 message, plus Google's account verification link when present.
fn forbidden_message(body: &str) -> String {
    fn find_url(v: &Value) -> Option<String> {
        match v {
            Value::Object(o) => o.iter().find_map(|(k, x)| {
                if k.eq_ignore_ascii_case("validation_url") || k.eq_ignore_ascii_case("validationUrl") {
                    x.as_str().map(String::from)
                } else {
                    find_url(x)
                }
            }),
            Value::Array(a) => a.iter().find_map(find_url),
            _ => None,
        }
    }
    let msg = extract_message(body);
    match serde_json::from_str::<Value>(body).ok().as_ref().and_then(find_url) {
        Some(url) => format!("{msg} 验证链接：{url}"),
        None => msg,
    }
}

/// Human explanation for an `ineligibleTiers` reason code.
pub fn explain_ineligible(code: &str) -> String {
    let why = match code {
        "UNSUPPORTED_LOCATION" => "该账号所在地区不支持 Antigravity（Google 会按账号关联的国家/地区和网络出口判断）",
        "INELIGIBLE_ACCOUNT" | "INELIGIBLE_USER" => "该账号不符合 Antigravity 的使用条件",
        "RESTRICTED_AGE" => "账号年龄限制，不符合使用条件",
        "DASHER_USER" | "WORKSPACE_USER" => "Workspace 账号需要管理员开通",
        _ => "Google 判定该账号暂时无法使用 Antigravity",
    };
    format!("{why}（{code}）。RT 本身有效，只是这个账号拿不到额度")
}

fn short(s: &str) -> String {
    let s = s.trim();
    if s.chars().count() > 300 {
        format!("{}…", s.chars().take(300).collect::<String>())
    } else {
        s.to_string()
    }
}
