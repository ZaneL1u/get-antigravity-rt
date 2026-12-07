import { useEffect, useState } from "react"
import { openUrl } from "@tauri-apps/plugin-opener"
import { AlertTriangleIcon, CopyIcon, ExternalLinkIcon, EyeIcon, EyeOffIcon, RefreshCwIcon, ShieldCheckIcon } from "lucide-react"
import { Button } from "@/components/ui/button"
import { Dialog, DialogContent, DialogHeader, DialogTitle } from "@/components/ui/dialog"
import { Textarea } from "@/components/ui/textarea"
import type { Account } from "@/lib/api"
import { formatDateTime, maskToken, prettifyGroup, relativeTime, windowKind, windowLabel } from "@/lib/format"
import { cn } from "@/lib/utils"
import { QuotaMeter } from "./quota-meter"
import { Avatar, StatusBadge, TierBadge } from "./status-badge"

export function AccountDetail({
  account: a,
  busy,
  onOpenChange,
  onRefresh,
  onReauth,
  onCopy,
  onSaveNote,
}: {
  account: Account | null
  busy: boolean
  onOpenChange: (o: boolean) => void
  onRefresh: (a: Account) => void
  onReauth: (a: Account) => void
  onCopy: (text: string, label: string) => void
  onSaveNote: (a: Account, note: string) => void
}) {
  const [reveal, setReveal] = useState(false)
  const [note, setNote] = useState("")
  useEffect(() => {
    setNote(a?.note ?? "")
    setReveal(false)
  }, [a?.id])

  if (!a) return <Dialog open={false} />

  const verifyUrl = a.last_error?.match(/https:\/\/\S+/)?.[0]
  const order = { "5h": 0, "7d": 1, other: 2 }
  const groups = (a.quota?.groups ?? []).filter((g) => g.buckets.length)
  const models = a.quota?.models ?? []

  return (
    <Dialog open={!!a} onOpenChange={onOpenChange}>
      <DialogContent className="flex max-h-[86vh] flex-col gap-0 p-0 sm:max-w-2xl">
        <DialogHeader className="border-b border-border p-5 pb-4">
          <div className="flex items-center gap-3 pr-8">
            <Avatar src={a.picture} email={a.email} className="size-11" />
            <div className="min-w-0 flex-1">
              <DialogTitle className="flex items-center gap-2">
                <span className="truncate">{a.email}</span>
                <TierBadge tier={a.tier} />
              </DialogTitle>
              <div className="mt-1 flex items-center gap-2 text-xs text-muted-foreground">
                <StatusBadge status={a.status} />
                {a.name && <span>{a.name}</span>}
                {a.archived && <span className="rounded bg-muted px-1.5 py-0.5">已归档</span>}
              </div>
            </div>
            <Button size="sm" variant="outline" onClick={() => onReauth(a)}>
              <ShieldCheckIcon /> 重新授权
            </Button>
            <Button size="sm" onClick={() => onRefresh(a)} disabled={busy}>
              <RefreshCwIcon className={cn(busy && "animate-spin")} /> 检测
            </Button>
          </div>
        </DialogHeader>

        <div className="min-h-0 flex-1 overflow-y-auto">
          <div className="space-y-6 p-5">
            {a.last_error && (
              <div className="flex gap-2 rounded-lg border border-danger/30 bg-danger/[0.07] p-3 text-xs text-danger">
                <AlertTriangleIcon className="mt-0.5 size-4 shrink-0" />
                <div className="min-w-0 flex-1">
                  <span className="break-all selectable">{a.last_error.replace(/\s*验证链接：\S+/, "")}</span>
                  {verifyUrl && (
                    <Button size="xs" variant="outline" className="mt-2 flex" onClick={() => openUrl(verifyUrl)}>
                      <ExternalLinkIcon /> 去 Google 验证账号
                    </Button>
                  )}
                </div>
              </div>
            )}

            <section>
              <SectionTitle>Refresh Token</SectionTitle>
              <div className="flex items-start gap-2 rounded-lg border border-border bg-foreground/[0.03] p-3">
                <code className="min-w-0 flex-1 break-all font-mono text-xs leading-relaxed selectable">
                  {reveal ? a.refresh_token : maskToken(a.refresh_token)}
                </code>
                <Button size="icon-sm" variant="ghost" onClick={() => setReveal((r) => !r)}>
                  {reveal ? <EyeOffIcon /> : <EyeIcon />}
                </Button>
                <Button size="icon-sm" variant="ghost" onClick={() => onCopy(a.refresh_token, "Refresh Token")}>
                  <CopyIcon />
                </Button>
              </div>
            </section>

            <section>
              <SectionTitle hint={a.quota ? `更新于 ${relativeTime(a.quota.fetched_at)}` : undefined}>
                用量窗口
              </SectionTitle>
              {groups.length === 0 ? (
                <Empty>暂无分组额度数据，点击右上角「检测」获取</Empty>
              ) : (
                <div className="grid gap-3 sm:grid-cols-2">
                  {groups.map((g) => (
                    <div key={g.display_name} className="rounded-lg border border-border p-3">
                      <div className="mb-3 text-sm font-medium">{prettifyGroup(g.display_name)}</div>
                      {g.description && <div className="-mt-2 mb-3 text-xs text-muted-foreground">{g.description}</div>}
                      <div className="space-y-3">
                        {[...g.buckets]
                          .sort((x, y) => order[windowKind(x)] - order[windowKind(y)])
                          .map((b, i) => (
                            <QuotaMeter key={`${b.bucket_id}-${i}`} label={windowLabel(b)} bucket={b} />
                          ))}
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </section>

            <section>
              <SectionTitle hint={models.length ? `${models.length} 个模型` : undefined}>模型额度</SectionTitle>
              {models.length === 0 ? (
                <Empty>暂无模型数据</Empty>
              ) : (
                <div className="grid gap-x-6 gap-y-3 rounded-lg border border-border p-3 sm:grid-cols-2">
                  {models.map((m) => (
                    <QuotaMeter
                      key={m.id}
                      label={m.display_name}
                      fraction={m.remaining_fraction}
                      resetTime={m.remaining_fraction !== undefined && m.remaining_fraction !== null && m.remaining_fraction < 1 ? m.reset_time : null}
                    />
                  ))}
                </div>
              )}
            </section>

            <section>
              <SectionTitle>信息</SectionTitle>
              <dl className="grid grid-cols-[110px_1fr] gap-x-4 gap-y-2 rounded-lg border border-border p-3 text-xs">
                <Info k="套餐">{a.raw_tier ?? a.tier ?? "—"}</Info>
                <Info k="Project">{a.project_id ?? "—"}</Info>
                <Info k="最近授权">{formatDateTime(a.authorized_at)}</Info>
                <Info k="最近检测">{formatDateTime(a.checked_at)}</Info>
                <Info k="添加时间">{formatDateTime(a.created_at)}</Info>
              </dl>
            </section>

            <section>
              <SectionTitle>备注</SectionTitle>
              <Textarea
                value={note}
                onChange={(e) => setNote(e.target.value)}
                placeholder="比如：主力号 / 谁的号 / 用途"
                className="min-h-16 resize-none text-sm"
              />
              <div className="mt-2 flex justify-end">
                <Button size="sm" variant="secondary" disabled={note === a.note} onClick={() => onSaveNote(a, note)}>
                  保存备注
                </Button>
              </div>
            </section>
          </div>
        </div>
      </DialogContent>
    </Dialog>
  )
}

function SectionTitle({ children, hint }: { children: React.ReactNode; hint?: string }) {
  return (
    <div className="mb-2 flex items-baseline justify-between">
      <h3 className="text-xs font-medium tracking-wide text-muted-foreground uppercase">{children}</h3>
      {hint && <span className="text-[11px] text-muted-foreground">{hint}</span>}
    </div>
  )
}

function Empty({ children }: { children: React.ReactNode }) {
  return (
    <div className="rounded-lg border border-dashed border-border p-4 text-center text-xs text-muted-foreground">
      {children}
    </div>
  )
}

function Info({ k, children }: { k: string; children: React.ReactNode }) {
  return (
    <>
      <dt className="text-muted-foreground">{k}</dt>
      <dd className="break-all font-mono selectable">{children}</dd>
    </>
  )
}
