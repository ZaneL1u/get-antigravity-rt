import { useState } from "react"
import { CopyIcon, DownloadIcon } from "lucide-react"
import { save } from "@tauri-apps/plugin-dialog"
import { writeText } from "@tauri-apps/plugin-clipboard-manager"
import { toast } from "sonner"
import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { api, type Account } from "@/lib/api"
import { exportFormats, serialize, type ExportFormat } from "@/lib/transfer"
import { cn } from "@/lib/utils"

export function ExportDialog({
  accounts,
  onOpenChange,
  scopeLabel,
}: {
  accounts: Account[] | null
  onOpenChange: (o: boolean) => void
  scopeLabel: string
}) {
  const [format, setFormat] = useState<ExportFormat>("agy")
  const list = accounts ?? []
  const fmt = exportFormats.find((f) => f.value === format)!

  const toFile = async () => {
    const date = new Date().toISOString().slice(0, 10)
    const name = format === "agy" ? "antigravity_tokens.json" : `antigravity-rt-${date}.${fmt.ext}`
    const path = await save({ defaultPath: name, filters: [{ name: fmt.label, extensions: [fmt.ext] }] })
    if (!path) return
    try {
      await api.writeTextFile(path, serialize(list, format))
      toast.success(`已导出 ${list.length} 个账号`, { description: path })
      onOpenChange(false)
    } catch (e) {
      toast.error(String(e))
    }
  }

  const toClipboard = async () => {
    await writeText(serialize(list, format))
    toast.success(`已复制 ${list.length} 个账号（${fmt.label}）`)
    onOpenChange(false)
  }

  return (
    <Dialog open={!!accounts} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>导出账号</DialogTitle>
          <DialogDescription>
            {scopeLabel} · 共 {list.length} 个。导出文件包含明文 refresh token，请妥善保管。
          </DialogDescription>
        </DialogHeader>
        <div className="grid gap-2">
          {exportFormats.map((f) => (
            <button
              key={f.value}
              onClick={() => setFormat(f.value)}
              className={cn(
                "flex items-start gap-3 rounded-lg border px-3 py-2.5 text-left transition-colors",
                format === f.value ? "border-brand/60 bg-brand/[0.07]" : "border-border hover:bg-foreground/[0.03]",
              )}
            >
              <span
                className={cn(
                  "mt-1 size-3.5 shrink-0 rounded-full border-2",
                  format === f.value ? "border-brand bg-brand/30" : "border-muted-foreground/40",
                )}
              />
              <span>
                <span className="block text-sm font-medium">{f.label}</span>
                <span className="block text-xs text-muted-foreground">{f.desc}</span>
              </span>
            </button>
          ))}
        </div>
        <DialogFooter>
          <Button variant="outline" onClick={toClipboard} disabled={!list.length}>
            <CopyIcon /> 复制到剪贴板
          </Button>
          <Button onClick={toFile} disabled={!list.length}>
            <DownloadIcon /> 保存为文件
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
