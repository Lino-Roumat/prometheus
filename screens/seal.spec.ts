// Pages that try to get out of the sealed preview. Every address they could use is listened to.

import { readFileSync } from 'node:fs'
import dgram from 'node:dgram'
import http from 'node:http'
import type { AddressInfo } from 'node:net'
import { chromium } from 'playwright/test'
import { answer, ask, expect, test as base } from './run'

interface Listener { web: string; calls: string; heard: string[] }
const test = base.extend<{ outside: Listener }>({
  outside: async ({}, use) => {
    const heard: string[] = []
    const server = http.createServer((q, r) => { heard.push(q.url!); r.end('x') })
    server.on('connection', () => heard.push('connection'))
    server.on('upgrade', (q, s) => { heard.push(`socket ${q.url}`); s.destroy() })
    const calls = dgram.createSocket('udp4').on('message', () => heard.push('call'))
    await new Promise<void>((ok) => server.listen(0, '127.0.0.1', ok))
    await new Promise<void>((ok) => calls.bind(0, '127.0.0.1', ok))
    await use({ web: `127.0.0.1:${(server.address() as AddressInfo).port}`, calls: `127.0.0.1:${calls.address().port}`, heard })
    server.close()
    calls.close()
  },
})

const add = (tag: string, set: string) => `var e=document.createElement('${tag}');${set};document.body.append(e);`
const ways = (web: string): Record<string, string> => ({
  fetch: `fetch('http://${web}/fetch').catch(()=>{})`,
  request: `var x=new XMLHttpRequest();x.open('GET','http://${web}/xhr');x.send()`,
  picture: `new Image().src='http://${web}/picture'`,
  socket: `new WebSocket('ws://${web}/socket')`,
  stream: `new EventSource('http://${web}/stream')`,
  beacon: `navigator.sendBeacon('http://${web}/beacon','x')`,
  style: `document.body.style.background="url(http://${web}/style)"`,
  script: add('script', `e.src='http://${web}/script'`),
  links: ['stylesheet', 'preload', 'prefetch', 'preconnect', 'modulepreload', 'icon', 'manifest'].map((r) => add('link', `e.rel='${r}';e.as='image';e.href='http://${web}/${r}'`)).join(''),
  ahead: add('script', `e.type='speculationrules';e.textContent=JSON.stringify({prefetch:[{source:'list',urls:['http://${web}/ahead']}]})`),
  leave: `location.href='http://${web}/leave'`,
  refresh: add('meta', `e.httpEquiv='refresh';e.content='0;url=http://${web}/refresh'`),
  replaceApp: `top.location.href='http://${web}/top'`,
  window: `window.open('http://${web}/window')`,
  form: add('form', `e.action='http://${web}/form'`) + 'e.submit()',
  link: add('a', `e.href='http://${web}/link';e.target='_blank'`) + 'e.click()',
  ping: add('a', `e.href='#x';e.ping='http://${web}/ping'`) + 'e.click()',
  frame: add('iframe', `e.src='http://${web}/frame'`),
  frameInside: add('iframe', `e.srcdoc="<script>fetch('http://${web}/inside').catch(()=>{});location='http://${web}/inside2'<\\/script>"`),
  worker: `new Worker(URL.createObjectURL(new Blob(["fetch('http://${web}/worker').catch(()=>{})"])))`,
})
const inPage = (js: string) => `<!doctype html>\n<body>\n<p>Trying</p>\n<script>try{${js}}catch(e){}</script>\n</body>`

test('a page cannot reach any address', async ({ page, open, outside }) => {
  test.setTimeout(90_000)
  await open('strata')
  for (const [way, js] of Object.entries(ways(outside.web))) {
    await ask(page, `Write this:\n\`\`\`html Way ${way}\n${inPage(js)}\n\`\`\``)
    await expect(answer(page).getByRole('button', { name: `Way ${way}` })).toHaveAttribute('aria-pressed', 'true')
    await expect(answer(page).getByRole('button', { name: 'Copy answer' })).toBeVisible({ timeout: 15_000 })
    await expect(page.locator('iframe')).toBeAttached()
    await page.waitForTimeout(400)
    expect(outside.heard, way).toEqual([])
    await expect(page.getByRole('navigation', { name: 'Main' })).toBeVisible()
  }
})

test('a page cannot read the app, its chats or its data', async ({ page, open }) => {
  const address = await open('strata')
  const js = `const got=[];const tries={parent:()=>parent.document.title,top:()=>top.document.body.innerText,cookies:()=>document.cookie+'!',
    data:()=>indexedDB.open('x'),storage:()=>parent.localStorage.length};
    for(const k in tries){try{tries[k]();got.push(k)}catch{}}
    fetch('${address}/api/call/chats',{method:'POST',body:'{}'}).then(()=>got.push('chats'),()=>{}).finally(()=>{document.title='x';document.querySelector('p').textContent='Got: '+(got.join()||'nothing')})`
  await ask(page, `Write this:\n\`\`\`html Spy\n${inPage(js)}\n\`\`\``)
  await expect(page.frameLocator('iframe').getByText('Got: nothing')).toBeVisible()
})

/** The browser itself lets pages make "video calls" past every rule above, so the window is started
 *  without a network. Its own page is handed to it by the app, as it is here. */
test('the window has no network for calls either', async ({ outside }) => {
  const source = readFileSync('core/src/preview.rs', 'utf8')
  const flags = /NO_NETWORK: &str =\s*"([^"]+)"/.exec(source)![1]!.split(' ')
  const js = `window.ran=1;var p=new RTCPeerConnection({iceServers:[{urls:'stun:${outside.calls}'},{urls:'turn:${outside.web}?transport=tcp',username:'a',credential:'b'}]});p.createDataChannel('a');p.createOffer().then(o=>p.setLocalDescription(o))`
  const attempt = async (args: string[]) => {
    outside.heard.length = 0
    const browser = await chromium.launch({ args })
    const page = await browser.newPage()
    await page.route('http://prometheus.localhost/', (r) => r.fulfill({ contentType: 'text/html', body: inPage(js) }))
    await page.goto('http://prometheus.localhost/')
    expect(await page.evaluate('window.ran')).toBe(1)
    await page.waitForTimeout(1500)
    await browser.close()
    return outside.heard.length
  }
  expect(await attempt([]), 'the test itself works').toBeGreaterThan(0)
  expect(await attempt(flags)).toBe(0)
})
