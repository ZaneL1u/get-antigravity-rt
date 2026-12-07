// Demo data for screenshots / UI development: `VITE_DEMO=1 pnpm tauri dev`
import type { Account, QuotaGroup } from "./api"

const h = (n: number) => new Date(Date.now() + n * 3600_000).toISOString()
const groups = (g5: number, g7: number, c5: number, c7: number): QuotaGroup[] => [
  {
    display_name: "Gemini",
    buckets: [
      { bucket_id: "gemini-5h", window: "5h", remaining_fraction: g5, reset_time: h(2.4) },
      { bucket_id: "gemini-weekly", window: "7d", remaining_fraction: g7, reset_time: h(96) },
    ],
  },
  {
    display_name: "Claude & GPT-OSS",
    buckets: [
      { bucket_id: "3p-5h", window: "5h", remaining_fraction: c5, reset_time: h(3.1) },
      { bucket_id: "3p-weekly", window: "7d", remaining_fraction: c7, reset_time: h(120) },
    ],
  },
]
const models = (f: number) => [
  { id: "gemini-3-pro-high", display_name: "Gemini 3 Pro (High)", remaining_fraction: f, reset_time: h(2.4) },
  { id: "gemini-3-pro-low", display_name: "Gemini 3 Pro (Low)", remaining_fraction: Math.min(1, f + 0.2), reset_time: h(2.4) },
  { id: "gemini-3-flash", display_name: "Gemini 3 Flash", remaining_fraction: 1, reset_time: null },
  { id: "claude-sonnet-4-5", display_name: "Claude Sonnet 4.5", remaining_fraction: f * 0.7, reset_time: h(3.1) },
  { id: "claude-opus-4-5-thinking", display_name: "Claude Opus 4.5 (Thinking)", remaining_fraction: f * 0.5, reset_time: h(3.1) },
  { id: "gpt-oss-120b", display_name: "GPT-OSS 120B (Medium)", remaining_fraction: 0.92, reset_time: h(3.1) },
]
const rt = (s: string) => `1//0e${s}${"x".repeat(80)}`.slice(0, 103)
const now = Date.now()
let seq = 0
const mk = (email: string, tier: string, q: [number, number, number, number] | null, extra: Partial<Account> = {}): Account => ({
  id: `demo-${++seq}`,
  email,
  name: email.split("@")[0],
  picture: null,
  refresh_token: rt(Math.random().toString(36).slice(2) + "LkZ3mQp9"),
  project_id: `able-${seq}-demo-${tier.toLowerCase()}`,
  tier,
  raw_tier: `g1-${tier.toLowerCase()}-tier`,
  archived: false,
  note: "",
  status: "ok",
  last_error: null,
  quota: q ? { fetched_at: now - 60_000 * seq, groups: groups(...q), models: models(q[0]) } : null,
  created_at: now - seq * 86400_000,
  updated_at: now,
  authorized_at: now - seq * 86400_000,
  checked_at: now - 60_000 * seq,
  ...extra,
})

export const demoAccounts: Account[] = [
  mk("aurora.lin@gmail.com", "ULTRA", [0.92, 0.81, 0.64, 0.77], { note: "主力号" }),
  mk("kai.moonwalker@gmail.com", "PRO", [0.38, 0.66, 0.12, 0.41]),
  mk("orbit.dev.team@gmail.com", "PRO", [1, 0.97, 1, 0.95], { note: "团队共享" }),
  mk("nova.chen.ai@gmail.com", "FREE", [0.05, 0.22, 0, 0.18]),
  mk("zero.g.tester@gmail.com", "FREE", null, {
    status: "invalid",
    last_error: "refresh token 已失效：invalid_grant: Token has been expired or revoked.",
  }),
  mk("blocked.sample@gmail.com", "PRO", [0.5, 0.5, 0.5, 0.5], {
    status: "forbidden",
    last_error: "账号受限 (403)：Verify your account to continue.",
  }),
  mk("legacy.backup@gmail.com", "FREE", [1, 1, 1, 1], { archived: true, note: "旧号，备用" }),
]

export async function demoInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  await new Promise((r) => setTimeout(r, 300))
  const find = (id: unknown) => demoAccounts.find((a) => a.id === id)!
  switch (cmd) {
    case "list_accounts":
      return demoAccounts.map((a) => ({ ...a })) as T
    case "data_path":
      return "~/Library/Application Support/io.github.get-antigravity-rt/accounts.json" as T
    case "refresh_account": {
      const a = find(args?.id)
      a.checked_at = Date.now()
      return { ...a } as T
    }
    case "set_archived":
      for (const id of args?.ids as string[]) find(id).archived = args?.archived as boolean
      return undefined as T
    case "get_access_token":
      return "ya29.demo-access-token" as T
    case "cli_status":
    case "install_cli":
      return { installed: true, path: "/usr/local/bin/gar", message: "已安装" } as T
    case "oauth_start":
      return "https://accounts.google.com/o/oauth2/v2/auth?demo=1" as T
    case "oauth_wait":
      return new Promise(() => {}) as T
    default:
      return undefined as T
  }
}
