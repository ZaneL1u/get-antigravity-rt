import { useMemo, useState } from "react"
import { FileUpIcon, Loader2Icon } from "lucide-react"
import { open } from "@tauri-apps/plugin-dialog"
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
import { Textarea } from "@/components/ui/textarea"
import { api, type ImportResult } from "@/lib/api"
import { extractRefreshTokens } from "@/lib/transfer"

export function ImportDialog({
  open: isOpen,
  onOpenChange,
  onDone,
}: {
  open: boolean
  onOpenChange: (o: boolean) => void
  onDone: (r: ImportResult) => void
}) {
  const [text, setText] = useState("")
  const [loading, setLoading] = useState(false)
  const tokens = useMemo(() => extractRefreshTokens(text), [text])

  const pickFile = async () => {
    const path = await open({
      multiple: false,
      filters: [{ name: "Tokens", extensions: ["json", "txt", "csv"] }],
    })
    if (typeof path === "string") {
      try {
        setText(await api.readTextFile(path))
      } catch (e) {
        toast.error(String(e))
      }
    }
  }

  const submit = async () => {
    setLoading(true)
    try {
      const r = await api.importRefreshTokens(tokens)
      onDone(r)
      if (r.failed.length === 0) {
        setText("")
        onOpenChange(false)
      } else {
        setText(r.failed.map((f) => `# ${f.token}  ${f.error}`).join("\n"))
      }
    } catch (e) {
      toast.error("导入失败", { description: String(e) })
    } finally {
      setLoading(false)
    }
  }

  return (
    <Dialog open={isOpen} onOpenChange={(o) => !loading && onOpenChange(o)}>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>导入 Refresh Token</DialogTitle>
          <DialogDescription>
            粘贴 RT（每行一个），或直接粘贴 / 选择 antigravity_tokens.json、导出的 JSON、CSV。每个 RT 都会先向 Google 换一次
            access token 验证，再按邮箱合并。
          </DialogDescription>
        </DialogHeader>
        <Textarea
          value={text}
          onChange={(e) => setText(e.target.value)}
          placeholder={"1//0eXXXXXXXXXXXXXXXXXXXXXXXXXXXX\n1//0gYYYYYYYYYYYYYYYYYYYYYYYYYYYY"}
          className="h-48 resize-none font-mono text-xs"
          spellCheck={false}
        />
        <div className="flex items-center justify-between text-xs text-muted-foreground">
          <span>识别到 {tokens.length} 个 token</span>
          <Button size="sm" variant="ghost" onClick={pickFile}>
            <FileUpIcon /> 从文件读取
          </Button>
        </div>
        <DialogFooter>
          <Button variant="outline" onClick={() => onOpenChange(false)} disabled={loading}>
            取消
          </Button>
          <Button onClick={submit} disabled={loading || tokens.length === 0}>
            {loading && <Loader2Icon className="animate-spin" />}
            验证并导入
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
