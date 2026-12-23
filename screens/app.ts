// The real phone app on a pretend phone, linked to a PC with pretend models. Unlike the tests in *.spec.ts
// nothing here plays the app: this is the APK, its web view, its scanner and its line.
// Usage: node screens/app.ts <APK for trying> <APK for publishing>. A pretend phone must be running, with nothing
// else connected to adb. The second APK doesn't let anybody look inside, so only the PC can say that it works.

import { execFileSync, spawn } from 'node:child_process'
import { mkdirSync, writeFileSync } from 'node:fs'
import { _android, chromium, type AndroidDevice, type Page } from 'playwright'
import { expect } from 'playwright/test'
import { PLAYGROUND } from './pieces.ts'

const APP = 'app.prometheus.phone'
const PICTURES = 'test-results/app'
/** A pretend phone on a computer without its own processor for it takes its time. */
const SLOW = { timeout: Number(process.env.SLOW ?? 30_000) }

const adb = (...args: string[]) => execFileSync('adb', args, { encoding: 'utf8' })
const press = (key: 'BACK' | 'HOME') => adb('shell', 'input', 'keyevent', `KEYCODE_${key}`)
/** What the person has in front of them, which may be another app. */
const inFront = () => /mCurrentFocus=.*?([\w.]+\/[\w.]+)/.exec(adb('shell', 'dumpsys', 'window'))?.[1] ?? ''

async function until(what: string, is: () => unknown) {
  for (const end = Date.now() + SLOW.timeout; Date.now() < end; await new Promise((ok) => setTimeout(ok, 500))) if (await is()) return
  throw new Error(`Never: ${what}`)
}

async function step(name: string, how: () => Promise<unknown>) {
  const began = Date.now()
  try {
    await how()
    console.log(`ok    ${name} (${((Date.now() - began) / 1000).toFixed(1)} s)`)
  } finally {
    writeFileSync(`${PICTURES}/${name.replace(/\W+/g, '-')}.png`, execFileSync('adb', ['exec-out', 'screencap', '-p'], { maxBuffer: 1 << 26 }))
  }
}

/** The PC, and how to tell it something. */
async function openPc() {
  const child = spawn('target/debug/bridge', ['dist', 'strata'], { stdio: ['ignore', 'pipe', 'inherit'] })
  const address = await new Promise<string>((ok) => child.stdout.once('data', (d) => ok(String(d).trim())))
  const phones = async (what: object) => (await fetch(`${address}/api/shell/phones`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ what }) })).json()
  await phones({ ask: 'set', on: true })
  return { phones, stop: () => child.kill() }
}

/** The page in the app. It is another one after the app was closed. */
async function screen(phone: AndroidDevice): Promise<Page> {
  const page = await (await phone.webView({ pkg: APP }, SLOW)).page()
  page.setDefaultTimeout(SLOW.timeout)
  return page
}

/** Hangs the code on the wall that the camera of the pretend phone looks at. */
async function showCamera(code: { path: string; size: number }) {
  const browser = await chromium.launch()
  const page = await browser.newPage({ viewport: { width: 800, height: 800 } })
  await page.setContent(`<body style="margin:0;background:#fff"><svg viewBox="-4 -4 ${code.size + 8} ${code.size + 8}" shape-rendering="crispEdges"><path d="${code.path}"/></svg>`)
  const picture = `${process.cwd()}/${PICTURES}/code.png`
  await page.screenshot({ path: picture })
  await browser.close()
  adb('emu', 'virtualscene-image', 'wall', picture)
}

mkdirSync(PICTURES, { recursive: true })
const pc = await openPc()
const [phone] = await _android.devices()
if (!phone) throw new Error('There is no pretend phone')
const main = expect.configure(SLOW)
const box = (page: Page) => page.getByRole('textbox', { name: 'Your message' })
const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
const answer = (page: Page) => page.getByRole('article').last()
const say = async (page: Page, words: string) => {
  await box(page).fill(words)
  await button(page, 'Send').click()
  await main(answer(page).getByRole('button', { name: 'Copy answer' })).toBeVisible()
}
const files = () => adb('shell', 'ls', '/sdcard/Download')
const open = (...more: string[]) => adb('shell', 'am', 'start', '-W', '-n', `${APP}/.Screen`, ...more)

try {
  adb('install', '-r', process.argv[2]!)
  adb('shell', 'pm', 'clear', APP)
  adb('shell', 'cmd', 'uimode', 'night', 'no')
  open()
  let page = await screen(phone)

  await step('opens with how to link a PC', async () => {
    await main(page.getByRole('heading', { name: 'Link your PC' })).toBeVisible()
  })

  await step('scans the code on the PC', async () => {
    await showCamera(await pc.phones({ ask: 'add' }))
    await button(page, 'Scan the code').click()
    await until('it asks for the camera', () => inFront().includes('GrantPermissions'))
    press('BACK')
    adb('shell', 'pm', 'grant', APP, 'android.permission.CAMERA')
    if (process.env.NO_CAMERA) {
      await until('the scanner is there', () => inFront().endsWith('.Scanner'))
      press('BACK')
      open('--es', 'scanned', `'${(await pc.phones({ ask: 'add' })).url}'`)
    }
    await main(page.getByRole('heading', { name: 'This phone is connected' })).toBeVisible()
    expect(page.url()).toMatch(/^http:\/\/127\.0\.0\.1:\d+\/$/)
    const { phones } = await pc.phones({ ask: 'state' })
    expect(phones).toHaveLength(1)
    console.log(`      the PC calls it ${phones[0].name}`)
  })

  await step('chats', async () => {
    await button(page, 'Start').click()
    await say(page, 'from the app')
    await main(answer(page)).toContainText('You said: from the app')
  })

  await step('runs a page in the side panel and saves it', async () => {
    await say(page, `Write this:\n${PLAYGROUND}`)
    await answer(page).getByRole('button', { name: 'Wave playground' }).click()
    const panel = page.getByRole('complementary', { name: 'Side panel' })
    const inside = panel.frameLocator('iframe')
    await inside.getByRole('slider', { name: 'Wave height' }).fill('9')
    await main(inside.getByText('Height 9')).toBeVisible()
    await panel.getByRole('button', { name: /^Save/ }).click()
    await until('the file is in the downloads', () => files().includes('Wave playground.html'))
  })

  await step('goes back, first out of the panel, then out of the chat', async () => {
    press('BACK')
    await main(page.getByRole('complementary', { name: 'Side panel' })).toHaveCount(0)
    await main(answer(page)).toBeVisible()
    press('BACK')
    await main(page.getByRole('heading', { name: 'What are we' })).toBeVisible()
  })

  await step('reaches nothing but the PC', async () => {
    const tries = await page.evaluate(async () => {
      const seen = async (what: Promise<unknown>) => what.then(() => 'got out', () => 'closed')
      const picture = (at: string) => new Promise((ok, no) => { Object.assign(new Image(), { onload: ok, onerror: no, src: at }) })
      return [await seen(fetch('https://api.github.com/zen')), await seen(fetch('http://10.0.2.2:5037')), await seen(picture('https://github.com/favicon.ico'))]
    })
    expect(tries).toEqual(['closed', 'closed', 'closed'])
  })

  await step('opens the pictures of the phone, and goes on without one', async () => {
    await button(page, 'Add files').click()
    await page.getByRole('dialog').getByRole('button', { name: 'Choose pictures' }).click()
    await until('the pictures are there', () => !inFront().startsWith(APP))
    press('BACK')
    await until('the app is back', () => inFront().startsWith(APP))
    await say(page, 'still here')
  })

  await step('puts everything into one file', async () => {
    await button(page, 'Open the menu').click()
    await page.getByRole('dialog').getByRole('button', { name: 'Settings', exact: true }).click()
    await button(page, 'Export').click()
    await until('the file is in the downloads', () => /\.zip/.test(files()))
  })

  await step('follows the phone into the dark', async () => {
    adb('shell', 'cmd', 'uimode', 'night', 'yes')
    await main(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  })

  await step('opens again where the chats are', async () => {
    adb('shell', 'am', 'force-stop', APP)
    open()
    page = await screen(phone)
    await main(box(page)).toBeVisible()
    await button(page, 'Open the menu').click()
    await main(page.getByRole('dialog')).toContainText('Softer water waves')
    press('BACK')
  })

  await step('says when it was removed on the PC', async () => {
    const { phones } = await pc.phones({ ask: 'state' })
    await pc.phones({ ask: 'remove', id: phones[0].id })
    await main(page.getByText('This phone is not linked to your PC, or it was removed there.')).toBeVisible()
  })

  await step('says when the PC is away', async () => {
    pc.stop()
    adb('shell', 'am', 'force-stop', APP)
    open()
    page = await screen(phone)
    await main(page.getByRole('heading', { name: 'Your PC can’t be reached' })).toBeVisible()
  })

  await step('the app that gets published links too', async () => {
    const other = await openPc()
    try {
      await showCamera(await other.phones({ ask: 'add' }))
      adb('uninstall', APP)
      adb('install', process.argv[3]!)
      adb('shell', 'pm', 'grant', APP, 'android.permission.CAMERA')
      open()
      const seen = () => adb('exec-out', 'uiautomator', 'dump', '/dev/tty')
      let at: RegExpExecArray | null = null
      await until('its first page is there', () => (at = /text="Scan the code"[^>]*bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"/.exec(seen())))
      const [left, top, right, bottom] = at!.slice(1).map(Number)
      adb('shell', 'input', 'tap', String((left! + right!) / 2), String((top! + bottom!) / 2))
      await until('the PC knows the phone and shows it its chats', async () => (await other.phones({ ask: 'state' })).phones[0]?.here)
      await until('the phone says so', () => seen().includes('This phone is connected'))
    } finally {
      other.stop()
    }
  })
  console.log('All of it works')
} catch (e) {
  // the words of the phone go into the report of the test, because its pictures have to be downloaded one by one
  const log = adb('logcat', '-d', '-t', '4000')
  writeFileSync(`${PICTURES}/log.txt`, log)
  console.log(`In front: ${inFront()}\nOn the screen: ${[...adb('exec-out', 'uiautomator', 'dump', '/dev/tty').matchAll(/ text="([^"]+)"/g)].map((m) => m[1]).join(' | ')}`)
  console.log(log.split('\n').filter((line) => /AndroidRuntime|chromium|Prometheus|app\.prometheus/i.test(line)).slice(-60).join('\n'))
  throw e
} finally {
  pc.stop()
  await phone.close()
}
process.exit()
