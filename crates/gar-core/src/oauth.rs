//! Loopback OAuth flow: bind 127.0.0.1:<random>, hand the auth URL to the UI,
//! wait for Google to redirect back with `?code=`, then exchange it.

use crate::google::{self, TokenResponse};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::oneshot;

pub struct PendingFlow {
    pub listener: TcpListener,
    pub redirect_uri: String,
    pub cancel_rx: oneshot::Receiver<()>,
}

pub async fn prepare(login_hint: Option<&str>) -> Result<(PendingFlow, String, oneshot::Sender<()>), String> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| format!("无法启动本地回调服务：{e}"))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let redirect_uri = format!("http://localhost:{port}/oauth-callback");
    let url = google::build_auth_url(&redirect_uri, login_hint);
    let (tx, rx) = oneshot::channel();
    Ok((
        PendingFlow { listener, redirect_uri, cancel_rx: rx },
        url,
        tx,
    ))
}

/// Wait (max 10 min) for the browser callback and exchange the code.
pub async fn wait(flow: PendingFlow) -> Result<TokenResponse, String> {
    let PendingFlow { listener, redirect_uri, mut cancel_rx } = flow;
    let deadline = tokio::time::sleep(Duration::from_secs(600));
    tokio::pin!(deadline);

    loop {
        let accepted = tokio::select! {
            _ = &mut deadline => return Err("授权超时（10 分钟）".into()),
            _ = &mut cancel_rx => return Err("已取消授权".into()),
            r = listener.accept() => r,
        };
        let (mut sock, _) = match accepted {
            Ok(x) => x,
            Err(_) => continue,
        };

        let mut buf = vec![0u8; 8192];
        let n = match tokio::time::timeout(Duration::from_secs(5), sock.read(&mut buf)).await {
            Ok(Ok(n)) => n,
            _ => continue,
        };
        let req = String::from_utf8_lossy(&buf[..n]);
        let path = req
            .lines()
            .next()
            .and_then(|l| l.split_whitespace().nth(1))
            .unwrap_or("/")
            .to_string();

        if !path.starts_with("/oauth-callback") {
            // favicon etc.
            let _ = respond(&mut sock, 404, "").await;
            continue;
        }

        let parsed = url::Url::parse(&format!("http://localhost{path}")).ok();
        let get = |k: &str| {
            parsed.as_ref().and_then(|u| {
                u.query_pairs()
                    .find(|(kk, _)| kk == k)
                    .map(|(_, v)| v.to_string())
            })
        };

        if let Some(err) = get("error") {
            let _ = respond(&mut sock, 400, &page(false, &format!("授权被拒绝：{err}"))).await;
            return Err(format!("授权被拒绝：{err}"));
        }
        let Some(code) = get("code") else {
            let _ = respond(&mut sock, 400, &page(false, "回调中没有 code")).await;
            continue;
        };

        return match google::exchange_code(&code, &redirect_uri).await {
            Ok(tokens) => {
                let _ = respond(&mut sock, 200, &page(true, "已拿到 refresh token，回到 Get Antigravity RT 或终端查看即可。")).await;
                Ok(tokens)
            }
            Err(e) => {
                let msg = e.to_string();
                let _ = respond(&mut sock, 500, &page(false, &msg)).await;
                Err(msg)
            }
        };
    }
}

async fn respond(sock: &mut tokio::net::TcpStream, status: u16, body: &str) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        _ => "Internal Server Error",
    };
    let resp = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    sock.write_all(resp.as_bytes()).await?;
    sock.shutdown().await
}

fn page(ok: bool, msg: &str) -> String {
    let (title, color, icon) = if ok {
        ("授权成功", "#22c55e", "✓")
    } else {
        ("授权失败", "#ef4444", "✕")
    };
    let msg = msg.replace('<', "&lt;").replace('>', "&gt;");
    format!(
        r#"<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><title>Get Antigravity RT · {title}</title>
<style>
body{{margin:0;min-height:100vh;display:grid;place-items:center;background:#0a0a0b;color:#e4e4e7;
font-family:-apple-system,BlinkMacSystemFont,"PingFang SC","Segoe UI",sans-serif}}
.c{{max-width:420px;padding:40px;border:1px solid #27272a;border-radius:16px;background:#111113;text-align:center}}
.i{{width:52px;height:52px;margin:0 auto 16px;border-radius:999px;display:grid;place-items:center;font-size:26px;
background:{color}22;color:{color}}}
h1{{font-size:20px;margin:0 0 8px}} p{{color:#a1a1aa;font-size:14px;line-height:1.6;margin:0;word-break:break-all}}
small{{display:block;margin-top:20px;color:#52525b}}
</style></head><body><div class="c"><div class="i">{icon}</div><h1>{title}</h1><p>{msg}</p>
<small>可以关闭此页面</small></div></body></html>"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn callback_roundtrip_with_fake_code() {
        let (flow, url, _tx) = prepare(Some("someone@gmail.com")).await.unwrap();
        assert!(url.contains("access_type=offline"));
        assert!(url.contains("login_hint=someone%40gmail.com"));
        let cb = format!("{}?code=fake-code&scope=x", flow.redirect_uri);
        let waiter = tokio::spawn(wait(flow));
        let body = reqwest::get(&cb).await.unwrap().text().await.unwrap();
        assert!(body.contains("授权失败"));
        let err = waiter.await.unwrap().unwrap_err();
        println!("exchange error = {err}");
        assert!(err.contains("invalid_grant") || err.contains("失效"));
    }

    #[tokio::test]
    async fn fake_refresh_token_is_invalid_grant() {
        let e = google::refresh_access_token("1//0fake-refresh-token").await.unwrap_err();
        println!("{e}");
        assert!(matches!(e, google::ApiError::InvalidGrant(_)));
    }

    #[tokio::test]
    async fn cancel_works() {
        let (flow, _url, tx) = prepare(None).await.unwrap();
        let waiter = tokio::spawn(wait(flow));
        tx.send(()).unwrap();
        assert!(waiter.await.unwrap().unwrap_err().contains("取消"));
    }
}
