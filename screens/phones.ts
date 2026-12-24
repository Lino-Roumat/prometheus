import { spawn } from 'node:child_process'
import http from 'node:http'
import type { AddressInfo, Socket } from 'node:net'
import type { BrowserContext, Page } from 'playwright/test'
import { expect, test as base } from './run'

/** The road between a phone and the PC, which can be cut. */
export interface Road { cut(): void; mend(): void }
interface Made { phone: Page; context: BrowserContext; road: Road; link(url: string): Promise<unknown> }
interface Added extends Made { pc: string }

const PHONE = {
  viewport: { width: 412, height: 880 }, isMobile: true, hasTouch: true, permissions: [],
  userAgent: 'Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Mobile Safari/537.36 PrometheusApp/1.7.0 (Pixel%208)',
}

function roadTo(): Promise<Road & { address: string; close(): void }> {
  let open = true
  const all = new Set<Socket>()
  const server = http.createServer((ask, answer) => {
    if (!open) return void ask.socket.destroy()
    const on = http.request(ask.url!, { method: ask.method, headers: ask.headers }, (r) => {
      answer.writeHead(r.statusCode!, r.headers)
      r.pipe(answer)
      // an answer that is cut off is cut off here too
      r.on('close', () => { if (!r.complete) ask.socket.destroy() })
    })
    on.on('error', () => ask.socket.destroy())
    answer.on('close', () => on.destroy())
    ask.pipe(on)
  })
  server.on('connection', (s) => { all.add(s); s.on('close', () => all.delete(s)) })
  return new Promise((ok) => server.listen(0, '127.0.0.1', () => ok({
    address: `http://127.0.0.1:${(server.address() as AddressInfo).port}`,
    cut: () => { open = false; all.forEach((s) => s.destroy()) },
    mend: () => { open = true },
    close: () => { all.forEach((s) => s.destroy()); server.close() },
  })))
}

/** Says something to the PC in the way its own screen does. */
export async function tellPc<T>(pc: string, kind: 'call' | 'shell', name: string, args: object): Promise<T> {
  const r = await fetch(`${pc}/api/${kind}/${name}`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(args) })
  return await r.json() as T
}
/** What the app does with the code it scanned: it calls the PC, and says which page to open. */
export function scan(url: string): Promise<{ page: string; close(): void }> {
  const app = spawn(`target/debug/phone${process.platform === 'win32' ? '.exe' : ''}`, [url], { stdio: ['pipe', 'pipe', 'inherit'] })
  return new Promise((ok) => app.stdout.once('data', (d) => ok({ page: String(d).trim(), close: () => app.kill() })))
}
/** What the page asked the app around it for, since it was opened. */
export const wishes = (phone: Page) => phone.evaluate(() => (globalThis as unknown as { wishes: { do: string; [key: string]: unknown }[] }).wishes.filter((w) => w.do !== 'look'))
export const newCode = (pc: string) => tellPc<{ url: string }>(pc, 'shell', 'phones', { what: { ask: 'add' } })

export const test = base.extend<{ newPhone: () => Promise<Made>; add: (apps: string) => Promise<Added> }>({
  newPhone: async ({ browser }, use) => {
    const close: (() => unknown)[] = []
    const errors: string[] = []
    await use(async () => {
      const road = await roadTo()
      const context = await browser.newContext({ ...PHONE, proxy: { server: road.address, bypass: '<-loopback>' } })
      close.push(() => context.close(), road.close)
      const phone = await context.newPage()
      phone.on('pageerror', (e) => errors.push(e.message))
      await phone.addInitScript(() => {
        const wishes: unknown[] = []
        Object.assign(globalThis, { wishes, prometheusApp: { postMessage: (words: string) => wishes.push(JSON.parse(words)) } })
      })
      const link = async (url: string) => {
        const app = await scan(url)
        close.push(app.close)
        return phone.goto(app.page)
      }
      return { phone, context, road, link }
    })
    for (const c of close) await c()
    expect(errors).toEqual([])
  },
  /** A phone that was added to the PC, at the page where a chat starts. */
  add: async ({ open, newPhone }, use) => {
    await use(async (apps) => {
      const pc = await open(`${apps},phone`)
      await tellPc(pc, 'shell', 'phones', { what: { ask: 'set', on: true } })
      await expect(async () => expect(await newCode(pc)).toHaveProperty('url')).toPass()
      const made = await newPhone()
      await made.link((await newCode(pc)).url)
      await made.phone.getByRole('button', { name: 'Start' }).tap()
      await expect(box(made.phone)).toBeVisible()
      return { ...made, pc }
    })
  },
})

export const box = (phone: Page) => phone.getByRole('textbox', { name: 'Your message' })
export async function say(phone: Page, words: string) {
  await box(phone).fill(words)
  await phone.getByRole('button', { name: 'Send', exact: true }).tap()
}
export const menu = async (phone: Page, name: string) => {
  await phone.getByRole('button', { name: 'Open the menu' }).tap()
  await phone.getByRole('dialog').getByRole('button', { name, exact: true }).tap()
}
/** The back button of the phone, pressed as soon as a person could. */
export const back = async (phone: Page) => {
  await phone.waitForTimeout(100)
  await phone.goBack()
}
export { expect }
