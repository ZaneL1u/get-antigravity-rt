<div align="center">

<img src="docs/logo.png" width="96" alt="Get Antigravity RT" />

# Get Antigravity RT

**一键提取 [Antigravity](https://antigravity.google) 的 Google OAuth refresh token，并在桌面端统一管理多个账号、检测 5 小时 / 7 天用量。**

Tauri v2 · React 19 · shadcn/ui (Base UI) · Tailwind CSS v4

[中文](#中文) · [English](#english)

</div>

![screenshot](docs/screenshot-dark.png)

---

## 中文

这个项目是 [kknd0/antigravity-oauth](https://github.com/kknd0/antigravity-oauth) 的 GUI 扩展版。原项目是一个命令行 / 网页小工具，授权一次拿一个 refresh token（下文简称 RT）存进 `antigravity_tokens.json`。账号一多就会遇到几个问题：哪个 RT 还能用、哪个号的额度快用完了、哪个号被风控了，都得自己一个个去试。

Get Antigravity RT 把这些事放进一个桌面应用里：点一下授权，RT 自动进列表，随后自动检测账号状态和各窗口剩余额度。

### 功能

- **一键授权提取 RT**：点「授权新账号」，默认浏览器打开 Google 登录页，同意后 RT 自动保存。本地起一个随机端口的回调服务，授权码只在本机流转。
- **用别的浏览器 / Chrome 档案登录**：授权弹窗里可以复制授权链接，粘到任意浏览器打开都能回调，方便多账号切换。
- **重新授权**：RT 失效、或想刷新权限时，对单个账号点「重新授权」，会带上 `login_hint` 直接定位到这个邮箱，新 RT 按邮箱覆盖旧的。
- **用量检测**：调用 Antigravity 官方客户端用的 Cloud Code 接口，展示
  - 每个额度分组（Gemini、Claude / GPT-OSS 等）的 **5 小时** 与 **7 天** 窗口剩余比例和重置倒计时；
  - 每个模型的剩余额度；
  - 账号套餐（FREE / PRO / ULTRA）与 Project ID。
- **状态识别**：自动区分「正常」「RT 失效」（`invalid_grant`，需要重新授权）、「受限」（403：封禁、需要验证、地区不支持）和「检测失败」（网络等临时问题）。
- **账号管理**：搜索、按 5h / 7d 余量排序、批量检测、备注、归档 / 取消归档、删除。
- **复制与导出**：一键复制单个 RT、Access Token（自动用 RT 换取，约 1 小时有效）或 JSON；批量复制选中账号的 RT；导出为
  - `antigravity_tokens.json`（与原版格式兼容）
  - 完整 JSON（含套餐、额度、备注、归档状态）
  - 纯文本（每行一个 RT）
  - CSV
- **导入**：粘贴 RT、或导入 `antigravity_tokens.json` / 导出的 JSON / CSV。每个 RT 先向 Google 换一次 access token 验证，再按邮箱合并去重。
- 深色 / 浅色主题，启动时自动检测（可关），快捷键 `⌘/Ctrl + N` 授权、`⌘/Ctrl + R` 全部检测、`⌘/Ctrl + F` 搜索。

<table>
<tr>
<td><img src="docs/screenshot-detail.png" alt="账号详情" /></td>
<td><img src="docs/screenshot-light.png" alt="浅色主题" /></td>
</tr>
</table>

> 截图里的账号都是演示数据（`pnpm dev:demo`）。

### 下载

到 [Releases](../../releases) 下载对应平台的安装包：

| 平台 | 文件 |
| --- | --- |
| macOS (Apple Silicon) | `Get.Antigravity.RT_x.y.z_aarch64.dmg` |
| macOS (Intel) | `Get.Antigravity.RT_x.y.z_x64.dmg` |
| Windows | `.msi` 或 `-setup.exe` |
| Linux | `.AppImage` / `.deb` / `.rpm` |

macOS 安装包没有签名，第一次打开如果提示「已损坏」或「无法验证开发者」，在终端执行：

```bash
xattr -cr "/Applications/Get Antigravity RT.app"
```

### 数据存在哪

所有账号保存在本机应用数据目录的 `accounts.json`，文件权限 `600`，不会上传到任何地方：

| 平台 | 路径 |
| --- | --- |
| macOS | `~/Library/Application Support/io.github.get-antigravity-rt/accounts.json` |
| Windows | `%APPDATA%\io.github.get-antigravity-rt\accounts.json` |
| Linux | `~/.local/share/io.github.get-antigravity-rt/accounts.json` |

应用左下角会显示完整路径，点一下即可复制。Access token 只缓存在内存里，不落盘。

**RT 等同于账号的长期登录凭据**，导出文件、复制出去的内容请自己保管好，不要提交到 Git 仓库或发到公开场合。

### 工作原理

1. 授权：使用 Antigravity 桌面客户端的公开 OAuth Client（与原项目、Antigravity-Manager 相同），`access_type=offline` + `prompt=consent` 换取 refresh token。回调地址是 `http://localhost:<随机端口>/oauth-callback`。
2. 识别账号：用 access token 调 Google `userinfo` 拿邮箱、昵称、头像。
3. 用量检测（每个接口都按 Daily → Sandbox → Prod 端点依次回退）：
   - `v1internal:loadCodeAssist`：拿 Project ID 与套餐；
   - `v1internal:retrieveUserQuotaSummary`：按分组返回 5h / 7d 窗口的 `remainingFraction` 与 `resetTime`；
   - `v1internal:fetchAvailableModels`：返回每个模型的额度。

这些都是非公开的内部接口，Google 随时可能调整。检测结果仅供参考。

### 从源码运行

需要 [Node.js](https://nodejs.org/) 20+、[pnpm](https://pnpm.io/)、[Rust](https://rustup.rs/) stable，以及 [Tauri 的系统依赖](https://tauri.app/start/prerequisites/)。

```bash
git clone https://github.com/ZaneL1u/get-antigravity-rt.git
cd get-antigravity-rt
pnpm install
pnpm tauri dev
```

不想登录真实账号、只想调界面：

```bash
pnpm dev:demo
```

打包：

```bash
pnpm tauri build
```

运行 Rust 测试（会真实请求 Google token 端点，验证回调与错误分类）：

```bash
cargo test --manifest-path src-tauri/Cargo.toml
```

### 项目结构

```
src/                      前端 (React + shadcn/ui on Base UI + Tailwind v4)
  App.tsx                 主界面：侧栏、列表、批量操作、快捷键
  components/             账号行、详情、授权 / 导入 / 导出弹窗、额度条
  components/ui/          shadcn 组件（base-nova 风格，底层 @base-ui/react）
  lib/api.ts              Tauri 命令封装与类型
  lib/transfer.ts         导出格式与 RT 解析
  lib/demo.ts             演示数据
src-tauri/src/
  google.rs               OAuth、userinfo、Cloud Code 额度接口
  oauth.rs                本地回调服务（随机端口，10 分钟超时，可取消）
  store.rs                账号持久化
  lib.rs                  Tauri 命令
```

### 发布

推一个 `v*` 标签，GitHub Actions 会构建 macOS (arm64 / x64)、Windows、Linux 安装包并发布到 Release：

```bash
git tag v0.1.0 && git push origin v0.1.0
```

### 免责声明

本项目与 Google、Antigravity 没有任何关联，仅供学习研究和管理你自己的账号使用。使用内部接口和第三方方式获取凭据可能违反相关服务条款，账号风险由使用者自行承担。

### 致谢

- [kknd0/antigravity-oauth](https://github.com/kknd0/antigravity-oauth)：OAuth 提取思路与 `antigravity_tokens.json` 格式
- [lbjlaq/Antigravity-Manager](https://github.com/lbjlaq/Antigravity-Manager)：额度接口与字段含义参考
- [shadcn/ui](https://ui.shadcn.com) · [Base UI](https://base-ui.com) · [Tauri](https://tauri.app)

---

## English

**Get Antigravity RT** is a desktop GUI built on top of [kknd0/antigravity-oauth](https://github.com/kknd0/antigravity-oauth). Click once to sign in with Google and grab your Antigravity OAuth **refresh token**, then manage all your accounts in one place.

### Features

- One-click OAuth via a loopback server on a random port; copy the auth URL to use another browser / Chrome profile.
- Re-authorize a single account (pre-filled with `login_hint`); new tokens are merged by email.
- Usage check: **5-hour** and **7-day** windows per quota group, per-model remaining quota, reset countdowns, plan tier (FREE / PRO / ULTRA).
- Status detection: OK / RT revoked (`invalid_grant`) / restricted (403) / transient error.
- Search, sort by 5h / 7d remaining, batch check, notes, archive, delete.
- Copy RT / access token / JSON; export as `antigravity_tokens.json` (compatible with the original tool), full JSON, plain text or CSV.
- Import refresh tokens from text, `antigravity_tokens.json`, JSON or CSV — each token is verified before being saved.
- Dark / light theme, auto-check on launch, keyboard shortcuts.

### Install

Grab a build from [Releases](../../releases). On macOS, if the app is reported as damaged, run `xattr -cr "/Applications/Get Antigravity RT.app"`.

### Build from source

```bash
pnpm install
pnpm tauri dev      # run
pnpm dev:demo       # run with demo data
pnpm tauri build    # bundle
```

Requires Node.js 20+, pnpm, stable Rust and the [Tauri prerequisites](https://tauri.app/start/prerequisites/).

### Privacy

Accounts are stored locally in `accounts.json` under the app data directory (mode `600`). Access tokens live in memory only. Nothing is sent anywhere except Google's own endpoints. Treat refresh tokens like passwords.

### Disclaimer

Not affiliated with Google or Antigravity. The quota endpoints are undocumented internal APIs and may change at any time. Use at your own risk.

### License

[MIT](LICENSE)
