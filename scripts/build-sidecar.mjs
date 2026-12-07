// Build the `gar` CLI and place it where Tauri expects the sidecar:
// src-tauri/binaries/gar-<target-triple>[.exe]
import { execSync } from "node:child_process"
import { copyFileSync, mkdirSync, chmodSync } from "node:fs"
import { dirname, join } from "node:path"
import { fileURLToPath } from "node:url"

const root = join(dirname(fileURLToPath(import.meta.url)), "..")
const release = process.argv.includes("--release")
const triple =
  process.env.TAURI_ENV_TARGET_TRIPLE ||
  execSync("rustc -vV").toString().match(/host: (\S+)/)[1]
const ext = triple.includes("windows") ? ".exe" : ""

execSync(`cargo build -p gar-cli --target ${triple}${release ? " --release" : ""}`, {
  cwd: root,
  stdio: "inherit",
})

const src = join(root, "target", triple, release ? "release" : "debug", `gar${ext}`)
const outDir = join(root, "src-tauri", "binaries")
mkdirSync(outDir, { recursive: true })
const dst = join(outDir, `gar-${triple}${ext}`)
copyFileSync(src, dst)
if (!ext) chmodSync(dst, 0o755)
console.log(`sidecar: ${dst}`)
