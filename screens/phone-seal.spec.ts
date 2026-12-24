// Pages that try to get out of the sealed preview on a phone. Its browser has no arguments that take
// the internet away, so this uses the full one, as it comes.

import dgram from 'node:dgram'
import http from 'node:http'
import type { AddressInfo } from 'node:net'
import { chromium, type Page } from 'playwright/test'
import { frameWays } from './frame-ways'
import { expect, newCode, scan, tellPc, test as base } from './phones'
import { callWays, inPage, ways } from './ways'

interface Trying { web: string; calls: string; run: (words: string, alone?: boolean) => Promise<string[]>; page: Page }
const test = base.extend<{ trying: Trying }>({
  trying: async ({ open }, use) => {
    const heard: string[] = []
    const server = http.createServer((q, r) => { heard.push(q.url!); r.end('x') })
    server.on('connection', () => heard.push('connection'))
    const calls = dgram.createSocket('udp4').on('message', () => heard.push('call'))
    await new Promise<void>((ok) => server.listen(0, '127.0.0.1', ok))
    await new Promise<void>((ok) => calls.bind(0, '127.0.0.1', ok))
    const pc = await open('strata,phone')
    await tellPc(pc, 'shell', 'phones', { what: { ask: 'set', on: true } })
    await expect(async () => expect(await newCode(pc)).toHaveProperty('url')).toPass()
    const app = await scan((await newCode(pc)).url)
    const browser = await chromium.launch({ channel: 'chromium' })
    const page = await browser.newPage()
    await page.goto(app.page)
    await page.getByRole('button', { name: 'Start' }).click()
    let routed = false
    const run = async (words: string, alone = false) => {
      heard.length = 0
      // as in a browser that doesn't know what this header means
      if (alone && !routed) await page.route('**/preview/*', async (r) => {
        const answer = await r.fetch()
        const { 'connection-allowlist': nowhere, ...headers } = answer.headers()
        expect(nowhere).toBe('()')
        await r.fulfill({ response: answer, headers })
      })
      routed = alone
      // in the same frame as src/panel/PageView.tsx makes
      await page.evaluate(async (words) => {
        const r = await fetch('/api/preview', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ page: words }) })
        const frame = document.createElement('iframe')
        frame.setAttribute('sandbox', 'allow-scripts allow-forms')
        frame.className = 'trying'
        frame.src = await r.json()
        document.body.append(frame)
      }, words)
      await page.waitForTimeout(400)
      await page.evaluate(() => document.querySelector('.trying')!.remove())
      return [...heard]
    }
    await use({ web: `127.0.0.1:${(server.address() as AddressInfo).port}`, calls: `127.0.0.1:${calls.address().port}`, page, run })
    await browser.close()
    app.close()
    server.close()
    calls.close()
  },
})

const whole = (js: string) => (js.startsWith('<') ? js : inPage(js))

test('a page on a phone cannot reach any address', async ({ trying: { web, run, page } }) => {
  test.setTimeout(60_000)
  for (const [way, js] of Object.entries(ways(web))) expect(await run(inPage(js)), way).toEqual([])
  expect(new URL(page.url()).pathname, 'the app is still there').toBe('/')
})

test('a page on a phone cannot get out through a video call', async ({ trying: { web, calls, run } }) => {
  test.setTimeout(60_000)
  const direct = callWays(calls, web)
  for (const [way, js] of Object.entries({ ...direct, ...frameWays(direct.call!) })) expect(await run(whole(js)), way).toEqual([])
})

test('a page on a phone cannot get a frame, also in an older browser', async ({ trying: { web, calls, run } }) => {
  test.setTimeout(60_000)
  const direct = callWays(calls, web)
  for (const [way, js] of Object.entries({ ...direct, ...frameWays(direct.call!) })) expect(await run(whole(js), true), way).toEqual([])
})

test('without the seal these ways do get out', async ({ trying: { web, calls } }) => {
  test.setTimeout(60_000)
  const browser = await chromium.launch({ channel: 'chromium' })
  let heard = 0
  const calling = dgram.createSocket('udp4').on('message', () => { heard++ })
  await new Promise<void>((ok) => calling.bind(0, '127.0.0.1', ok))
  const direct = callWays(`127.0.0.1:${calling.address().port}`, web)
  const quiet: string[] = []
  for (const [way, js] of Object.entries(frameWays(direct.call!))) {
    heard = 0
    const page = await browser.newPage()
    await page.setContent(whole(js))
    for (let n = 0; n < 12 && !heard; n++) await page.waitForTimeout(100)
    if (!heard) quiet.push(way)
    await page.close()
  }
  calling.close()
  await browser.close()
  // some are only here in case a later browser allows them
  expect(quiet.length, quiet.join()).toBeLessThan(12)
  expect(calls).not.toBe('')
})

test('an ordinary page works in the seal', async ({ trying: { page } }) => {
  const words = `<!doctype html><title>x</title><body><p id=out>nothing</p><button onclick="said('button')">Go</button><script>
    const all=[];const said=(w)=>{all.push(w);out.textContent=all.join()}
    const d=document.createElement('div');d.innerHTML='<b class="made">made</b><svg viewBox="0 0 9 9"><path d="M0 0h9"/></svg>';document.body.append(d);said(d.querySelector('b').textContent)
    said(eval('1+1'));setTimeout("said('later')",10)
    d.insertAdjacentHTML('beforeend','<i onclick="said(&quot;own&quot;)">i</i>');d.querySelector('i').click()
    document.write('<u>written</u>');said(document.querySelector('u').textContent)
    said('a-b'.replace(/-/g,'+'));localStorage.setItem('a','kept');said(localStorage.getItem('a'))
    customElements.define('x-a',class extends HTMLElement{connectedCallback(){this.innerHTML='<s>tag</s>'}});document.body.append(document.createElement('x-a'));said(document.querySelector('s').textContent)
    const c=document.createElement('canvas').getContext('2d');c.fillRect(0,0,1,1);said(c.getImageData(0,0,1,1).data[3])
    const w=new Worker(URL.createObjectURL(new Blob(['postMessage("worker")'])));w.onmessage=(e)=>said(e.data)
    </script></body>`
  await page.evaluate(async (words) => {
    const r = await fetch('/api/preview', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ page: words }) })
    document.body.insertAdjacentHTML('beforeend', `<iframe class="trying" sandbox="allow-scripts allow-forms" src="${await r.json()}"></iframe>`)
  }, words)
  await expect(page.frameLocator('.trying').locator('#out')).toContainText('worker')
  const got = (await page.frameLocator('.trying').locator('#out').textContent())!.split(',')
  expect(got.sort()).toEqual(['2', '255', 'a+b', 'kept', 'later', 'made', 'own', 'tag', 'worker', 'written'])
})
