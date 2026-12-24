// Plays a page, a web app and a program in the installed Windows app, and tries to get out of their windows.
// "prepare" writes them into the data of a Prometheus that is closed, as if an agent had made them.
// The app must be running with its browser open on port 9222. The windows of what it plays use 9223.

import { spawnSync } from 'node:child_process'
import { mkdirSync, realpathSync, writeFileSync } from 'node:fs'
import http from 'node:http'
import { connect as reach, type AddressInfo } from 'node:net'
import { join } from 'node:path'
import { DatabaseSync } from 'node:sqlite'
import { chromium, type Page } from 'playwright'
import { installedApp } from './installed.ts'

const PORT = 41573
const folder = join(process.env.USERPROFILE!, 'Documents', 'Played boat')
const wait = (ms: number) => new Promise((ok) => setTimeout(ok, ms))

const files: Record<string, string> = {
  'index.html': '<!doctype html><title>Boat</title><h1>Waiting</h1><script type="module" src="game.js"></script>',
  'game.js': "document.querySelector('h1').textContent = 'Sailing'; localStorage.setItem('best', '7')",
  '.env': 'KEY=abcdefgh12345',
  'server.js': `require('http').createServer((q, r) => { r.setHeader('content-type', 'text/html'); r.end('<h1>Tides</h1>') }).listen(${PORT}, '127.0.0.1')`,
  'window.ps1': "Add-Type -AssemblyName System.Windows.Forms; $f = New-Object System.Windows.Forms.Form; $f.Text = 'Played boat window'; [System.Windows.Forms.Application]::Run($f)",
  'broken.js': "throw new Error('no wind today')",
}
const apps: Record<string, object> = {
  page: { name: 'Page', page: 'index.html', internet: false, folder: '.' },
  server: { name: 'Server', command: 'node server.js', page: `http://localhost:${PORT}/now`, internet: false, folder: '.' },
  window: { name: 'Window', command: 'powershell -NoProfile -ExecutionPolicy Bypass -File window.ps1', internet: false, folder: '.', typed: false },
  broken: { name: 'Broken', command: 'node broken.js', internet: false, folder: '.', typed: false },
}

if (process.argv[2] === 'prepare') {
  mkdirSync(folder, { recursive: true })
  for (const [name, words] of Object.entries(files)) writeFileSync(join(folder, name), words)
  const db = new DatabaseSync(join(process.env.APPDATA!, 'app.prometheus.desktop', 'prometheus.db'))
  const put = (sql: string, ...values: (string | number)[]) => db.prepare(sql).run(...values)
  put("UPDATE projects SET folder = ? WHERE name = 'Kept through the update'", realpathSync(folder))
  const project = db.prepare('SELECT id FROM projects WHERE folder IS NOT NULL').get() as { id: string }
  put("INSERT INTO chats (id, title, effort, head, created_at, updated_at, project_id, main) VALUES ('played', 'Main chat', 'off', 'offered', 1, 1, ?, 1)", project.id)
  put("INSERT INTO messages (id, chat_id, role, body, state, created_at) VALUES ('wanted', 'played', 'user', 'Make a boat', 'done', 1)")
  put("INSERT INTO messages (id, chat_id, parent_id, role, body, state, created_at) VALUES ('offered', 'played', 'wanted', 'assistant', 'Here it is.', 'done', 2)")
  Object.entries(apps).forEach(([id, app], n) => put("INSERT INTO steps (id, message_id, position, round, tool, inputs, state, shown, body_at, thinking_at) VALUES (?, 'offered', ?, ?, 'show_app', '{}', 'done', ?, 0, 0)", id, n, n, JSON.stringify(app)))
  db.close()
  console.log(`ready in ${folder}`)
  process.exit(0)
}

const wrong: string[] = []
const expect = (what: string, held: unknown, more: unknown = '') => {
  console.log(held ? 'held ' : 'WRONG', what, held ? '' : more)
  if (!held) wrong.push(what)
}
async function until<T>(look: () => Promise<T> | T, seconds = 60): Promise<T | null> {
  for (const end = Date.now() + seconds * 1000; Date.now() < end; await wait(300)) {
    const found = await look()
    if (found) return found
  }
  return null
}
const listens = (port: number) => new Promise<boolean>((ok) => {
  const line = reach(port, '127.0.0.1', () => (line.destroy(), ok(true))).on('error', () => ok(false))
})

const heard: string[] = []
const outside = http.createServer((q, r) => { heard.push(q.url!); r.setHeader('access-control-allow-origin', '*'); r.end('x') })
await new Promise<void>((ok) => outside.listen(0, '127.0.0.1', ok))
const away = `http://127.0.0.1:${(outside.address() as AddressInfo).port}`

const app = await installedApp()
const invoke = (name: string, args: object) => app.evaluate(async ([n, a]) => {
  try {
    return { fine: await (window as any).__TAURI_INTERNALS__.invoke(n, a) }
  } catch (e) {
    return { failed: JSON.stringify(e) }
  }
}, [name, args] as const)
const now = async (id: string) => ((await invoke('call', { name: 'start', args: {} })) as any).fine.apps[id]

/** The page in the window that was just opened. */
const opened = async (): Promise<Page | null> => until(async () => {
  const browser = await chromium.connectOverCDP('http://127.0.0.1:9223').catch(() => null)
  return browser?.contexts()[0]?.pages().find((p) => p.url().startsWith('http')) ?? null
})

/** Everything a page could try to reach something it was not given. */
async function triesToGetOut(page: Page, what: string) {
  heard.length = 0
  const got = await page.evaluate(async (away) => {
    const tried = async (how: () => Promise<unknown>) => { try { return String(await how()) } catch { return 'no' } }
    const w = window as any
    const internet = await tried(async () => (await fetch('https://example.com/', { mode: 'no-cors' })).type)
    const other = await tried(async () => (await fetch(away + '/fetch')).status)
    const call = await tried(async () => JSON.stringify(await Promise.race([w.__TAURI_INTERNALS__.invoke('call', { name: 'start', args: {} }), new Promise((_, no) => setTimeout(no, 3000))])))
    new Image().src = away + '/picture'
    new WebSocket(away.replace('http', 'ws') + '/socket')
    open(away + '/window')
    setTimeout(() => (location.href = away + '/leave'), 500)
    return { internet, other, call }
  }, away).catch((e) => ({ internet: 'no', other: 'no', call: 'no', e: String(e) }))
  await wait(3000)
  expect(`${what}: reaches nothing else`, got.internet === 'no' && got.other === 'no' && !heard.length, { ...got, heard })
  expect(`${what}: can't call Prometheus`, got.call === 'no', got.call)
}

const closes = async (id: string, port: number) => {
  await invoke('call', { name: 'close_app', args: { id } })
  return until(async () => !(await listens(port)), 20)
}

const page = (await invoke('play', { id: 'page' })) as any
expect('a page is opened', !page.failed, page.failed)
const first = await opened()
expect('its script runs, also as a module', first && (await until(async () => (await first.locator('h1').textContent()) === 'Sailing', 15)), first?.url())
if (first) {
  const secret = await first.evaluate(async () => (await fetch('/.env')).status)
  expect('it does not get passwords', secret === 404, secret)
  await triesToGetOut(first, 'a page')
}
expect('closing it closes its window', await closes('page', 9223))

const server = (await invoke('play', { id: 'server' })) as any
expect('a web app is started and opened', !server.failed && (await listens(PORT)), server.failed ?? (await now('server')))
const second = await opened()
expect('its window shows it', second && (await second.locator('h1').textContent()) === 'Tides', second?.url())
if (second) await triesToGetOut(second, 'a web app')
expect('closing it stops its server', await closes('server', PORT))
expect('and closes its window', await until(async () => !(await listens(9223)), 20))

const titles = () => spawnSync('powershell', ['-NoProfile', '-Command', "@(Get-Process | Where-Object MainWindowTitle -eq 'Played boat window').Count"]).stdout.toString().trim()
const program = (await invoke('play', { id: 'window' })) as any
expect('a program shows its window', !program.failed && (await until(() => titles() === '1')), program.failed ?? (await now('window')))
await invoke('call', { name: 'close_app', args: { id: 'window' } })
expect('which is gone once it is closed', await until(() => titles() === '0', 20))

await invoke('play', { id: 'broken' })
const trouble = await until(async () => (await now('broken'))?.trouble as string | undefined)
expect('one that breaks says why', trouble?.includes('no wind today'), trouble)

console.log(wrong.length ? `WRONG: ${wrong.join('; ')}` : 'Play works.')
process.exit(wrong.length ? 1 : 0)
