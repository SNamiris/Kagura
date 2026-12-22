import { strict as assert } from 'node:assert'
import { execFileSync, spawnSync } from 'node:child_process'
import { existsSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { test } from 'node:test'
import { pathToFileURL } from 'node:url'
import { scenarios } from './scenarios.js'

const local = join(realpathSync.native(resolve(import.meta.dirname, '../..')), '.local')
const dist = join(local, 'dist')
const read = path => readFileSync(path, 'utf8')

function browserPath() {
  if (process.env.BROWSER_BIN) return process.env.BROWSER_BIN
  const roots = [process.env.ProgramFiles, process.env['ProgramFiles(x86)'], process.env.LOCALAPPDATA]
  const apps = ['Google/Chrome/Application/chrome.exe', 'Microsoft/Edge/Application/msedge.exe']
  const path = roots.filter(Boolean).flatMap(root => apps.map(app => join(root, app))).find(existsSync)
  assert(path, 'Set BROWSER_BIN to the Chrome or Edge executable')
  return path
}

function page() {
  const index = join(dist, 'index.html')
  assert(existsSync(index), 'Run npm run build before test:ui')
  const html = read(index)
  const asset = pattern => {
    const file = html.match(pattern)?.[1]
    assert(file, `Missing build asset ${pattern}`)
    return read(join(dist, 'assets', file))
  }
  const css = asset(/href="\/assets\/([\w-]+\.css)"/)
  const js = asset(/src="\/assets\/([\w-]+\.js)"/).replace(/<\/script/gi, '<\\/script')
  // Inline the build and both standalone test modules. No dev server or Tauri process is involved.
  return `<!doctype html><html lang="zh-CN"><meta charset="utf-8">
    <meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'">
    <style>${css}</style><body><div id="root"></div>
    <script type="module">
      ${read(join(import.meta.dirname, 'desktop.js'))}
      ${read(join(import.meta.dirname, 'scenarios.js'))}
      const result = document.documentElement.dataset
      const fail = error => { result.outcome = encodeURIComponent(String(error)) }
      addEventListener('error', event => fail(event.message))
      addEventListener('unhandledrejection', event => fail(event.reason))
      const desktop = mockDesktop()
      const scenario = scenarios[decodeURIComponent(location.hash.slice(1))]
      scenario(desktop).then(() => { result.outcome ??= 'ok' }, fail)
    </script>
    <script type="module">${js}</script>`
}

function run(browser, dir, url) {
  const child = spawnSync(browser, [
    '--headless', '--dump-dom', '--virtual-time-budget=6000', '--window-size=1440,960',
    '--no-first-run', '--no-default-browser-check', '--disable-extensions', '--disable-sync',
    '--disable-background-networking', '--disable-component-update', '--host-resolver-rules=MAP * ~NOTFOUND',
    '--user-data-dir=' + join(dir, 'profile'), url,
  ], { cwd: dir, env: { ...process.env, TEMP: dir, TMP: dir, TMPDIR: dir }, windowsHide: true,
    encoding: 'utf8', maxBuffer: 4 * 1024 * 1024, timeout: 30_000 })
  if (child.error) throw child.error
  const outcome = child.stdout.match(/<html [^>]*data-outcome="([^"]+)"/)?.[1]
  assert(child.status === 0 && outcome, `Browser exited ${child.status} without result. ${child.stderr.slice(-500)}`)
  assert(outcome === 'ok', decodeURIComponent(outcome))
}

function checkDirectory(path) {
  const stat = lstatSync(path, { bigint: true })
  assert(stat.isDirectory() && !stat.isSymbolicLink() && realpathSync.native(path) === path, `Unsafe path: ${path}`)
  return stat
}

function checkReparsePoints(paths) {
  if (process.platform !== 'win32') return
  // lstat can identify symlinks and junctions, but not every Windows reparse tag.
  execFileSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', `
    $ErrorActionPreference = 'Stop'
    foreach ($path in ($env:KAGURA_UI_PATHS | ConvertFrom-Json)) {
      if ([IO.File]::GetAttributes($path) -band [IO.FileAttributes]::ReparsePoint) { throw "Reparse point: $path" }
    }`], { env: { ...process.env, KAGURA_UI_PATHS: JSON.stringify(paths) }, windowsHide: true })
}

const browser = browserPath()
const tmp = join(local, 'tmp')
checkDirectory(local)
const html = page()
mkdirSync(tmp, { recursive: true })
checkDirectory(tmp)
checkReparsePoints([local, tmp])
const dir = mkdtempSync(join(tmp, 'ui-test-'))
const created = checkDirectory(dir)
try {
  const path = join(dir, 'test.html')
  writeFileSync(path, html)
  for (const name of Object.keys(scenarios)) {
    const url = pathToFileURL(path)
    url.hash = encodeURIComponent(name)
    await test(name, () => run(browser, dir, url.href))
  }
} finally {
  checkReparsePoints([local, tmp, dir])
  const current = checkDirectory(dir)
  assert(dirname(dir) === tmp && current.dev === created.dev && current.ino === created.ino, `Changed directory: ${dir}`)
  rmSync(dir, { recursive: true, maxRetries: 5 })
}
