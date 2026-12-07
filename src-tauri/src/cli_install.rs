//! Put the bundled `gar` CLI on PATH when the GUI starts.
//!
//! - macOS: symlink `/usr/local/bin/gar` (if writable) or `~/.local/bin/gar`
//!   → `Get Antigravity RT.app/Contents/MacOS/gar`, adding `~/.local/bin` to PATH in ~/.zshrc if needed.
//! - Windows: add the install directory (which contains `gar.exe`) to the user PATH.
//!
//! A standalone `gar` installed by the install script is left untouched.

use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Default)]
pub struct CliStatus {
    /// `gar` is available on PATH (or will be in a new terminal)
    pub installed: bool,
    /// where `gar` lives
    pub path: Option<String>,
    pub message: String,
}

fn bundled() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let name = if cfg!(windows) { "gar.exe" } else { "gar" };
    let p = exe.parent()?.join(name);
    p.exists().then_some(p)
}

fn which_gar() -> Option<PathBuf> {
    let name = if cfg!(windows) { "gar.exe" } else { "gar" };
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    // GUI apps on macOS don't inherit the shell PATH
    if let Some(home) = dirs::home_dir() {
        dirs.push(home.join(".local/bin"));
    }
    dirs.push(PathBuf::from("/usr/local/bin"));
    dirs.push(PathBuf::from("/opt/homebrew/bin"));
    dirs.into_iter().map(|d| d.join(name)).find(|p| p.exists())
}

pub fn install() -> CliStatus {
    if cfg!(debug_assertions) {
        // never touch the system from a dev build
        return match which_gar() {
            Some(p) => CliStatus { installed: true, path: Some(p.display().to_string()), message: "开发模式：使用已安装的 gar".into() },
            None => CliStatus { installed: false, path: None, message: "开发模式不会自动安装 gar".into() },
        };
    }
    let Some(src) = bundled() else {
        return match which_gar() {
            Some(p) => CliStatus { installed: true, path: Some(p.display().to_string()), message: "已安装".into() },
            None => CliStatus { installed: false, path: None, message: "安装包里没有找到 gar".into() },
        };
    };
    match platform_install(&src) {
        Ok(s) => s,
        Err(e) => CliStatus { installed: false, path: None, message: format!("自动安装失败：{e}") },
    }
}

#[cfg(unix)]
fn platform_install(src: &Path) -> Result<CliStatus, String> {
    use std::os::unix::fs::symlink;

    let home = dirs::home_dir().ok_or("找不到用户目录")?;
    let usr_local = PathBuf::from("/usr/local/bin");
    let local_bin = home.join(".local/bin");

    // Respect an existing link/file in either location.
    for dir in [&usr_local, &local_bin] {
        let link = dir.join("gar");
        if let Ok(meta) = std::fs::symlink_metadata(&link) {
            if meta.file_type().is_symlink() {
                if std::fs::read_link(&link).ok().as_deref() != Some(src) {
                    std::fs::remove_file(&link).map_err(|e| e.to_string())?;
                    symlink(src, &link).map_err(|e| e.to_string())?;
                }
                return Ok(ok(&link, dir == &local_bin && ensure_path(&home)?));
            }
            // a standalone binary (install script) — leave it alone
            return Ok(CliStatus { installed: true, path: Some(link.display().to_string()), message: "已有独立安装的 gar".into() });
        }
    }

    let dir = if writable(&usr_local) { usr_local } else { local_bin.clone() };
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let link = dir.join("gar");
    symlink(src, &link).map_err(|e| e.to_string())?;
    let rc_changed = dir == local_bin && ensure_path(&home)?;
    Ok(ok(&link, rc_changed))
}

#[cfg(unix)]
fn ok(link: &Path, rc_changed: bool) -> CliStatus {
    CliStatus {
        installed: true,
        path: Some(link.display().to_string()),
        message: if rc_changed { "已安装，新开一个终端即可使用 gar".into() } else { "已安装".into() },
    }
}

#[cfg(unix)]
fn writable(dir: &Path) -> bool {
    let probe = dir.join(".gar-write-test");
    let ok = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

/// Make sure ~/.local/bin is on PATH for new shells. Returns true if an rc file was changed.
#[cfg(unix)]
fn ensure_path(home: &Path) -> Result<bool, String> {
    let rcs = [".zshrc", ".zprofile", ".bashrc", ".bash_profile", ".profile"];
    let mentioned = rcs.iter().any(|f| {
        std::fs::read_to_string(home.join(f))
            .map(|s| s.contains(".local/bin"))
            .unwrap_or(false)
    });
    if mentioned {
        return Ok(false);
    }
    let rc = home.join(".zshrc");
    let mut text = std::fs::read_to_string(&rc).unwrap_or_default();
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str("\n# Added by Get Antigravity RT (gar CLI)\nexport PATH=\"$HOME/.local/bin:$PATH\"\n");
    std::fs::write(&rc, text).map_err(|e| e.to_string())?;
    Ok(true)
}

#[cfg(windows)]
fn platform_install(src: &Path) -> Result<CliStatus, String> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
    use winreg::RegKey;

    let dir = src.parent().ok_or("无效路径")?.display().to_string();
    let env = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags("Environment", KEY_READ | KEY_WRITE)
        .map_err(|e| e.to_string())?;
    let current: String = env.get_value("Path").unwrap_or_default();
    let present = current
        .split(';')
        .any(|p| p.trim().trim_end_matches('\\').eq_ignore_ascii_case(dir.trim_end_matches('\\')));
    if present {
        return Ok(CliStatus { installed: true, path: Some(src.display().to_string()), message: "已安装".into() });
    }
    let new = if current.trim().is_empty() {
        dir.clone()
    } else {
        format!("{};{}", current.trim_end_matches(';'), dir)
    };
    let value = winreg::RegValue {
        vtype: winreg::enums::RegType::REG_EXPAND_SZ,
        bytes: new
            .encode_utf16()
            .chain(std::iter::once(0))
            .flat_map(|c| c.to_le_bytes())
            .collect(),
    };
    env.set_raw_value("Path", &value).map_err(|e| e.to_string())?;
    broadcast_env_change();
    Ok(CliStatus {
        installed: true,
        path: Some(src.display().to_string()),
        message: "已安装，新开一个终端即可使用 gar".into(),
    })
}

#[cfg(windows)]
fn broadcast_env_change() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE};
    let s: Vec<u16> = "Environment\0".encode_utf16().collect();
    unsafe {
        SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, s.as_ptr() as isize, SMTO_ABORTIFHUNG, 2000, std::ptr::null_mut());
    }
}
