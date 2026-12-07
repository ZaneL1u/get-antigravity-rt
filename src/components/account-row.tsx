import {
  ArchiveIcon,
  ArchiveRestoreIcon,
  CopyIcon,
  KeyRoundIcon,
  MoreHorizontalIcon,
  RefreshCwIcon,
  ShieldCheckIcon,
  Trash2Icon,
  FileJsonIcon,
  PanelRightOpenIcon,
} from "lucide-react"
import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip"
import type { Account } from "@/lib/api"
import { maskToken, relativeTime, summarizeGroups } from "@/lib/format"
import { cn } from "@/lib/utils"
import { QuotaMeter } from "./quota-meter"
import { Avatar, StatusBadge, TierBadge } from "./status-badge"

export interface RowActions {
  onOpen: (a: Account) => void
  onRefresh: (a: Account) => void
  onReauth: (a: Account) => void
  onCopyRT: (a: Account) => void
  onCopyAT: (a: Account) => void
  onCopyJSON: (a: Account) => void
  onArchive: (a: Account, archived: boolean) => void
  onDelete: (a: Account) => void
}

export function AccountRow({
  account: a,
  selected,
  busy,
  onToggle,
  actions,
}: {
  account: Account
  selected: boolean
  busy: boolean
  onToggle: (checked: boolean) => void
  actions: RowActions
}) {
  const groups = summarizeGroups(a).slice(0, 2)

  return (
    <div
      onDoubleClick={() => actions.onOpen(a)}
      className={cn(
        "group/row grid grid-cols-[20px_minmax(240px,1.5fr)_minmax(260px,1.6fr)_minmax(150px,0.75fr)_auto] items-center gap-4 border-b border-border/60 px-4 py-3 transition-colors hover:bg-foreground/[0.025]",
        selected && "bg-brand/[0.06] hover:bg-brand/[0.08]",
        a.archived && "opacity-60",
      )}
    >
      <Checkbox checked={selected} onCheckedChange={(c) => onToggle(!!c)} aria-label="选择" />

      {/* identity */}
      <button className="flex min-w-0 items-center gap-3 text-left" onClick={() => actions.onOpen(a)}>
        <Avatar src={a.picture} email={a.email} />
        <div className="min-w-0">
          <div className="flex items-center gap-2">
            <span className="truncate text-sm font-medium">{a.email}</span>
            <TierBadge tier={a.tier} />
          </div>
          <div className="mt-1 flex items-center gap-2 text-xs text-muted-foreground">
            <StatusBadge status={a.status} className="h-4.5 px-1.5 text-[11px]" />
            <span className="truncate">{a.note || a.name || "—"}</span>
          </div>
        </div>
      </button>

      {/* quota */}
      <div className="min-w-0">
        {groups.length === 0 ? (
          <div className="text-xs text-muted-foreground">
            {a.status === "invalid"
              ? "需要重新授权"
              : a.status === "ineligible"
                ? "RT 有效，但账号无 Antigravity 资格"
                : a.checked_at
                  ? "暂无额度数据"
                  : "尚未检测额度"}
          </div>
        ) : (
          <div className="flex flex-col gap-2">
            {groups.map((g) => (
              <div key={g.name} className="grid grid-cols-[96px_1fr_1fr] items-center gap-3">
                <span className="truncate text-[11px] font-medium text-foreground/80" title={g.name}>
                  {g.name}
                </span>
                <QuotaMeter compact label="5h" bucket={g.fiveH ?? g.others[0]} />
                <QuotaMeter compact label="7d" bucket={g.sevenD} />
              </div>
            ))}
          </div>
        )}
      </div>

      {/* token */}
      <div className="min-w-0">
        <button
          onClick={() => actions.onCopyRT(a)}
          className="group/rt flex w-full items-center gap-2 rounded-md border border-border/70 bg-foreground/[0.03] px-2 py-1.5 text-left transition-colors hover:border-brand/50 hover:bg-brand/5"
          title="点击复制 refresh token"
        >
          <KeyRoundIcon className="size-3.5 shrink-0 text-muted-foreground" />
          <span className="truncate font-mono text-[11px] text-foreground/80">{maskToken(a.refresh_token)}</span>
          <CopyIcon className="ml-auto size-3.5 shrink-0 text-muted-foreground opacity-0 transition-opacity group-hover/rt:opacity-100" />
        </button>
        <div className="mt-1 px-0.5 text-[11px] text-muted-foreground">
          检测于 {relativeTime(a.checked_at)}
        </div>
      </div>

      {/* actions */}
      <div className="flex items-center gap-0.5">
        <Tooltip>
          <TooltipTrigger
            render={
              <Button variant="ghost" size="icon-sm" onClick={() => actions.onRefresh(a)} disabled={busy} />
            }
          >
            <RefreshCwIcon className={cn(busy && "animate-spin")} />
          </TooltipTrigger>
          <TooltipContent>检测 RT 与额度</TooltipContent>
        </Tooltip>
        <DropdownMenu>
          <DropdownMenuTrigger render={<Button variant="ghost" size="icon-sm" />}>
            <MoreHorizontalIcon />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end" className="w-48">
            <DropdownMenuItem onClick={() => actions.onOpen(a)}>
              <PanelRightOpenIcon /> 查看详情
            </DropdownMenuItem>
            <DropdownMenuItem onClick={() => actions.onReauth(a)}>
              <ShieldCheckIcon /> 重新授权
            </DropdownMenuItem>
            <DropdownMenuSeparator />
            <DropdownMenuItem onClick={() => actions.onCopyRT(a)}>
              <CopyIcon /> 复制 Refresh Token
            </DropdownMenuItem>
            <DropdownMenuItem onClick={() => actions.onCopyAT(a)}>
              <KeyRoundIcon /> 复制 Access Token
            </DropdownMenuItem>
            <DropdownMenuItem onClick={() => actions.onCopyJSON(a)}>
              <FileJsonIcon /> 复制为 JSON
            </DropdownMenuItem>
            <DropdownMenuSeparator />
            {a.archived ? (
              <DropdownMenuItem onClick={() => actions.onArchive(a, false)}>
                <ArchiveRestoreIcon /> 取消归档
              </DropdownMenuItem>
            ) : (
              <DropdownMenuItem onClick={() => actions.onArchive(a, true)}>
                <ArchiveIcon /> 归档
              </DropdownMenuItem>
            )}
            <DropdownMenuItem variant="destructive" onClick={() => actions.onDelete(a)}>
              <Trash2Icon /> 删除
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </div>
    </div>
  )
}
