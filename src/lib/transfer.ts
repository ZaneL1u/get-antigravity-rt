import type { Account } from "./api"

export type ExportFormat = "agy" | "full" | "txt" | "csv"

export const exportFormats: { value: ExportFormat; label: string; ext: string; desc: string }[] = [
  { value: "agy", label: "antigravity_tokens.json", ext: "json", desc: "与 antigravity-oauth 原版格式兼容" },
  { value: "full", label: "完整 JSON", ext: "json", desc: "含套餐、额度、备注、归档状态" },
  { value: "txt", label: "纯文本 RT", ext: "txt", desc: "每行一个 refresh_token" },
  { value: "csv", label: "CSV", ext: "csv", desc: "email, refresh_token, tier, status" },
]

const iso = (ms: number) => new Date(ms).toISOString().replace(/\.\d{3}Z$/, "Z")

export function serialize(accounts: Account[], format: ExportFormat): string {
  switch (format) {
    case "agy":
      return (
        JSON.stringify(
          {
            accounts: accounts.map((a) => ({
              email: a.email,
              refresh_token: a.refresh_token,
              extracted_at: iso(a.authorized_at),
            })),
            active: accounts[0]?.email ?? "",
          },
          null,
          2,
        ) + "\n"
      )
    case "full":
      return (
        JSON.stringify(
          {
            exported_at: new Date().toISOString(),
            accounts: accounts.map((a) => ({
              email: a.email,
              name: a.name,
              refresh_token: a.refresh_token,
              tier: a.tier,
              project_id: a.project_id,
              status: a.status,
              archived: a.archived,
              note: a.note,
              authorized_at: iso(a.authorized_at),
              quota: a.quota,
            })),
          },
          null,
          2,
        ) + "\n"
      )
    case "txt":
      return accounts.map((a) => a.refresh_token).join("\n") + "\n"
    case "csv": {
      const esc = (s: string) => (/[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s)
      const rows = accounts.map((a) =>
        [a.email, a.refresh_token, a.tier ?? "", a.status, a.archived ? "archived" : ""].map(esc).join(","),
      )
      return ["email,refresh_token,tier,status,archived", ...rows].join("\n") + "\n"
    }
  }
}

/** 从任意文本里抽出 refresh token：JSON 里的 refresh_token 字段、1// 开头的串、或逐行 */
export function extractRefreshTokens(text: string): string[] {
  const out = new Set<string>()
  const trimmed = text.trim()
  if (!trimmed) return []
  try {
    const walk = (v: unknown) => {
      if (Array.isArray(v)) v.forEach(walk)
      else if (v && typeof v === "object") {
        for (const [k, val] of Object.entries(v)) {
          if (/^refresh_?token$/i.test(k) && typeof val === "string" && val) out.add(val.trim())
          else walk(val)
        }
      }
    }
    walk(JSON.parse(trimmed))
    if (out.size) return [...out]
  } catch {
    /* not json */
  }
  for (const m of trimmed.matchAll(/1\/\/[0-9A-Za-z_\-]{20,}/g)) out.add(m[0])
  if (out.size) return [...out]
  for (const line of trimmed.split(/\r?\n/)) {
    const t = line.trim().split(/[\s,;]+/).find((x) => x.length > 30)
    if (t) out.add(t)
  }
  return [...out]
}
