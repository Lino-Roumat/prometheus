import http from 'node:http'
import type { AddressInfo, Socket } from 'node:net'
import type { BrowserContext, Page } from 'playwright/test'
import { expect, test as base } from './run'

/** The road between a phone and the PC, which can be cut. */
export interface Road { cut(): void; mend(): void }
interface Added { phone: Page; context: BrowserContext; road: Road; pc: string }

const PHONE = {
  viewport: { width: 412, height: 880 }, isMobile: true, hasTouch: true, permissions: [],
  userAgent: 'Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Mobile Safari/537.36',
}

function roadTo(): Promise<Road & { address: string; close(): void }> {
  let open = true
  const all = new Set<Socket>()
  const server = http.createServer((ask, answer) => {
    if (!open) return void ask.socket.destroy()
    const on = http.request(ask.url!, { method: ask.method, headers: ask.headers }, (r) => {
      answer.writeHead(r.statusCode!, r.headers)
      r.pipe(answer)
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
export const newCode = (pc: string) => tellPc<{ url: string }>(pc, 'shell', 'phones', { what: { ask: 'add' } })

export const test = base.extend<{ newPhone: () => Promise<{ phone: Page; context: BrowserContext; road: Road }>; add: (apps: string) => Promise<Added> }>({
  newPhone: async ({ browser }, use) => {
    const close: (() => unknown)[] = []
    const errors: string[] = []
    await use(async () => {
      const road = await roadTo()
      const context = await browser.newContext({ ...PHONE, proxy: { server: road.address, bypass: '<-loopback>' } })
      close.push(() => context.close(), road.close)
      const phone = await context.newPage()
      phone.on('pageerror', (e) => errors.push(e.message))
      return { phone, context, road }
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
      await made.phone.goto((await newCode(pc)).url)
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
