<div align="center">

<img src="docs/logo.png" width="96" alt="Get Antigravity RT" />

# Get Antigravity RT

**一键提取 [Antigravity](https://antigravity.google) 的 Google OAuth refresh token，管理多个账号，检测 5 小时 / 7 天用量。**
**桌面版 + 命令行 `gar`，两边数据实时同步。**

Tauri v2 · React 19 · shadcn/ui (Base UI) · Tailwind CSS v4 · Rust · ratatui

[中文](#中文) · [English](#english)

</div>

![screenshot](docs/screenshot-dark.png)

---

## 中文

手上 Antigravity 账号一多，refresh token（下文简称 RT）就很难管：哪个 RT 还能用、哪个号的额度快用完了、哪个号被风控了，都得自己一个个去试。

Get Antigravity RT 把这些事放进一个桌面应用和一个命令行工具里：点一下（或敲一行命令）授权，RT 自动保存，随后自动检测账号状态和各窗口剩余额度。

### 快速开始

**只想拿一个 RT**（macOS，一句话，stdout 只有 RT，适合给别的程序用）：

```bash
RT=$(curl -fsSL https://raw.githubusercontent.com/ZaneL1u/get-antigravity-rt/main/scripts/get-rt.sh | sh)
```

Windows PowerShell：

```powershell
$rt = irm https://raw.githubusercontent.com/ZaneL1u/get-antigravity-rt/main/scripts/get-rt.ps1 | iex
```

浏览器会自动打开 Google 登录页，授权完成后 RT 就在变量里了（屏幕上不显示，`echo "$RT"` 查看）。之后那行「检测账号额度」是账号本身的检测结果，就算显示「无资格」或「受限」，RT 也已经拿到了。账号同时会保存下来，之后用 `gar` 或桌面版都能看到。

**安装命令行 `gar`**：

```bash
# macOS (Apple Silicon)
curl -fsSL https://raw.githubusercontent.com/ZaneL1u/get-antigravity-rt/main/scripts/install.sh | sh
```

```powershell
# Windows x64
irm https://raw.githubusercontent.com/ZaneL1u/get-antigravity-rt/main/scripts/install.ps1 | iex
```

**安装桌面版**：到 [Releases](../../releases/latest) 下载。桌面版自带 `gar`，第一次打开时会自动把它加进 PATH，不用再单独装。

| 平台 | 桌面版 | 只要命令行 |
| --- | --- | --- |
| macOS (Apple Silicon) | `Get.Antigravity.RT_x.y.z_aarch64.dmg` | `gar-darwin-arm64` |
| Windows x64 | `Get.Antigravity.RT_x.y.z_x64-setup.exe` / `.msi` | `gar-windows-amd64.exe` |

macOS 安装包没有签名，第一次打开如果提示「已损坏」或「无法验证开发者」，在终端执行：

```bash
xattr -cr "/Applications/Get Antigravity RT.app"
```

### 命令行 gar

```
gar login                     浏览器授权，stdout 输出 RT（提示信息走 stderr）
gar login --json              输出 {"email": ..., "refresh_token": ...}
gar login --hint a@gmail.com  重新授权某个账号
gar ls                        交互式列表（TUI）
gar ls a@gmail.com            直接复制该账号的 RT（邮箱写一部分也行，能唯一匹配即可）
gar rt [邮箱]                  输出 RT，不带邮箱 = 最近授权的那个
gar at [邮箱]                  用 RT 换一个 access token 输出（约 1 小时有效）
gar refresh [邮箱]             检测 RT 是否有效并刷新 5h / 7d 用量
gar import [文件|-]            导入 RT（纯文本 / antigravity_tokens.json / JSON / CSV）
gar export -f agy|json|txt|csv [-o 文件]
gar archive / unarchive / rm <邮箱>
gar path                      数据文件位置
```

`gar ls` 的 TUI：

```
 ▲ gar   Get Antigravity RT   4 个在用 · 3 个正常 · 1 个归档
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  账号                              状态        5h 剩余（最低）    7d 剩余（最低）    检测于   │
│▌ aurora.lin@gmail.com ULTRA        ● 正常      ━━━━━━━━━━━━  64%  ━━━━━━━━━━━━  77%  刚刚     │
│  kai.moonwalker@gmail.com PRO      ● 正常      ━━━━━━━━━━━━  12%  ━━━━━━━━━━━━  41%  刚刚     │
│  nova.chen.ai@gmail.com FREE       ● 正常      ━━━━━━━━━━━━   0%  ━━━━━━━━━━━━  18%  刚刚     │
│  zero.g.tester@gmail.com FREE      ● RT 失效                 —                  —    刚刚     │
╰──────────────────────────────────────────────────────────────────────────────────────╯
╭ 详情 ────────────────────────────────────────────────────────────────────────────────╮
│aurora.lin@gmail.com  ● 正常   g1-ultra-tier   RT 1//0e1l94u…xxxxxx                    │
│Gemini            5h ━━━━━━━━━━━━━━━━  92% ↻2h23m     7d ━━━━━━━━━━━━━━━━  81% ↻3d23h  │
│Claude & GPT-OSS  5h ━━━━━━━━━━━━━━━━  64% ↻3h05m     7d ━━━━━━━━━━━━━━━━  77% ↻4d23h  │
╰──────────────────────────────────────────────────────────────────────────────────────╯
 ↑↓ 移动  c 复制RT  a 复制AT  r/R 检测/全部  n 新授权  l 重新授权  x 归档  d 删除  Tab 归档视图  / 搜索  q 退出
```

输出被管道接走时（`gar ls | cat`、`RT=$(gar ls a@gmail.com)`）不会进 TUI，也不带颜色，方便脚本使用。

### 桌面版功能

- **一键授权提取 RT**：默认浏览器打开 Google 登录页，同意后 RT 自动保存。本地起一个随机端口的回调服务，授权码只在本机流转。授权弹窗里也能复制授权链接，换别的浏览器 / Chrome 档案登录。
- **重新授权**：RT 失效时对单个账号点「重新授权」，带上 `login_hint` 直接定位到这个邮箱，新 RT 按邮箱覆盖旧的。
- **用量检测**：每个额度分组（Gemini、Claude / GPT-OSS 等）的 **5 小时** 与 **7 天** 窗口剩余比例和重置倒计时，每个模型的剩余额度，账号套餐（FREE / PRO / ULTRA）与 Project ID。
- **状态识别**：「正常」「RT 失效」（`invalid_grant`，需要重新授权）、「受限」（403：封禁 / 需要验证；需要验证时会给出「去 Google 验证账号」的链接）、「无资格」（RT 有效，但 Google 不给这个账号分配 Antigravity 套餐，比如账号地区不支持 `UNSUPPORTED_LOCATION`）和「检测失败」（网络等临时问题）。
- **账号管理**：搜索、按 5h / 7d 余量排序、批量检测、备注、归档 / 取消归档、删除。
- **复制与导出**：复制 RT、Access Token 或 JSON；批量复制 RT；导出为 `antigravity_tokens.json`、完整 JSON、纯文本或 CSV。
- **导入**：粘贴 RT 或导入文件，每个 RT 先向 Google 验证，再按邮箱合并去重。
- 深色 / 浅色主题，启动时自动检测（可关），快捷键 `⌘/Ctrl + N` 授权、`⌘/Ctrl + R` 全部检测、`⌘/Ctrl + F` 搜索。

<table>
<tr>
<td><img src="docs/screenshot-detail.png" alt="账号详情" /></td>
<td><img src="docs/screenshot-light.png" alt="浅色主题" /></td>
</tr>
</table>

> 截图里的账号都是演示数据（`pnpm dev:demo`）。

### 桌面版和命令行怎么同步

两边读写同一个 `accounts.json`，每次写入都加文件锁、原子替换，可以同时运行。桌面版会监听这个文件，`gar login` / `gar refresh` / `gar archive` 之后界面马上更新；反过来桌面版的改动，`gar ls` 也会实时刷新。

| 平台 | 数据文件 |
| --- | --- |
| macOS | `~/Library/Application Support/io.github.get-antigravity-rt/accounts.json` |
| Windows | `%APPDATA%\io.github.get-antigravity-rt\accounts.json` |

文件权限 `600`，不会上传到任何地方。设置环境变量 `GAR_HOME` 可以换目录（测试时有用）。Access token 只缓存在内存里，不落盘。

桌面版自动安装 `gar` 的方式：

- macOS：把 `/usr/local/bin/gar`（不可写时用 `~/.local/bin/gar`，并在 `~/.zshrc` 补上 PATH）软链到 `Get Antigravity RT.app/Contents/MacOS/gar`；
- Windows：把安装目录（里面有 `gar.exe`）加进用户 PATH。

如果之前已经用安装脚本装过独立的 `gar`，桌面版不会覆盖它。侧栏左下角能看到 `gar` 的安装状态。

**RT 等同于账号的长期登录凭据**，导出文件、复制出去的内容请自己保管好，不要提交到 Git 仓库或发到公开场合。

### 工作原理

1. 授权：使用 Antigravity 桌面客户端的公开 OAuth Client，`access_type=offline` + `prompt=consent` 换取 refresh token，回调地址是 `http://localhost:<随机端口>/oauth-callback`。
2. 识别账号：用 access token 调 Google `userinfo` 拿邮箱、昵称、头像。
3. 用量检测（每个接口都按 Daily → Sandbox → Prod 端点依次回退）：
   - `v1internal:loadCodeAssist`：Project ID 与套餐；
   - `v1internal:retrieveUserQuotaSummary`：按分组返回 5h / 7d 窗口的 `remainingFraction` 与 `resetTime`；
   - `v1internal:fetchAvailableModels`：每个模型的额度。

这些都是非公开的内部接口，Google 随时可能调整，检测结果仅供参考。

### 从源码运行

需要 [Node.js](https://nodejs.org/) 20+、[pnpm](https://pnpm.io/)、[Rust](https://rustup.rs/) stable，以及 [Tauri 的系统依赖](https://tauri.app/start/prerequisites/)。

```bash
git clone https://github.com/ZaneL1u/get-antigravity-rt.git
cd get-antigravity-rt
pnpm install
pnpm tauri dev                 # 桌面版（会先编译 gar 作为 sidecar）
pnpm dev:demo                  # 桌面版 + 演示数据，不碰真实账号
cargo run -p gar-cli -- ls     # 命令行
pnpm tauri build               # 打包
cargo test -p gar-core         # 测试（会真实请求 Google token 端点）
```

### 项目结构

```
crates/gar-core/      共享核心：OAuth、额度接口、账号存储（加锁）、导入导出
crates/gar-cli/       命令行 gar（clap + ratatui TUI）
src-tauri/            桌面版后端（Tauri 命令、文件监听、自动安装 gar）
src/                  桌面版前端（React + shadcn/ui on Base UI + Tailwind v4）
scripts/              一键安装 / 拿 RT 的脚本，sidecar 构建脚本
```

### 发布

推一个 `v*` 标签，GitHub Actions 会构建 macOS (Apple Silicon) 和 Windows x64 的桌面安装包，以及两个平台的独立 `gar`，一起发布到 Release：

```bash
git tag v0.1.0 && git push origin v0.1.0
```

### 免责声明

本项目与 Google、Antigravity 没有任何关联，仅供学习研究和管理你自己的账号使用。使用内部接口和第三方方式获取凭据可能违反相关服务条款，账号风险由使用者自行承担。

### 致谢

- [kknd0/antigravity-oauth](https://github.com/kknd0/antigravity-oauth)：OAuth 提取思路与 `antigravity_tokens.json` 格式
- [lbjlaq/Antigravity-Manager](https://github.com/lbjlaq/Antigravity-Manager)：额度接口与字段含义参考
- [shadcn/ui](https://ui.shadcn.com) · [Base UI](https://base-ui.com) · [Tauri](https://tauri.app) · [ratatui](https://ratatui.rs)

---

## English

**Get Antigravity RT** grabs your Antigravity Google OAuth **refresh token** in one click and manages all your accounts, as a desktop app and as a CLI (`gar`) that share the same data in real time.

### Quick start

```bash
# macOS (Apple Silicon): print a refresh token, nothing else on stdout
RT=$(curl -fsSL https://raw.githubusercontent.com/ZaneL1u/get-antigravity-rt/main/scripts/get-rt.sh | sh)

# install the CLI
curl -fsSL https://raw.githubusercontent.com/ZaneL1u/get-antigravity-rt/main/scripts/install.sh | sh
```

```powershell
# Windows x64
$rt = irm https://raw.githubusercontent.com/ZaneL1u/get-antigravity-rt/main/scripts/get-rt.ps1 | iex
irm https://raw.githubusercontent.com/ZaneL1u/get-antigravity-rt/main/scripts/install.ps1 | iex
```

Desktop builds (macOS Apple Silicon, Windows x64) are on the [Releases](../../releases/latest) page. The desktop app ships `gar` and puts it on your PATH on first launch.

### CLI

`gar login` (RT to stdout), `gar ls` (interactive TUI: ↑↓ to move, `c` to copy the RT, `r`/`R` to check, `n` to add), `gar ls <email>` (copy that account's RT), `gar rt`, `gar at`, `gar refresh`, `gar import`, `gar export`, `gar archive`, `gar rm`, `gar path`. Output is plain and uncoloured when piped.

### Desktop features

One-click OAuth (loopback, random port), re-authorize with `login_hint`, **5-hour / 7-day** quota windows per group with reset countdowns, per-model quota, plan tier, status detection (OK / RT revoked / restricted with a verification link / error), search, sort, notes, archive, batch operations, copy RT / access token, import & export (`antigravity_tokens.json`, JSON, TXT, CSV), dark / light theme.

### Data & sync

Both the app and `gar` use `accounts.json` in the app data directory (`~/Library/Application Support/io.github.get-antigravity-rt/` on macOS, `%APPDATA%\io.github.get-antigravity-rt\` on Windows), with file locking and atomic writes; the app watches the file and refreshes instantly. Override with `GAR_HOME`. Access tokens stay in memory. Treat refresh tokens like passwords.

### Build from source

```bash
pnpm install
pnpm tauri dev            # desktop (builds gar as a sidecar first)
cargo run -p gar-cli -- ls
pnpm tauri build
```

### Disclaimer

Not affiliated with Google or Antigravity. The quota endpoints are undocumented internal APIs and may change at any time. Use at your own risk.

### License

[MIT](LICENSE)
