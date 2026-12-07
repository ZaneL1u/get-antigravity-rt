import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import { ThemeProvider, useTheme } from "@/lib/theme"
import { writeText } from "@tauri-apps/plugin-clipboard-manager"
import { listen } from "@tauri-apps/api/event"
import { toast } from "sonner"
import {
  ArchiveIcon,
  ArchiveRestoreIcon,
  ArrowDownUpIcon,
  CircleAlertIcon,
  CircleCheckIcon,
  CopyIcon,
  DownloadIcon,
  FolderOpenIcon,
  ImportIcon,
  LayersIcon,
  MoonIcon,
  PlusIcon,
  RefreshCwIcon,
  SearchIcon,
  SunIcon,
  TerminalIcon,
  Trash2Icon,
  XIcon,
} from "lucide-react"
import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import { Input } from "@/components/ui/input"
import { Kbd } from "@/components/ui/kbd"
import { Switch } from "@/components/ui/switch"
import { Toaster } from "@/components/ui/sonner"
import { TooltipProvider } from "@/components/ui/tooltip"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog"
import { AccountRow, type RowActions } from "@/components/account-row"
import { AccountDetail } from "@/components/account-detail"
import { OAuthDialog, type OAuthRequest } from "@/components/oauth-dialog"
import { ImportDialog } from "@/components/import-dialog"
import { ExportDialog } from "@/components/export-dialog"
import { api, type Account, type CliStatus } from "@/lib/api"
import { serialize } from "@/lib/transfer"
import { summarizeGroups } from "@/lib/format"
import { cn } from "@/lib/utils"

type View = "active" | "healthy" | "problem" | "archived"
type SortKey = "recent" | "five" | "seven" | "email"

const AUTO_REFRESH_KEY = "gar.autoRefresh"
const SORT_KEY = "gar.sort"

const isProblem = (a: Account) => a.status === "invalid" || a.status === "forbidden" || a.status === "ineligible" || a.status === "error"

/** 账号所有分组中某个窗口的最小剩余比例 */
function minWindow(a: Account, k: "fiveH" | "sevenD") {
  const vals = summarizeGroups(a)
    .map((g) => g[k]?.remaining_fraction)
    .filter((x): x is number => typeof x === "number")
  return vals.length ? Math.min(...vals) : null
}

export default function App() {
  return (
    <ThemeProvider>
      <TooltipProvider delay={300}>
        <Main />
        <Toaster position="bottom-right" richColors={false} />
      </TooltipProvider>
    </ThemeProvider>
  )
}

function Main() {
  const [accounts, setAccounts] = useState<Account[]>([])
  const [loaded, setLoaded] = useState(false)
  const [view, setView] = useState<View>("active")
  const [query, setQuery] = useState("")
  const [sort, setSort] = useState<SortKey>(() => (localStorage.getItem(SORT_KEY) as SortKey) || "recent")
  const [selected, setSelected] = useState<Set<string>>(new Set())
  const [busy, setBusy] = useState<Set<string>>(new Set())
  const [oauthReq, setOauthReq] = useState<OAuthRequest | null>(null)
  const [importOpen, setImportOpen] = useState(false)
  const [exportList, setExportList] = useState<Account[] | null>(null)
  const [exportScope, setExportScope] = useState("")
  const [detailId, setDetailId] = useState<string | null>(null)
  const [confirmDelete, setConfirmDelete] = useState<Account[] | null>(null)
  const [dataPath, setDataPath] = useState("")
  const [autoRefresh, setAutoRefresh] = useState(() => localStorage.getItem(AUTO_REFRESH_KEY) !== "0")
  const searchRef = useRef<HTMLInputElement>(null)

  const upsertLocal = useCallback((acc: Account) => {
    setAccounts((list) => {
      const i = list.findIndex((x) => x.id === acc.id)
      if (i === -1) return [acc, ...list]
      const next = list.slice()
      next[i] = acc
      return next
    })
  }, [])

  const reload = useCallback(async () => {
    const list = await api.listAccounts()
    setAccounts(list)
    return list
  }, [])

  const refreshOne = useCallback(
    async (id: string, silent = true) => {
      setBusy((s) => new Set(s).add(id))
      try {
        const acc = await api.refreshAccount(id)
        upsertLocal(acc)
        if (!silent) {
          if (acc.status === "ok") toast.success(`${acc.email} 正常`)
          else toast.error(`${acc.email}`, { description: acc.last_error ?? acc.status })
        }
        return acc
      } catch (e) {
        if (!silent) toast.error(String(e))
      } finally {
        setBusy((s) => {
          const n = new Set(s)
          n.delete(id)
          return n
        })
      }
    },
    [upsertLocal],
  )

  const refreshMany = useCallback(
    async (ids: string[], label = "检测") => {
      if (!ids.length) return
      const t = toast.loading(`${label}中… 0/${ids.length}`)
      let done = 0
      let bad = 0
      const queue = [...ids]
      const worker = async () => {
        while (queue.length) {
          const id = queue.shift()!
          const acc = await refreshOne(id)
          done++
          if (!acc || acc.status !== "ok") bad++
          toast.loading(`${label}中… ${done}/${ids.length}`, { id: t })
        }
      }
      await Promise.all(Array.from({ length: Math.min(4, ids.length) }, worker))
      if (bad) toast.warning(`${label}完成：${ids.length - bad} 正常，${bad} 需处理`, { id: t })
      else toast.success(`${label}完成：${ids.length} 个账号全部正常`, { id: t })
    },
    [refreshOne],
  )

  const booted = useRef(false)
  useEffect(() => {
    if (booted.current) return
    booted.current = true
    ;(async () => {
      const list = await reload()
      setLoaded(true)
      setDataPath(await api.dataPath())
      if (localStorage.getItem(AUTO_REFRESH_KEY) !== "0") {
        const ids = list.filter((a) => !a.archived).map((a) => a.id)
        if (ids.length) refreshMany(ids, "启动检测")
      }
    })()
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  // 与 gar CLI 同步：accounts.json 变化时重新加载
  useEffect(() => {
    if (import.meta.env.VITE_DEMO === "1") return
    let un: (() => void) | undefined
    listen("store-changed", () => reload()).then((f) => (un = f))
    return () => un?.()
  }, [reload])

  const [cli, setCli] = useState<CliStatus | null>(null)
  useEffect(() => {
    api.cliStatus().then(setCli).catch(() => {})
  }, [])

  // keyboard shortcuts
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const mod = e.metaKey || e.ctrlKey
      if (mod && e.key.toLowerCase() === "n") {
        e.preventDefault()
        setOauthReq({ key: Date.now() })
      } else if (mod && e.key.toLowerCase() === "f") {
        e.preventDefault()
        searchRef.current?.focus()
      } else if (mod && e.key.toLowerCase() === "r") {
        e.preventDefault()
        refreshMany(accounts.filter((a) => !a.archived).map((a) => a.id), "全部检测")
      }
    }
    window.addEventListener("keydown", onKey)
    return () => window.removeEventListener("keydown", onKey)
  }, [accounts, refreshMany])

  const counts = useMemo(
    () => ({
      active: accounts.filter((a) => !a.archived).length,
      healthy: accounts.filter((a) => !a.archived && a.status === "ok").length,
      problem: accounts.filter((a) => !a.archived && isProblem(a)).length,
      archived: accounts.filter((a) => a.archived).length,
    }),
    [accounts],
  )

  const visible = useMemo(() => {
    const q = query.trim().toLowerCase()
    let list = accounts.filter((a) => {
      if (view === "archived" ? !a.archived : a.archived) return false
      if (view === "healthy" && a.status !== "ok") return false
      if (view === "problem" && !isProblem(a)) return false
      if (!q) return true
      return [a.email, a.name, a.note, a.tier].some((v) => v?.toLowerCase().includes(q))
    })
    const score = (v: number | null) => (v === null ? 2 : v)
    list = [...list].sort((x, y) => {
      switch (sort) {
        case "email":
          return x.email.localeCompare(y.email)
        case "five":
          return score(minWindow(y, "fiveH")) - score(minWindow(x, "fiveH"))
        case "seven":
          return score(minWindow(y, "sevenD")) - score(minWindow(x, "sevenD"))
        default:
          return y.created_at - x.created_at
      }
    })
    return list
  }, [accounts, view, query, sort])

  const lowFive = useMemo(
    () => accounts.filter((a) => !a.archived && (minWindow(a, "fiveH") ?? 1) <= 0.2).length,
    [accounts],
  )

  // keep selection within visible
  useEffect(() => {
    setSelected((s) => {
      const ids = new Set(visible.map((a) => a.id))
      const n = new Set([...s].filter((id) => ids.has(id)))
      return n.size === s.size ? s : n
    })
  }, [visible])

  const selectedAccounts = visible.filter((a) => selected.has(a.id))
  const allChecked = visible.length > 0 && selectedAccounts.length === visible.length

  const copy = async (text: string, label: string) => {
    await writeText(text)
    toast.success(`已复制 ${label}`)
  }

  const archive = async (list: Account[], archived: boolean) => {
    await api.setArchived(
      list.map((a) => a.id),
      archived,
    )
    await reload()
    toast.success(`${archived ? "已归档" : "已取消归档"} ${list.length} 个账号`)
  }

  const actions: RowActions = {
    onOpen: (a) => setDetailId(a.id),
    onRefresh: (a) => refreshOne(a.id, false),
    onReauth: (a) => setOauthReq({ key: Date.now(), loginHint: a.email }),
    onCopyRT: (a) => copy(a.refresh_token, `${a.email} 的 Refresh Token`),
    onCopyAT: async (a) => {
      try {
        await copy(await api.getAccessToken(a.id), "Access Token（约 1 小时有效）")
      } catch (e) {
        toast.error("获取 Access Token 失败", { description: String(e) })
      }
    },
    onCopyJSON: (a) => copy(serialize([a], "agy"), "JSON"),
    onArchive: (a, v) => archive([a], v),
    onDelete: (a) => setConfirmDelete([a]),
  }

  const openExport = (list: Account[], scope: string) => {
    setExportScope(scope)
    setExportList(list)
  }

  const detail = accounts.find((a) => a.id === detailId) ?? null

  const navItems: { key: View; label: string; icon: React.ElementType; count: number }[] = [
    { key: "active", label: "全部账号", icon: LayersIcon, count: counts.active },
    { key: "healthy", label: "正常", icon: CircleCheckIcon, count: counts.healthy },
    { key: "problem", label: "需处理", icon: CircleAlertIcon, count: counts.problem },
    { key: "archived", label: "已归档", icon: ArchiveIcon, count: counts.archived },
  ]

  return (
    <div className="flex h-full overflow-hidden bg-background">
      {/* Sidebar */}
      <aside className="flex w-60 shrink-0 flex-col border-r border-sidebar-border bg-sidebar">
        <div data-tauri-drag-region className="h-10 shrink-0" />
        <div data-tauri-drag-region className="flex items-center gap-2.5 px-5 pb-6">
          <Logo />
          <div data-tauri-drag-region className="leading-tight">
            <div className="text-sm font-semibold tracking-tight">Get Antigravity RT</div>
            <div className="text-[11px] text-muted-foreground">Refresh Token 管理器</div>
          </div>
        </div>

        <div className="px-3">
          <Button className="w-full justify-start bg-brand text-brand-foreground hover:bg-brand/90" onClick={() => setOauthReq({ key: Date.now() })}>
            <PlusIcon /> 授权新账号
            <Kbd className="ml-auto bg-white/15 text-brand-foreground">⌘N</Kbd>
          </Button>
        </div>

        <nav className="mt-5 flex flex-col gap-0.5 px-3">
          {navItems.map((n) => (
            <button
              key={n.key}
              onClick={() => setView(n.key)}
              className={cn(
                "flex items-center gap-2.5 rounded-md px-2.5 py-1.5 text-sm transition-colors",
                view === n.key
                  ? "bg-sidebar-accent font-medium text-sidebar-accent-foreground"
                  : "text-muted-foreground hover:bg-sidebar-accent/60 hover:text-foreground",
              )}
            >
              <n.icon className={cn("size-4", n.key === "problem" && n.count > 0 && "text-warn")} />
              {n.label}
              <span className="ml-auto font-mono text-xs tabular-nums text-muted-foreground">{n.count}</span>
            </button>
          ))}
        </nav>

        <div className="mt-auto space-y-3 border-t border-sidebar-border p-4 text-xs">
          <label className="flex items-center justify-between gap-2 text-muted-foreground">
            启动时自动检测
            <Switch
              checked={autoRefresh}
              onCheckedChange={(v) => {
                setAutoRefresh(v)
                localStorage.setItem(AUTO_REFRESH_KEY, v ? "1" : "0")
              }}
            />
          </label>
          <ThemeToggle />
          <CliCard status={cli} onCopy={copy} onInstall={async () => setCli(await api.installCli())} />
          <button
            className="flex w-full items-center gap-1.5 text-left text-muted-foreground hover:text-foreground"
            title={dataPath}
            onClick={() => copy(dataPath, "数据文件路径")}
          >
            <FolderOpenIcon className="size-3.5 shrink-0" />
            <span className="truncate">{dataPath || "…"}</span>
          </button>
        </div>
      </aside>

      {/* Main */}
      <main className="flex min-w-0 flex-1 flex-col">
        <header data-tauri-drag-region className="flex shrink-0 items-center gap-2 px-6 pt-8 pb-4">
          <div data-tauri-drag-region className="mr-auto">
            <h1 className="text-lg font-semibold tracking-tight">{navItems.find((n) => n.key === view)?.label}</h1>
            <p className="text-xs text-muted-foreground">
              {counts.active} 个在用 · {counts.healthy} 个正常 · {counts.problem} 个需处理 · {lowFive} 个 5h 余量 ≤ 20%
            </p>
          </div>
          <div className="relative">
            <SearchIcon className="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground" />
            <Input
              ref={searchRef}
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="搜索邮箱 / 备注 / 套餐"
              className="h-8 w-60 pl-8"
            />
          </div>
          <DropdownMenu>
            <DropdownMenuTrigger render={<Button variant="outline" size="sm" />}>
              <ArrowDownUpIcon /> 排序
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-40">
              <DropdownMenuGroup>
                <DropdownMenuLabel>排序方式</DropdownMenuLabel>
                <DropdownMenuRadioGroup
                  value={sort}
                  onValueChange={(v) => {
                    setSort(v as SortKey)
                    localStorage.setItem(SORT_KEY, v as string)
                  }}
                >
                  <DropdownMenuRadioItem value="recent">最近添加</DropdownMenuRadioItem>
                  <DropdownMenuRadioItem value="five">5h 余量最多</DropdownMenuRadioItem>
                  <DropdownMenuRadioItem value="seven">7d 余量最多</DropdownMenuRadioItem>
                  <DropdownMenuRadioItem value="email">邮箱</DropdownMenuRadioItem>
                </DropdownMenuRadioGroup>
              </DropdownMenuGroup>
            </DropdownMenuContent>
          </DropdownMenu>
          <Button variant="outline" size="sm" onClick={() => setImportOpen(true)}>
            <ImportIcon /> 导入
          </Button>
          <Button variant="outline" size="sm" onClick={() => openExport(visible, "当前列表")} disabled={!visible.length}>
            <DownloadIcon /> 导出
          </Button>
          <Button
            size="sm"
            variant="secondary"
            disabled={!visible.length || busy.size > 0}
            onClick={() => refreshMany(visible.map((a) => a.id), "全部检测")}
          >
            <RefreshCwIcon className={cn(busy.size > 0 && "animate-spin")} /> 全部检测
          </Button>
        </header>

        <div className="mx-6 mb-6 flex min-h-0 flex-1 flex-col overflow-hidden rounded-xl border border-border bg-card/40">
          {/* list header / batch bar */}
          <div className="flex h-11 shrink-0 items-center gap-4 border-b border-border px-4 text-xs text-muted-foreground">
            <Checkbox
              checked={allChecked}
              indeterminate={selectedAccounts.length > 0 && !allChecked}
              onCheckedChange={(c) => setSelected(c ? new Set(visible.map((a) => a.id)) : new Set())}
              aria-label="全选"
              disabled={!visible.length}
            />
            {selectedAccounts.length > 0 ? (
              <div className="flex flex-1 items-center gap-1">
                <span className="mr-2 font-medium text-foreground">已选 {selectedAccounts.length} 个</span>
                <Button size="xs" variant="ghost" onClick={() => copy(selectedAccounts.map((a) => a.refresh_token).join("\n"), `${selectedAccounts.length} 个 RT`)}>
                  <CopyIcon /> 复制 RT
                </Button>
                <Button size="xs" variant="ghost" onClick={() => openExport(selectedAccounts, "已选账号")}>
                  <DownloadIcon /> 导出
                </Button>
                <Button size="xs" variant="ghost" onClick={() => refreshMany(selectedAccounts.map((a) => a.id))}>
                  <RefreshCwIcon /> 检测
                </Button>
                {view === "archived" ? (
                  <Button size="xs" variant="ghost" onClick={() => archive(selectedAccounts, false)}>
                    <ArchiveRestoreIcon /> 取消归档
                  </Button>
                ) : (
                  <Button size="xs" variant="ghost" onClick={() => archive(selectedAccounts, true)}>
                    <ArchiveIcon /> 归档
                  </Button>
                )}
                <Button size="xs" variant="ghost" className="text-destructive" onClick={() => setConfirmDelete(selectedAccounts)}>
                  <Trash2Icon /> 删除
                </Button>
                <Button size="icon-xs" variant="ghost" className="ml-auto" onClick={() => setSelected(new Set())}>
                  <XIcon />
                </Button>
              </div>
            ) : (
              <div className="grid flex-1 grid-cols-[minmax(240px,1.5fr)_minmax(260px,1.6fr)_minmax(150px,0.75fr)_64px] gap-4">
                <span>账号</span>
                <span>用量窗口（剩余）</span>
                <span>Refresh Token</span>
                <span />
              </div>
            )}
          </div>

          <div className="min-h-0 flex-1 overflow-y-auto">
            {loaded && visible.length === 0 ? (
              <EmptyState
                view={view}
                hasQuery={!!query}
                onAuth={() => setOauthReq({ key: Date.now() })}
                onImport={() => setImportOpen(true)}
              />
            ) : (
              visible.map((a) => (
                <AccountRow
                  key={a.id}
                  account={a}
                  selected={selected.has(a.id)}
                  busy={busy.has(a.id)}
                  onToggle={(c) =>
                    setSelected((s) => {
                      const n = new Set(s)
                      if (c) n.add(a.id)
                      else n.delete(a.id)
                      return n
                    })
                  }
                  actions={actions}
                />
              ))
            )}
          </div>
        </div>
      </main>

      <OAuthDialog
        request={oauthReq}
        onClose={() => setOauthReq(null)}
        onSuccess={(acc) => {
          setOauthReq(null)
          upsertLocal(acc)
          toast.success("授权成功", { description: `${acc.email} 的 RT 已保存` })
          if (acc.archived) setView("archived")
          refreshOne(acc.id)
        }}
      />
      <ImportDialog
        open={importOpen}
        onOpenChange={setImportOpen}
        onDone={async (r) => {
          const list = await reload()
          if (r.failed.length) toast.warning(`导入：新增 ${r.added}，更新 ${r.updated}，失败 ${r.failed.length}`)
          else toast.success(`导入完成：新增 ${r.added}，更新 ${r.updated}`)
          refreshMany(
            list.filter((a) => !a.checked_at && !a.archived).map((a) => a.id),
            "检测新账号",
          )
        }}
      />
      <ExportDialog accounts={exportList} scopeLabel={exportScope} onOpenChange={(o) => !o && setExportList(null)} />
      <AccountDetail
        account={detail}
        busy={!!detail && busy.has(detail.id)}
        onOpenChange={(o) => !o && setDetailId(null)}
        onRefresh={(a) => refreshOne(a.id, false)}
        onReauth={(a) => setOauthReq({ key: Date.now(), loginHint: a.email })}
        onCopy={copy}
        onSaveNote={async (a, note) => {
          await api.updateNote(a.id, note)
          upsertLocal({ ...a, note })
          toast.success("备注已保存")
        }}
      />
      <AlertDialog open={!!confirmDelete} onOpenChange={(o) => !o && setConfirmDelete(null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>删除 {confirmDelete?.length} 个账号？</AlertDialogTitle>
            <AlertDialogDescription>
              只删除本地保存的 refresh token，不会撤销 Google 授权。不想看到又不想丢，可以用「归档」。
              {confirmDelete && confirmDelete.length <= 3 && (
                <span className="mt-2 block font-mono text-xs">{confirmDelete.map((a) => a.email).join("\n")}</span>
              )}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>取消</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              onClick={async () => {
                const ids = confirmDelete!.map((a) => a.id)
                await api.deleteAccounts(ids)
                setConfirmDelete(null)
                await reload()
                toast.success(`已删除 ${ids.length} 个账号`)
              }}
            >
              删除
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  )
}

function Logo() {
  return (
    <div className="relative grid size-8 place-items-center rounded-lg bg-gradient-to-br from-brand to-fuchsia-500 shadow-[0_4px_16px_-4px] shadow-brand/60">
      <svg viewBox="0 0 24 24" className="size-4.5 text-white" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round">
        <path d="M12 19V5" />
        <path d="m6 11 6-6 6 6" />
        <circle cx="12" cy="20" r="0.6" fill="currentColor" />
      </svg>
    </div>
  )
}

function CliCard({
  status,
  onCopy,
  onInstall,
}: {
  status: CliStatus | null
  onCopy: (t: string, label: string) => void
  onInstall: () => void
}) {
  if (!status) return null
  return (
    <div className="rounded-lg border border-sidebar-border bg-foreground/[0.03] p-2.5">
      <div className="flex items-center gap-1.5 text-foreground">
        <TerminalIcon className="size-3.5" />
        <span className="font-medium">命令行 gar</span>
        <span className={cn("ml-auto size-1.5 rounded-full", status.installed ? "bg-good" : "bg-muted-foreground/50")} />
      </div>
      <div className="mt-1 text-[11px] leading-relaxed text-muted-foreground" title={status.path ?? undefined}>
        {status.message}
      </div>
      {status.installed ? (
        <button
          onClick={() => onCopy("gar ls", "命令 gar ls")}
          className="mt-1.5 w-full rounded bg-foreground/[0.06] px-2 py-1 text-left font-mono text-[11px] text-foreground/80 hover:bg-foreground/10"
        >
          $ gar ls
        </button>
      ) : (
        <Button size="xs" variant="outline" className="mt-1.5 w-full" onClick={onInstall}>
          重试安装
        </Button>
      )}
    </div>
  )
}

function ThemeToggle() {
  const { theme, setTheme } = useTheme()
  const dark = theme !== "light"
  return (
    <label className="flex items-center justify-between gap-2 text-muted-foreground">
      <span className="flex items-center gap-1.5">
        {dark ? <MoonIcon className="size-3.5" /> : <SunIcon className="size-3.5" />}
        深色模式
      </span>
      <Switch checked={dark} onCheckedChange={(v) => setTheme(v ? "dark" : "light")} />
    </label>
  )
}

function EmptyState({
  view,
  hasQuery,
  onAuth,
  onImport,
}: {
  view: View
  hasQuery: boolean
  onAuth: () => void
  onImport: () => void
}) {
  if (hasQuery) return <div className="p-16 text-center text-sm text-muted-foreground">没有匹配的账号</div>
  if (view !== "active")
    return (
      <div className="p-16 text-center text-sm text-muted-foreground">
        {view === "archived" ? "没有归档的账号" : view === "problem" ? "没有需要处理的账号 🎉" : "暂无正常账号，先检测一下"}
      </div>
    )
  return (
    <div className="flex flex-col items-center px-6 py-20 text-center">
      <div className="relative mb-6">
        <div className="absolute inset-0 rounded-full bg-brand/30 blur-2xl" />
        <div className="relative grid size-16 place-items-center rounded-2xl bg-gradient-to-br from-brand to-fuchsia-500">
          <svg viewBox="0 0 24 24" className="size-8 text-white" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
            <path d="M12 19V5" />
            <path d="m6 11 6-6 6 6" />
          </svg>
        </div>
      </div>
      <h2 className="text-base font-semibold">还没有账号</h2>
      <p className="mt-1 max-w-sm text-sm text-muted-foreground">
        点一下用 Google 登录，就能拿到 Antigravity 的 refresh token，并自动检测 5 小时 / 7 天用量。
      </p>
      <div className="mt-6 flex gap-2">
        <Button className="bg-brand text-brand-foreground hover:bg-brand/90" onClick={onAuth}>
          <PlusIcon /> 授权新账号
        </Button>
        <Button variant="outline" onClick={onImport}>
          <ImportIcon /> 导入已有 RT
        </Button>
      </div>
    </div>
  )
}
