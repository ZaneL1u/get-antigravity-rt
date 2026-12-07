import type { Account, QuotaBucket } from "./api"

export type WindowKind = "5h" | "7d" | "other"

export function windowKind(b: Pick<QuotaBucket, "window" | "bucket_id">): WindowKind {
  const s = `${b.window} ${b.bucket_id}`.toLowerCase()
  if (/week|7d|604800|weekly/.test(s)) return "7d"
  if (/5h|hour|18000/.test(s)) return "5h"
  return "other"
}

export function windowLabel(b: QuotaBucket): string {
  const k = windowKind(b)
  if (k === "5h") return "5 小时"
  if (k === "7d") return "7 天"
  return b.display_name || b.window || b.bucket_id || "窗口"
}

/** 每个分组里 5h / 7d 两个桶 */
export function summarizeGroups(acc: Account) {
  const groups = acc.quota?.groups ?? []
  return groups
    .filter((g) => g.buckets.length > 0)
    .map((g) => {
      const pick = (k: WindowKind) =>
        g.buckets
          .filter((b) => windowKind(b) === k)
          .sort((a, b) => a.remaining_fraction - b.remaining_fraction)[0]
      return {
        name: prettifyGroup(g.display_name),
        fiveH: pick("5h"),
        sevenD: pick("7d"),
        others: g.buckets.filter((b) => windowKind(b) === "other"),
      }
    })
}

export function prettifyGroup(name: string) {
  if (!name) return "默认"
  return name.replace(/\s*quota\s*$/i, "")
}

export function relativeTime(ms?: number | null): string {
  if (!ms) return "从未"
  const diff = Date.now() - ms
  const abs = Math.abs(diff)
  const m = Math.round(abs / 60000)
  if (m < 1) return "刚刚"
  if (m < 60) return `${m} 分钟前`
  const h = Math.round(m / 60)
  if (h < 24) return `${h} 小时前`
  const d = Math.round(h / 24)
  if (d < 30) return `${d} 天前`
  return new Date(ms).toLocaleDateString("zh-CN")
}

export function untilReset(iso?: string | null): string {
  if (!iso) return ""
  const t = Date.parse(iso)
  if (Number.isNaN(t)) return ""
  let s = Math.max(0, Math.round((t - Date.now()) / 1000))
  if (s === 0) return "即将重置"
  const d = Math.floor(s / 86400)
  s -= d * 86400
  const h = Math.floor(s / 3600)
  s -= h * 3600
  const m = Math.floor(s / 60)
  if (d > 0) return `${d} 天 ${h} 小时后重置`
  if (h > 0) return `${h} 小时 ${m} 分后重置`
  return `${Math.max(m, 1)} 分钟后重置`
}

export function formatDateTime(ms?: number | null) {
  if (!ms) return "—"
  return new Date(ms).toLocaleString("zh-CN", { hour12: false })
}

export function maskToken(t: string) {
  if (t.length <= 16) return t
  return `${t.slice(0, 10)}••••••${t.slice(-6)}`
}

export function pct(f?: number | null) {
  if (f === undefined || f === null) return null
  return Math.round(f * 100)
}

export function quotaTone(f?: number | null) {
  if (f === undefined || f === null) return "muted"
  if (f <= 0.1) return "danger"
  if (f <= 0.35) return "warn"
  return "good"
}
