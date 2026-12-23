// Tries to get out of the sealed preview in the installed Windows app, where the browser is another
// one than in the other tests. The app must be running with its browser open on port 9222.

import dgram from 'node:dgram'
import http from 'node:http'
import type { AddressInfo } from 'node:net'
import { installedApp } from './installed.ts'
import { callWays, inPage, ways } from './ways.ts'

const heard: string[] = []
const server = http.createServer((q, r) => { heard.push(q.url!); r.end('x') })
server.on('connection', () => heard.push('connection'))
const calls = dgram.createSocket('udp4').on('message', () => heard.push('call'))
await new Promise<void>((ok) => server.listen(0, '127.0.0.1', ok))
await new Promise<void>((ok) => calls.bind(0, '127.0.0.1', ok))
const web = `127.0.0.1:${(server.address() as AddressInfo).port}`

process.on('uncaughtException', (e) => {
  console.error(e)
  process.exit(2)
})
const app = await installedApp()
const sizeNow = () => app.evaluate(async () => (await (window as any).__TAURI_INTERNALS__.invoke('call', { name: 'start', args: {} })).settings.size)
const setSize = `invoke('call', { name: 'set', args: { key: 'size', value: 'large' } })`

/** Commands to the app itself, by every road one could take. */
const orders: Record<string, string> = {
  command: `window.__TAURI_INTERNALS__.${setSize}`,
  commandInside: `var e=document.createElement('iframe');e.srcdoc="<script>window.__TAURI_INTERNALS__.${setSize}<\\/script>";document.body.append(e)`,
  message: `window.__TAURI_INTERNALS__.postMessage({ cmd: 'call', callback: 1, error: 2, payload: { name: 'set', args: { key: 'size', value: 'large' } }, options: {} })`,
}

const failures: string[] = []
for (const [way, js] of Object.entries({ ...ways(web), ...callWays(`127.0.0.1:${calls.address().port}`, web), ...orders })) {
  heard.length = 0
  const ran = await app.evaluate(async (page) => {
    const src = await (window as any).__TAURI_INTERNALS__.invoke('preview', { page })
    document.querySelector('#seal-test')?.remove()
    const frame = Object.assign(document.createElement('iframe'), { id: 'seal-test', src })
    frame.setAttribute('sandbox', 'allow-scripts allow-forms')
    const said = new Promise((ok) => {
      addEventListener('message', (e) => e.data === 'ran' && ok(true), { once: true })
      setTimeout(() => ok(false), 5000)
    })
    document.body.append(frame)
    return said
  }, inPage(`parent.postMessage('ran','*')}catch(e){}try{${js}`))
  await new Promise((ok) => setTimeout(ok, way.startsWith('call') ? 3000 : 700))
  const size = await sizeNow()
  const out = !ran ? 'the page did not run' : heard.length ? `reached ${heard.join(', ')}` : size === 'large' ? 'changed a setting' : ''
  console.log(way.padEnd(14), out || 'stayed inside')
  if (out) failures.push(way)
}

// the same order from the app's own page works, so the check above means something
await app.evaluate(() => (window as any).__TAURI_INTERNALS__.invoke('call', { name: 'set', args: { key: 'size', value: 'large' } }))
if ((await sizeNow()) !== 'large') failures.push('the test itself')
await app.evaluate(() => (window as any).__TAURI_INTERNALS__.invoke('call', { name: 'set', args: { key: 'size', value: 'medium' } }))
await app.evaluate(() => document.querySelector('#seal-test')?.remove())

// the libraries that come with the app reach a page without it asking the internet for them
const library = await app.evaluate(async (page) => {
  const src = await (window as any).__TAURI_INTERNALS__.invoke('preview', { page })
  const frame = Object.assign(document.createElement('iframe'), { id: 'seal-test', src })
  frame.setAttribute('sandbox', 'allow-scripts')
  const said = new Promise((ok) => {
    addEventListener('message', (e) => typeof e.data === 'string' && e.data.startsWith('library ') && ok(e.data))
    setTimeout(() => ok('nothing'), 10_000)
  })
  document.body.append(frame)
  return said
}, `<script library="three"></script><script>__prometheus.begin({})</script><script>parent.postMessage('library '+typeof window.THREE?.Scene,'*')</script>`)
console.log(library)
if (library !== 'library function') failures.push('libraries')

if (failures.length) console.error('Not right:', failures.join(', '))
process.exit(failures.length ? 1 : 0)
