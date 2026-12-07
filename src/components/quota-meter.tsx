import { cn } from "@/lib/utils"
import { pct, quotaTone, untilReset } from "@/lib/format"
import type { QuotaBucket } from "@/lib/api"

const toneBar: Record<string, string> = {
  good: "bg-good",
  warn: "bg-warn",
  danger: "bg-danger",
  muted: "bg-muted-foreground/30",
}
const toneText: Record<string, string> = {
  good: "text-good",
  warn: "text-warn",
  danger: "text-danger",
  muted: "text-muted-foreground",
}

export function QuotaMeter({
  label,
  bucket,
  fraction,
  resetTime,
  compact,
  className,
}: {
  label: string
  bucket?: QuotaBucket
  fraction?: number | null
  resetTime?: string | null
  compact?: boolean
  className?: string
}) {
  const f = bucket ? bucket.remaining_fraction : fraction
  const reset = bucket ? bucket.reset_time : resetTime
  const p = pct(f)
  const tone = quotaTone(f)
  return (
    <div className={cn("min-w-0", className)} title={reset ? untilReset(reset) : undefined}>
      <div className="flex items-baseline justify-between gap-2">
        <span className={cn("truncate text-muted-foreground", compact ? "text-[11px]" : "text-xs")}>{label}</span>
        <span className={cn("font-mono tabular-nums", compact ? "text-[11px]" : "text-xs", toneText[tone])}>
          {p === null ? "—" : `${p}%`}
        </span>
      </div>
      <div className={cn("mt-1 w-full overflow-hidden rounded-full bg-foreground/[0.07]", compact ? "h-1" : "h-1.5")}>
        <div
          className={cn("h-full rounded-full transition-[width] duration-500", toneBar[tone])}
          style={{ width: `${p ?? 0}%` }}
        />
      </div>
      {!compact && reset && <div className="mt-1 text-[11px] text-muted-foreground">{untilReset(reset)}</div>}
    </div>
  )
}
