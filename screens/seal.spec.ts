// Pages that try to get out of the sealed preview. Every address they could use is listened to.

import { readFileSync } from 'node:fs'
import dgram from 'node:dgram'
import http from 'node:http'
import type { AddressInfo } from 'node:net'
import { chromium } from 'playwright/test'
import { answer, ask, expect, test as base } from './run'
import { inPage, ways } from './ways'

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
  const conf = JSON.parse(readFileSync('src-tauri/tauri.conf.json', 'utf8'))
  const flags = conf.app.windows[0].additionalBrowserArgs.split(' ')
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
