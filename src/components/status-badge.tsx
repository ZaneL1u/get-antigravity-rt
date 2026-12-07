import { Badge } from "@/components/ui/badge"
import type { AccountStatus } from "@/lib/api"
import { cn } from "@/lib/utils"

const map: Record<AccountStatus, { label: string; cls: string; dot: string }> = {
  ok: { label: "正常", cls: "text-good bg-good/10", dot: "bg-good" },
  invalid: { label: "RT 失效", cls: "text-danger bg-danger/10", dot: "bg-danger" },
  forbidden: { label: "受限", cls: "text-warn bg-warn/10", dot: "bg-warn" },
  ineligible: { label: "无资格", cls: "text-warn bg-warn/10", dot: "bg-warn" },
  error: { label: "检测失败", cls: "text-muted-foreground bg-muted", dot: "bg-muted-foreground" },
  unknown: { label: "未检测", cls: "text-muted-foreground bg-muted", dot: "bg-muted-foreground/50" },
}

export function StatusBadge({ status, className }: { status: AccountStatus; className?: string }) {
  const s = map[status] ?? map.unknown
  return (
    <Badge variant="secondary" className={cn("gap-1.5 border-0 font-normal", s.cls, className)}>
      <span className={cn("size-1.5 rounded-full", s.dot)} />
      {s.label}
    </Badge>
  )
}

const tierCls: Record<string, string> = {
  ULTRA: "bg-gradient-to-r from-amber-400/20 to-fuchsia-400/20 text-amber-300 dark:text-amber-200",
  PRO: "bg-brand/15 text-brand",
  PLUS: "bg-sky-500/15 text-sky-500 dark:text-sky-300",
  FREE: "bg-muted text-muted-foreground",
}

export function TierBadge({ tier }: { tier?: string | null }) {
  if (!tier) return null
  return (
    <Badge variant="secondary" className={cn("border-0 font-mono text-[10px] tracking-wider", tierCls[tier] ?? tierCls.FREE)}>
      {tier}
    </Badge>
  )
}

export function Avatar({ src, email, className }: { src?: string | null; email: string; className?: string }) {
  const initial = (email[0] ?? "?").toUpperCase()
  return (
    <div
      className={cn(
        "relative grid size-9 shrink-0 place-items-center overflow-hidden rounded-full bg-gradient-to-br from-brand/40 to-brand/10 text-sm font-medium text-foreground ring-1 ring-border",
        className,
      )}
    >
      <span>{initial}</span>
      {src && (
        <img
          src={src}
          alt=""
          referrerPolicy="no-referrer"
          className="absolute inset-0 size-full object-cover"
          onError={(e) => (e.currentTarget.style.display = "none")}
        />
      )}
    </div>
  )
}
