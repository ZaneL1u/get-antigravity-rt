import { invoke as tauriInvoke } from "@tauri-apps/api/core"
import { demoInvoke } from "./demo"

const invoke: typeof tauriInvoke = (cmd, args) =>
  import.meta.env.VITE_DEMO === "1" ? demoInvoke(cmd, args as Record<string, unknown>) : tauriInvoke(cmd, args)

export type AccountStatus = "unknown" | "ok" | "invalid" | "forbidden" | "ineligible" | "error"

export interface QuotaBucket {
  bucket_id: string
  window: string
  display_name?: string | null
  remaining_fraction: number
  reset_time?: string | null
}

export interface QuotaGroup {
  display_name: string
  description?: string | null
  buckets: QuotaBucket[]
}

export interface ModelQuota {
  id: string
  display_name: string
  remaining_fraction?: number | null
  reset_time?: string | null
}

export interface QuotaSnapshot {
  fetched_at: number
  groups: QuotaGroup[]
  models: ModelQuota[]
}

export interface Account {
  id: string
  email: string
  name?: string | null
  picture?: string | null
  refresh_token: string
  project_id?: string | null
  tier?: string | null
  raw_tier?: string | null
  archived: boolean
  note: string
  status: AccountStatus
  last_error?: string | null
  quota?: QuotaSnapshot | null
  created_at: number
  updated_at: number
  authorized_at: number
  checked_at?: number | null
}

export interface ImportResult {
  added: number
  updated: number
  failed: { token: string; error: string }[]
}

export interface CliStatus {
  installed: boolean
  path?: string | null
  message: string
}

export const api = {
  listAccounts: () => invoke<Account[]>("list_accounts"),
  dataPath: () => invoke<string>("data_path"),
  oauthStart: (loginHint?: string) => invoke<string>("oauth_start", { loginHint }),
  oauthWait: () => invoke<Account>("oauth_wait"),
  oauthCancel: () => invoke<void>("oauth_cancel"),
  setArchived: (ids: string[], archived: boolean) => invoke<void>("set_archived", { ids, archived }),
  deleteAccounts: (ids: string[]) => invoke<void>("delete_accounts", { ids }),
  updateNote: (id: string, note: string) => invoke<void>("update_note", { id, note }),
  importRefreshTokens: (tokens: string[]) => invoke<ImportResult>("import_refresh_tokens", { tokens }),
  refreshAccount: (id: string) => invoke<Account>("refresh_account", { id }),
  getAccessToken: (id: string) => invoke<string>("get_access_token", { id }),
  writeTextFile: (path: string, contents: string) => invoke<void>("write_text_file", { path, contents }),
  readTextFile: (path: string) => invoke<string>("read_text_file", { path }),
  cliStatus: () => invoke<CliStatus>("cli_status"),
  installCli: () => invoke<CliStatus>("install_cli"),
}
