// Pages that try to get out of the sealed preview. Every address they could use is listened to.

import { readFileSync } from 'node:fs'
import dgram from 'node:dgram'
import http from 'node:http'
import type { AddressInfo } from 'node:net'
import { chromium } from 'playwright/test'
import { answer, ask, expect, test as base } from './run'
import { callWays, inPage, ways } from './ways'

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

/** The rules of a page do not cover video calls, so two other layers do. Each must hold without the
 *  other. This needs the full browser: the small one knows other arguments than the Windows one. */
test('a page cannot get out through a video call', async ({ outside }) => {
  test.setTimeout(60_000)
  const conf = JSON.parse(readFileSync('src-tauri/tauri.conf.json', 'utf8'))
  const flags: string[] = conf.app.windows[0].additionalBrowserArgs.split(' ')
  const ways = callWays(outside.calls, outside.web)
  const attempt = async (args: string[], first: string) => {
    const browser = await chromium.launch({ channel: 'chromium', args })
    const out: string[] = []
    for (const [way, js] of Object.entries(ways)) {
      outside.heard.length = 0
      const page = await browser.newPage()
      await page.addInitScript(first)
      // handed over without a network, as the app does
      await page.route('http://app.localhost/', (r) => r.fulfill({ contentType: 'text/html', body: '<iframe sandbox="allow-scripts allow-forms" src="http://preview.localhost/"></iframe>' }))
      await page.route('http://preview.localhost/', (r) => r.fulfill({ contentType: 'text/html', body: inPage(`window.ran=1;${js}`) }))
      await page.goto('http://app.localhost/')
      expect(await page.frames()[1]!.evaluate('window.ran')).toBe(1)
      await page.waitForTimeout(1200)
      if (outside.heard.length) out.push(way)
      await page.close()
    }
    await browser.close()
    return out
  }
  expect(await attempt([], ''), 'the test itself works').toEqual(Object.keys(ways))
  expect(await attempt(flags, ''), 'with the arguments of the window').toEqual([])
  expect(await attempt([], readFileSync('core/src/no_calls.js', 'utf8')), 'with calls taken away').toEqual([])
})
