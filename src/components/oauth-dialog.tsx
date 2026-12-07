import { useEffect, useRef, useState } from "react"
import { CheckIcon, CopyIcon, ExternalLinkIcon, Loader2Icon } from "lucide-react"
import { openUrl } from "@tauri-apps/plugin-opener"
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

export interface OAuthRequest {
  key: number
  loginHint?: string
}

export function OAuthDialog({
  request,
  onClose,
  onSuccess,
}: {
  request: OAuthRequest | null
  onClose: () => void
  onSuccess: (a: Account) => void
}) {
  const [url, setUrl] = useState<string>("")
  const [copied, setCopied] = useState(false)
  const active = useRef<number | null>(null)

  useEffect(() => {
    if (!request) return
    const key = request.key
    active.current = key
    setUrl("")
    ;(async () => {
      try {
        const u = await api.oauthStart(request.loginHint)
        if (active.current !== key) return
        setUrl(u)
        openUrl(u).catch(() => {})
        const acc = await api.oauthWait()
        if (active.current !== key) return
        onSuccess(acc)
      } catch (e) {
        if (active.current !== key) return
        const msg = String(e)
        if (!msg.includes("已取消")) toast.error("授权失败", { description: msg })
        onClose()
      }
    })()
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [request?.key])

  const cancel = () => {
    active.current = null
    api.oauthCancel()
    onClose()
  }

  const copy = async () => {
    await writeText(url)
    setCopied(true)
    setTimeout(() => setCopied(false), 1500)
  }

  return (
    <Dialog open={!!request} onOpenChange={(o) => !o && cancel()}>
      <DialogContent className="sm:max-w-md" showCloseButton={false}>
        <DialogHeader>
          <DialogTitle>{request?.loginHint ? "重新授权" : "授权新账号"}</DialogTitle>
          <DialogDescription>
            {request?.loginHint ? (
              <>
                已在浏览器打开 Google 登录页，请用 <span className="font-medium text-foreground">{request.loginHint}</span>{" "}
                完成授权。
              </>
            ) : (
              "已在默认浏览器打开 Google 登录页，选择账号并同意全部权限后会自动回到这里。"
            )}
          </DialogDescription>
        </DialogHeader>

        <div className="flex items-center gap-3 rounded-lg border border-border bg-foreground/[0.03] p-4">
          <div className="relative grid size-10 place-items-center">
            <span className="absolute inset-0 animate-ping rounded-full bg-brand/20" />
            <Loader2Icon className="size-5 animate-spin text-brand" />
          </div>
          <div className="text-sm">
            <div className="font-medium">等待浏览器回调…</div>
            <div className="text-xs text-muted-foreground">本地回调服务已就绪，10 分钟内有效</div>
          </div>
        </div>

        <div className="rounded-lg border border-dashed border-border p-3 text-xs text-muted-foreground">
          想用别的浏览器或 Chrome 用户档案登录？复制授权链接到那边打开即可，回调同样有效。
          <div className="mt-2 flex gap-2">
            <Button size="sm" variant="outline" disabled={!url} onClick={copy}>
              {copied ? <CheckIcon /> : <CopyIcon />}
              {copied ? "已复制" : "复制授权链接"}
            </Button>
            <Button size="sm" variant="ghost" disabled={!url} onClick={() => openUrl(url)}>
              <ExternalLinkIcon />
              重新打开
            </Button>
          </div>
        </div>

        <DialogFooter>
          <Button variant="outline" onClick={cancel}>
            取消
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
